#[allow(unused_imports)]
use synth_v1_import::prelude::*;
mod reference_imports {
    use super::*;
    use synth_project_v2::mod_matrix::ModulationSource;
    fn reference_source() -> serde_json::Value {
        let mut raw = source();
        let nodes = &mut raw["song"]["mod_graphs"][0]["nodes"];
        nodes["11"] = json!({"Module":{"module_type":ModuleType::Script,"params":{"ignored_knob":0.125,"other":-12.5},"seed":u64::MAX}});
        nodes["12"] = json!({"Module":{"module_type":ModuleType::ModMatrix,"params":{
            "grid_size":2.75,"slot_1_source":ModSource::Lfo(1).index(),
            "slot_1_dest":ModDestination::FilterCutoff(0).index(),"slot_1_amount":-0.375,"slot_1_enabled":1
        }}});
        nodes["21"] = json!({"Module":{"module_type":ModuleType::Filter,"params":{}}});
        nodes["1000"] = json!({"Module":{"module_type":ModuleType::Lfo,"params":{}}});
        let nodes = &mut raw["song"]["mod_graphs"][1]["nodes"];
        nodes["11"] = json!({"Module":{"module_type":ModuleType::Script,"params":{}}});
        nodes["12"] = json!({"Module":{"module_type":ModuleType::ModMatrix,"params":{}}});
        raw
    }
    fn reference_request(raw: &serde_json::Value) -> LegacyProjectImportRequest {
        let mut request = root_request(
            &project().to_string(),
            LegacyProjectFocusInterpretation::V1LoadFallback,
        );
        let mut limits = mod_limits();
        limits.parameters = LegacyModParameterCount::new(512);
        limits.parameters_per_module = LegacyModParameterCount::new(128);
        request.project =
            SavedLegacyProject::parse_with_mod_grids(&raw.to_string(), root_limits(), limits)
                .unwrap();
        request
    }
    // Independent source decoder and actual V1 host instance assignment, not the
    // converter's projected addresses or scalar parser.
    fn actual_contexts(
        source: &SavedLegacyModPool,
    ) -> (
        Vec<LegacyModModuleContext>,
        std::collections::BTreeMap<LegacyScopedModNodeKey, synth_engine::ModuleId>,
    ) {
        let mut contexts = Vec::new();
        let mut ids = std::collections::BTreeMap::new();
        for graph in source.graphs() {
            let old: synth_sequencer::ModGraph = serde_json::from_str(graph.raw()).unwrap();
            let mut dsp = synth_engine::ModuleGraph::new();
            for (&key, node) in graph.nodes() {
                let LegacyModConfig::Module(module) = node.config() else {
                    continue;
                };
                let synth_sequencer::ModNodeConfig::Module(old_module) = old
                    .node(synth_sequencer::ModNodeId::new(key.get()))
                    .unwrap()
                else {
                    panic!()
                };
                assert_eq!(module.kind(), old_module.module_type);
                let (module, descriptor) =
                    pertylizer::module_factory::create_voice_module(module.kind()).unwrap();
                let constructor = module.get_params();
                let id = dsp.add_module(module);
                for (key, value) in &old_module.params {
                    if let Some(parameter) = descriptor
                        .parameters
                        .iter()
                        .find(|parameter| parameter.type_id == *key)
                    {
                        dsp.set_param(id, parameter.id.with_f32(*value));
                    } else {
                        assert_eq!(old_module.module_type, ModuleType::Script);
                    }
                }
                let source = LegacyScopedModNodeKey {
                    graph: graph.key(),
                    node: key,
                };
                contexts.push(LegacyModModuleContext {
                    source,
                    kind: old_module.module_type,
                    constructor,
                    descriptor,
                    effective: dsp.get_module(id).unwrap().get_params(),
                });
                ids.insert(source, id);
            }
        }
        (contexts, ids)
    }
    fn reference_contexts(plan: &LegacyProjectImportPlan) -> LegacyProjectImportContexts {
        LegacyProjectImportContexts {
            instruments: contexts(plan),
            mod_modules: actual_contexts(plan.mod_grid_source()).0,
        }
    }
    fn reference_open_contexts(
        report: &LegacyProjectOpenContextReport<'_>,
    ) -> LegacyProjectImportContexts {
        LegacyProjectImportContexts {
            instruments: super::super::super::super::super::super::inputs_with_bindings(
                report
                    .graphs()
                    .iter()
                    .map(|graph| (graph.graph(), graph.bindings().to_vec())),
                report.mixer(),
                report.instruments(),
            ),
            mod_modules: actual_contexts(report.mod_grid_source()).0,
        }
    }
    #[test]
    fn actual_host_instances_resolve_matrix_references_and_empty_script_intent_with_plain_receipts()
    {
        let raw = reference_source();
        let mut owner = owner();
        let plan = owner
            .plan_legacy_project_import(reference_request(&raw), join_limits())
            .unwrap();
        let (mod_modules, host_ids) = actual_contexts(plan.mod_grid_source());
        let prepared = plan
            .prepare_with_mod_grids(
                &owner,
                LegacyProjectImportContexts {
                    instruments: contexts(&plan),
                    mod_modules,
                },
            )
            .unwrap();
        let data = prepared.snapshot().candidate().data();
        let source_node = |key| LegacyScopedModNodeKey {
            graph: LegacyModGraphKey::new(u32::MAX),
            node: LegacyModNodeKey::new(key),
        };
        let native_node = |key| {
            plan.mod_grids()
                .nodes()
                .iter()
                .find(|row| row.source() == source_node(key))
                .unwrap()
                .node()
        };
        let matrix = data
            .mod_grids
            .iter()
            .flat_map(|grid| &grid.data().nodes)
            .find_map(|node| {
                if node.id == native_node(12)
                    && let ModGridConfig::Module { definition, .. } = &node.config
                    && let NodeDefinition::ModMatrix(matrix) = definition.as_ref()
                {
                    Some(matrix)
                } else {
                    None
                }
            })
            .unwrap();
        assert!(
            matches!(matrix.slots()[0].source,Some(ModulationSource::Signal {node,..}) if node==native_node(1000))
        );
        assert_eq!(
            matrix.slots()[0].destination.as_ref().unwrap().node,
            native_node(21)
        );
        assert_eq!(matrix.slots()[0].amount.as_bipolar().as_f32(), -0.375);
        let (candidate, receipts) = prepared.into_parts();
        assert_eq!(receipts.mod_grids().modules().len(), 7);
        for report in receipts.mod_grids().modules() {
            let actual = host_ids[&report.source()];
            assert_eq!(report.host_address().unwrap().kind(), actual.module_type);
            assert_eq!(
                report.host_address().unwrap().instance().as_u16(),
                actual.instance
            );
        }
        let script = receipts
            .mod_grids()
            .modules()
            .iter()
            .find(|row| row.source() == source_node(11))
            .unwrap();
        assert_eq!(script.ignored_parameters().len(), 2);
        assert_eq!(script.ignored_parameters()[0].key(), "ignored_knob");
        assert_eq!(script.ignored_parameters()[0].raw(), "0.125");
        assert_eq!(script.defaulted_fields().len(), 2);
        let _publication = owner.commit(candidate).unwrap();
        let snapshot = owner.snapshot();
        let encoded = serde_json::to_string(snapshot.document()).unwrap();
        let decoded = synth_project_v2::document::ProjectDocument::decode_json(
            &encoded,
            snapshot.assets(),
            synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(encoded.len()),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(decoded.data(), snapshot.document().data());
        let copy = independent_copy(snapshot.clone());
        assert_ne!(
            copy.snapshot().document().data().allocation.namespace(),
            snapshot.document().data().allocation.namespace()
        );
        assert_eq!(copy.snapshot().document().data().mod_grids.len(), 2);
        for grid in &snapshot.document().data().mod_grids {
            for node in &grid.data().nodes {
                if let ModGridConfig::Module { definition, .. } = &node.config
                    && let NodeDefinition::Script(script) = definition.as_ref()
                {
                    assert!(script.source().as_str().is_empty());
                    let expected = if script.parameters().entries().is_empty() {
                        0
                    } else {
                        2
                    };
                    assert_eq!(script.parameter_state().values().len(), expected);
                }
            }
        }
        let imported = snapshot
            .document()
            .data()
            .mod_grids
            .iter()
            .flat_map(|grid| &grid.data().nodes)
            .find_map(|node| {
                if node.id == script.node() {
                    if let ModGridConfig::Module { definition, .. } = &node.config
                        && let NodeDefinition::Script(definition) = definition.as_ref()
                    {
                        Some(definition)
                    } else {
                        None
                    }
                } else {
                    None
                }
            })
            .unwrap();
        for row in script.ignored_parameters() {
            let key =
                synth_project_v2::values::ParameterKey::try_from(row.key().to_owned()).unwrap();
            assert_eq!(imported.parameters().get(&key), Some(row.parameter()));
            let old_value: f32 = serde_json::from_str(row.raw()).unwrap();
            assert_eq!(
                imported
                    .parameter_state()
                    .value(row.parameter())
                    .unwrap()
                    .as_f32(),
                old_value
            );
        }
        let copied_snapshot = copy.snapshot();
        let copied_script = copied_snapshot
            .document()
            .data()
            .mod_grids
            .iter()
            .flat_map(|grid| &grid.data().nodes)
            .find_map(|node| {
                if let ModGridConfig::Module { definition, .. } = &node.config
                    && let NodeDefinition::Script(definition) = definition.as_ref()
                    && definition.parameters().entries().len() == 2
                {
                    Some(definition)
                } else {
                    None
                }
            })
            .unwrap();
        assert_eq!(copied_script.parameter_state(), imported.parameter_state());
        let debug = format!("{:?}", receipts.mod_grids());
        for authority in [
            "ProjectSnapshot",
            "ExpectedRevision",
            "SavedMatrixDraft",
            "LegacyModuleIdentityPlan",
        ] {
            assert!(!debug.contains(authority));
        }
    }
    #[test]
    fn all_sixty_five_matrix_numeric_roles_and_effective_coercions_use_the_actual_host() {
        let mut raw = reference_source();
        let (_, descriptor) =
            pertylizer::module_factory::create_voice_module(ModuleType::ModMatrix).unwrap();
        let mut params = serde_json::Map::new();
        for parameter in &descriptor.parameters {
            params.insert(parameter.type_id.clone(), json!(parameter.id.as_f32()));
        }
        assert_eq!(params.len(), 65);
        params.insert("grid_size".into(), json!(-3.75));
        params.insert("slot_1_source".into(), json!(999.75));
        params.insert("slot_1_dest".into(), json!(-12.5));
        params.insert("slot_1_amount".into(), json!(2.75));
        params.insert("slot_1_enabled".into(), json!(0.5));
        params.insert("slot_2_enabled".into(), json!(0.5000000298023224_f64));
        raw["song"]["mod_graphs"][0]["nodes"]["12"]["Module"]["params"] = params.into();
        let owner = owner();
        let plan = owner
            .plan_legacy_project_import(reference_request(&raw), join_limits())
            .unwrap();
        let prepared = plan
            .prepare_with_mod_grids(&owner, reference_contexts(&plan))
            .unwrap();
        let (_, receipts) = prepared.into_parts();
        let report = receipts
            .mod_grids()
            .modules()
            .iter()
            .find(|row| row.source().graph.get() == u32::MAX && row.source().node.get() == 12)
            .unwrap();
        assert_eq!(report.parameters().len(), 65);
        assert!(report.defaulted_fields().is_empty());
        assert!(
            report
                .parameters()
                .iter()
                .any(|row| row.key() == "slot_1_source" && row.raw() == "999.75")
        );
    }
    #[test]
    fn unbound_matrix_refs_and_incomplete_or_foreign_effective_contexts_preserve_owner_then_retry()
    {
        let raw = reference_source();
        let owner = owner();
        let before = owner.snapshot();
        let plan = owner
            .plan_legacy_project_import(reference_request(&raw), join_limits())
            .unwrap();
        for mode in 0..4 {
            let mut contexts = reference_contexts(&plan);
            let kind = if mode < 2 {
                ModuleType::ModMatrix
            } else {
                ModuleType::Script
            };
            let context = contexts
                .mod_modules
                .iter_mut()
                .find(|context| context.kind == kind)
                .unwrap();
            match mode {
                0 => {
                    let _removed = context.effective.pop().unwrap();
                }
                1 => {
                    context.effective[0] =
                        Param::ModMatrix(ModMatrixParam::GridSize(ModMatrixGridSize::Grid1x1))
                }
                2 => context.effective.push(Param::sample_select(0)),
                _ => context.constructor.push(Param::sample_select(0)),
            }
            assert!(
                plan.prepare_with_mod_grids(&owner, contexts).is_err(),
                "mode={mode}"
            );
        }
        let mut missing = raw.clone();
        missing["song"]["mod_graphs"][0]["nodes"]
            .as_object_mut()
            .unwrap()
            .remove("1000");
        let failed = owner
            .plan_legacy_project_import(reference_request(&missing), join_limits())
            .unwrap();
        assert!(
            failed
                .prepare_with_mod_grids(&owner, reference_contexts(&failed))
                .is_err()
        );
        let mut unknown = raw.clone();
        unknown["song"]["mod_graphs"][0]["nodes"]["12"]["Module"]["params"]["Grid Size"] = json!(1);
        let failed = owner
            .plan_legacy_project_import(reference_request(&unknown), join_limits())
            .unwrap();
        assert!(
            failed
                .prepare_with_mod_grids(&owner, reference_contexts(&plan))
                .is_err()
        );
        let mut invalid_name = raw.clone();
        invalid_name["song"]["mod_graphs"][0]["nodes"]["11"]["Module"]["params"][""] = json!(0.5);
        let failed = owner
            .plan_legacy_project_import(reference_request(&invalid_name), join_limits())
            .unwrap();
        assert!(
            failed
                .prepare_with_mod_grids(&owner, reference_contexts(&failed))
                .is_err()
        );
        assert_eq!(owner.snapshot().revision(), before.revision());
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        assert!(
            plan.prepare_with_mod_grids(&owner, reference_contexts(&plan))
                .is_ok()
        );
    }
    #[test]
    fn fresh_reference_opening_keeps_plain_complete_receipts_and_mints_only_after_admission() {
        let raw = reference_source();
        let calls = std::cell::Cell::new(0);
        let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
        let options = LegacyProjectOpenOptions {
            seed: None,
            excluded_namespaces: &[],
        };
        let failed = registry.open_legacy_project_contexts_with(
            reference_request(&raw),
            options,
            join_limits(),
            |report| {
                let mut contexts = reference_open_contexts(report);
                contexts
                    .mod_modules
                    .iter_mut()
                    .find(|context| context.kind == ModuleType::ModMatrix)
                    .unwrap()
                    .effective
                    .clear();
                Ok::<_, std::convert::Infallible>(contexts)
            },
            |bytes| {
                bytes.fill(102);
                Ok(())
            },
            |bytes| {
                calls.set(calls.get() + 1);
                bytes.fill(103);
                Ok(())
            },
        );
        assert!(failed.is_err());
        assert_eq!(calls.get(), 0);
        let (owner, receipts) = registry
            .open_legacy_project_contexts_with(
                reference_request(&raw),
                options,
                join_limits(),
                |report| Ok::<_, std::convert::Infallible>(reference_open_contexts(report)),
                |bytes| {
                    bytes.fill(102);
                    Ok(())
                },
                |bytes| {
                    calls.set(calls.get() + 1);
                    bytes.fill(103);
                    Ok(())
                },
            )
            .unwrap();
        assert_eq!(calls.get(), 1);
        assert_eq!(owner.snapshot().revision().ordinal().as_u64(), 0);
        assert_eq!(receipts.mod_grids().modules().len(), 7);
        let debug = format!("{receipts:?}");
        for authority in [
            "ProjectSnapshot",
            "ExpectedRevision",
            "SavedMatrixDraft",
            "LegacyModuleIdentityPlan",
        ] {
            assert!(!debug.contains(authority));
        }
    }
    #[test]
    fn actual_source_order_and_repeated_assignment_invocations_survive_import_reload_and_copy() {
        let mut raw = source();
        let a = raw["song"]["tracks"][0]["id"].clone();
        let b = raw["song"]["tracks"][1]["id"].clone();
        assert_ne!(a, b);
        raw["song"]["mod_graphs"][0]["assigned_tracks"] = json!([b, a, b]);
        raw["song"]["mod_graphs"][0]["connections"]
            .as_array_mut()
            .unwrap()
            .reverse();
        let old: pertylizer::project::ProjectFile = serde_json::from_value(raw.clone()).unwrap();
        let old_graphs: Vec<_> = old.song.mod_graphs().collect();
        assert_eq!(old_graphs[0].id.0, u32::MAX);
        assert_eq!(old_graphs[1].id.0, 0);
        assert_eq!(
            old_graphs[0]
                .assigned_tracks
                .iter()
                .map(|id| id.0)
                .collect::<Vec<_>>(),
            vec![
                u16::try_from(b.as_u64().unwrap()).unwrap(),
                u16::try_from(a.as_u64().unwrap()).unwrap(),
                u16::try_from(b.as_u64().unwrap()).unwrap()
            ]
        );
        let mut owner = owner();
        let plan = owner
            .plan_legacy_project_import(request(&raw), join_limits())
            .unwrap();
        let prepared = plan
            .prepare_with_mod_grids(&owner, all_contexts(&plan))
            .unwrap();
        let data = prepared.snapshot().candidate().data();
        let graphs = plan.mod_grids().graphs();
        assert_eq!(
            data.mod_grids
                .iter()
                .map(|g| g.data().id)
                .collect::<Vec<_>>(),
            graphs.iter().map(|g| g.graph()).collect::<Vec<_>>()
        );
        let bindings = plan.mod_grids().nodes();
        let native_node = |key| {
            bindings
                .iter()
                .find(|row| {
                    row.source()
                        == LegacyScopedModNodeKey {
                            graph: LegacyModGraphKey::new(u32::MAX),
                            node: LegacyModNodeKey::new(key),
                        }
                })
                .unwrap()
                .node()
        };
        let grid = data.mod_grids[0].data();
        assert_eq!(
            grid.nodes.iter().map(|n| n.id).collect::<Vec<_>>(),
            (0..11).map(native_node).collect::<Vec<_>>()
        );
        assert_eq!(
            grid.edges
                .iter()
                .map(|e| (e.from.node, e.to.node))
                .collect::<Vec<_>>(),
            vec![
                (native_node(1), native_node(7)),
                (native_node(0), native_node(6))
            ]
        );
        let native_track = |raw: &serde_json::Value| {
            plan.mixer()
                .tracks()
                .iter()
                .find(|row| row.source.get() == u16::try_from(raw.as_u64().unwrap()).unwrap())
                .unwrap()
                .track
        };
        assert_eq!(
            grid.assigned_tracks,
            vec![native_track(&b), native_track(&a), native_track(&b)]
        );
        let publication = owner.commit(prepared.into_parts().0).unwrap();
        let snapshot = publication.snapshot();
        let text = serde_json::to_string(snapshot.document()).unwrap();
        let restored = synth_project_v2::document::ProjectDocument::decode_json(
            &text,
            snapshot.assets(),
            synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(text.len()),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), snapshot.document().data());
        let copied = independent_copy(snapshot.clone());
        let after = copied.snapshot();
        let old = snapshot.document().data();
        let new = after.document().data();
        assert_eq!(
            old.mod_grids
                .iter()
                .map(|g| &g.data().name)
                .collect::<Vec<_>>(),
            new.mod_grids
                .iter()
                .map(|g| &g.data().name)
                .collect::<Vec<_>>()
        );
        assert_eq!(
            new.mod_grids[0].data().assigned_tracks,
            old.mod_grids[0]
                .data()
                .assigned_tracks
                .iter()
                .map(|id| {
                    let source_position = old
                        .tracks
                        .iter()
                        .position(|track| track.id() == *id)
                        .unwrap();
                    new.tracks[source_position].id()
                })
                .collect::<Vec<_>>()
        );
        let mut unversioned: serde_json::Value = serde_json::from_str(&text).unwrap();
        unversioned["mod_grids"][0]
            .as_object_mut()
            .unwrap()
            .remove("version");
        assert!(
            serde_json::from_str::<synth_project_v2::document::ProjectCandidate>(
                &unversioned.to_string()
            )
            .unwrap_err()
            .to_string()
            .contains("missing field `version`")
        );
    }
}
