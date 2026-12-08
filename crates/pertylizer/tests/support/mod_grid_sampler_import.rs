#[allow(unused_imports)]
use synth_v1_import::prelude::*;
// Included in the joined project fixture; every effective context uses the V1 factory.
fn sampler_source(parameters: serde_json::Value) -> serde_json::Value {
    let mut raw = source();
    raw["song"]["mod_graphs"][0]["nodes"]["0"]["Module"]["module_type"] =
        json!(ModuleType::Sampler);
    raw["song"]["mod_graphs"][0]["nodes"]["0"]["Module"]["params"] = parameters;
    raw
}
fn sampler_request(raw: &serde_json::Value) -> LegacyProjectImportRequest {
    let mut request = request(raw);
    for path in ["samples/42.wav", "samples/16777216.wav"] {
        request
            .waves
            .push(crate::legacy_sample_asset_capture::capture(
                path,
                &crate::legacy_sample_asset_capture::wave(16, false, 48000, 1),
            ));
    }
    request
}
fn stored_sampler(
    data: &synth_project_v2::document::ProjectCandidate,
) -> &synth_project_v2::graph::SamplerDefinition {
    data.mod_grids
        .iter()
        .flat_map(|grid| &grid.data().nodes)
        .find_map(|node| match &node.config {
            ModGridConfig::Module { definition, .. } => match definition.as_ref() {
                NodeDefinition::Sampler(sampler) => Some(sampler),
                _ => None,
            },
            _ => None,
        })
        .unwrap()
}
#[test]
fn sampler_numeric_requests_bind_actual_v1_selection_and_preserve_raw_defaults() {
    for (request, selected) in [
        (None, 0),
        (Some(json!(0)), 0),
        (Some(json!(-17.5)), 0),
        (Some(json!(0.875)), 0),
        (Some(json!(1.75)), 1),
        (Some(json!(42)), 42),
        (Some(json!(16_777_217_u64)), 16_777_216),
    ] {
        let mut parameters = json!({});
        if let Some(value) = &request {
            parameters["sample_select"] = value.clone();
        }
        let raw = sampler_source(parameters);
        let mut owner = owner();
        let before = owner.snapshot();
        let plan = owner
            .plan_legacy_project_import(sampler_request(&raw), join_limits())
            .unwrap();
        let contexts = all_contexts(&plan);
        assert!(
            contexts.mod_modules[0]
                .effective
                .contains(&Param::sample_select(selected))
        );
        let prepared = plan.prepare_with_mod_grids(&owner, contexts).unwrap();
        let data = prepared.snapshot().candidate().data();
        let map = stored_sampler(data).map;
        let native_map = data
            .sampling
            .maps()
            .iter()
            .find(|value| value.id() == map)
            .unwrap();
        assert_eq!(native_map.zones().is_empty(), selected == 0);
        assert_eq!(owner.snapshot().document().data(), before.document().data());
        let (candidate, receipts) = prepared.into_parts();
        let module = &receipts.mod_grids().modules()[0];
        let report = module.sampler().unwrap();
        assert_eq!(report.binding().source.as_u64(), selected);
        assert_eq!(report.binding().map, map);
        assert_eq!(report.binding().sample.is_none(), selected == 0);
        assert_eq!(report.selection_was_defaulted(), request.is_none());
        assert_eq!(report.references().len(), usize::from(request.is_some()));
        if let Some(request) = request {
            assert_eq!(report.references()[0].raw(), request.to_string());
            assert_eq!(report.references()[0].source().as_u64(), selected);
        }
        assert_eq!(module.defaulted_fields().len(), 7);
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
        let copied = independent_copy(snapshot.clone());
        let copied_snapshot = copied.snapshot();
        let copied_data = copied_snapshot.document().data();
        let copied_map = stored_sampler(copied_data).map;
        assert_ne!(copied_map, map);
        let copied_map = copied_data
            .sampling
            .maps()
            .iter()
            .find(|value| value.id() == copied_map)
            .unwrap();
        assert_eq!(copied_map.zones().len(), usize::from(selected != 0));
        if let Some(sample) = report.binding().sample {
            assert_eq!(
                native_zone_sample(snapshot.document().data(), map),
                Some(sample)
            );
            let copied_sample = copied_map.zones().first().unwrap().sample();
            assert_ne!(copied_sample, sample);
            assert!(
                copied_data
                    .sampling
                    .samples()
                    .iter()
                    .any(|value| value.id() == copied_sample)
            );
        }
    }
}
fn native_zone_sample(
    data: &synth_project_v2::document::ProjectCandidate,
    map: synth_project_v2::identity::SampleMapId,
) -> Option<synth_project_v2::identity::SampleId> {
    data.sampling
        .maps()
        .iter()
        .find(|value| value.id() == map)
        .unwrap()
        .zones()
        .first()
        .map(|zone| zone.sample())
}
#[test]
fn sampler_all_scalar_controls_match_actual_set_get_and_plain_receipts() {
    let raw = sampler_source(json!({
        "sample_select":1.75,"pitch_tracking":0,"level":0.375,
        "play_mode":1,"direction":1,"velocity_sensitivity":0.25,
        "fine_tune":-17.5,"start_offset":0.125
    }));
    let owner = owner();
    let plan = owner
        .plan_legacy_project_import(sampler_request(&raw), join_limits())
        .unwrap();
    let prepared = plan
        .prepare_with_mod_grids(&owner, all_contexts(&plan))
        .unwrap();
    let sampler = stored_sampler(prepared.snapshot().candidate().data());
    assert!(!sampler.pitch_tracking);
    assert_eq!(sampler.level.as_gain().as_f32(), 0.375);
    assert_eq!(sampler.fine_tune.as_cents().as_f32(), -17.5);
    let (_, receipts) = prepared.into_parts();
    let report = &receipts.mod_grids().modules()[0];
    assert_eq!(report.parameters().len(), 7);
    assert!(report.defaulted_fields().is_empty());
    assert_eq!(report.sampler().unwrap().binding().source.as_u64(), 1);
    let debug = format!("{:?}", receipts.mod_grids());
    for name in [
        "ProjectSnapshot",
        "SavedSamplerParameterDraft",
        "ExpectedRevision",
        "LegacySamplerBindingPlan",
    ] {
        assert!(!debug.contains(name), "staging authority escaped: {name}");
    }
}
#[test]
fn sampler_unbound_unknown_and_mismatching_contexts_refuse_atomically_then_retry() {
    let owner = owner();
    let before = owner.snapshot();
    let raw = sampler_source(json!({"sample_select":1}));
    let plan = owner
        .plan_legacy_project_import(sampler_request(&raw), join_limits())
        .unwrap();
    for selected in [999_u64, u64::MAX] {
        let invalid = sampler_source(json!({"sample_select":selected}));
        let failed = owner
            .plan_legacy_project_import(sampler_request(&invalid), join_limits())
            .unwrap();
        assert!(
            failed
                .prepare_with_mod_grids(&owner, all_contexts(&failed))
                .is_err()
        );
    }
    let unknown = sampler_source(json!({"Sample":1}));
    let failed = owner
        .plan_legacy_project_import(sampler_request(&unknown), join_limits())
        .unwrap();
    assert!(
        failed
            .prepare_with_mod_grids(&owner, all_contexts(&plan))
            .is_err()
    );
    for mode in 0..4 {
        let mut contexts = all_contexts(&plan);
        let context = &mut contexts.mod_modules[0];
        match mode {
            0 => context
                .effective
                .retain(|p| !matches!(p, Param::Sampler(SamplerParam::SampleSelect(_)))),
            1 => context.effective.iter_mut().for_each(|p| {
                if matches!(p, Param::Sampler(SamplerParam::SampleSelect(_))) {
                    *p = Param::sample_select(42);
                }
            }),
            2 => context.constructor.iter_mut().for_each(|p| {
                if matches!(p, Param::Sampler(SamplerParam::SampleSelect(_))) {
                    *p = Param::sample_select(1);
                }
            }),
            _ => context.effective.iter_mut().for_each(|p| {
                if matches!(p, Param::Sampler(SamplerParam::Level(_))) {
                    *p = Param::Sampler(SamplerParam::Level(synth_core::Gain::new(0.125)));
                }
            }),
        }
        assert!(
            plan.prepare_with_mod_grids(&owner, contexts).is_err(),
            "mode={mode}"
        );
    }
    for value in [json!({"sample_id":1}), json!(null), json!(true), json!("1")] {
        let invalid = sampler_source(json!({"sample_select":value}));
        assert!(
            SavedLegacyProject::parse_with_mod_grids(
                &invalid.to_string(),
                root_limits(),
                mod_limits()
            )
            .is_err()
        );
    }
    let text = raw.to_string();
    for numeric in ["1e999", "-1e999", "1e-999"] {
        let invalid = text.replace(
            "\"sample_select\":1",
            &format!("\"sample_select\":{numeric}"),
        );
        assert_ne!(invalid, text);
        assert!(
            SavedLegacyProject::parse_with_mod_grids(&invalid, root_limits(), mod_limits())
                .is_err()
        );
    }
    assert_eq!(owner.snapshot().revision(), before.revision());
    assert_eq!(owner.snapshot().document().data(), before.document().data());
    assert!(
        plan.prepare_with_mod_grids(&owner, all_contexts(&plan))
            .is_ok()
    );
}
#[test]
fn sampler_fresh_open_keeps_owned_reference_and_data_only_receipts() {
    let raw = sampler_source(json!({"sample_select":16_777_217_u64,"level":0.25}));
    let calls = std::cell::Cell::new(0);
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
    let options = LegacyProjectOpenOptions {
        seed: None,
        excluded_namespaces: &[],
    };
    let failed = registry.open_legacy_project_contexts_with(
        sampler_request(&raw),
        options,
        join_limits(),
        |report| {
            let mut contexts = open_contexts(report);
            contexts.mod_modules[0].effective.clear();
            Ok::<_, std::convert::Infallible>(contexts)
        },
        |bytes| {
            bytes.fill(97);
            Ok(())
        },
        |bytes| {
            calls.set(calls.get() + 1);
            bytes.fill(98);
            Ok(())
        },
    );
    assert!(failed.is_err());
    assert_eq!(calls.get(), 0);
    let (owner, receipts) = registry
        .open_legacy_project_contexts_with(
            sampler_request(&raw),
            options,
            join_limits(),
            |report| Ok::<_, std::convert::Infallible>(open_contexts(report)),
            |bytes| {
                bytes.fill(97);
                Ok(())
            },
            |bytes| {
                calls.set(calls.get() + 1);
                bytes.fill(98);
                Ok(())
            },
        )
        .unwrap();
    assert_eq!(calls.get(), 1);
    assert_eq!(owner.snapshot().revision().ordinal().as_u64(), 0);
    assert_eq!(
        receipts.mod_grids().modules()[0]
            .sampler()
            .unwrap()
            .binding()
            .source
            .as_u64(),
        16_777_216
    );
    let debug = format!("{receipts:?}");
    for name in [
        "ProjectSnapshot",
        "SavedSamplerParameterDraft",
        "ExpectedRevision",
        "LegacySamplerBindingPlan",
    ] {
        assert!(!debug.contains(name), "staging authority escaped: {name}");
    }
}
