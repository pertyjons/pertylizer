//! Composition must preserve qualified fields and return recoverable owner loss.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use synth_core::{InstrumentId as LegacyId, ModuleType};
use synth_project_v2::{authoring::AllocationBatch, document::ProjectDocument};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
        },
        saved_metadata::SavedMetadataTagCount,
        saved_modules::SavedModuleCount,
    },
    conversion::{
        catalogue::Catalogue, graph_parts::GraphSourceLimits, project::*, report::*, source::*,
    },
};
fn limits() -> InstrumentPreparationLimits {
    InstrumentPreparationLimits {
        fields: SourceRecordFieldCount::new(100),
        tags: SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
        effect_order: LegacyEffectOrderCount::new(100),
        groups: ProjectGroupLimits {
            fields: SourceRecordFieldCount::new(100),
            groups: ProjectGroupCount::new(100),
            members: ProjectGroupMemberCount::new(100),
            ports: ProjectExposedPortCount::new(100),
        },
    }
}
fn node(id: &str, kind: ModuleType) -> Value {
    json!({"id":id,"type":kind,"position":[1.25,-2.5],"parameters":{}})
}
fn row(id: u64) -> Value {
    let effect = format!("{}-2", ModuleType::Delay.prefix());
    json!({"id":id,"name":"Instrument","description":"Source","volume":0.5,"unknown_owner":125,"patch":{"name":"Patch","version":"Source version","color":"#12345678","unknown_patch":"kept in report","modules":[node("osc-3",ModuleType::Oscillator),node("amp-1",ModuleType::Amplifier),node(&effect,ModuleType::Delay)],"connections":[{"from":["osc-3","out"],"to":["amp-1","in"]}],"settings":{"octave_offset":3,"effect_chain_order":[effect]},"groups":[{"id":0,"name":"Mixed","members":["amp-1",effect],"collapsed":true,"position":[2,3]}]}})
}
fn prepare(
    f: &shared::Fixture,
    id: u64,
    allocation: AllocationBatch,
) -> Result<InstrumentPreparation, InstrumentPreparationError> {
    prepare_project_instrument(
        InstrumentPreparationContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            source_id: LegacyId::new(id),
            resources: None,
            limits: limits(),
        },
        allocation,
    )
}
fn append(f: &mut shared::Fixture, prepared: PreparedProjectInstrument) {
    f.candidate.instruments.push(prepared.instrument);
    f.candidate.editor.layouts.push(prepared.layout);
}
fn document(f: &shared::Fixture) -> ProjectDocument {
    let mut data = f.candidate.clone();
    data.allocation = f.allocation.candidate_snapshot(&f.authority).unwrap();
    data.validate(&f.assets).unwrap()
}
fn budget() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(20_000),
        encoded_bytes: ReportBytes::new(5_000_000),
        native_capture_bytes: ReportBytes::new(5_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(5_000_000),
    }
}
#[test]
fn composed_owner_keeps_controls_metadata_graph_order_output_groups_and_unknown_fields() {
    let mut f = shared::Fixture::new(&json!([row(7)]).to_string());
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let result = prepare(&f, 7, allocation).unwrap();
    f.allocation = result.allocation;
    let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
        panic!("retained");
    };
    let instrument = &prepared.instrument;
    assert_eq!(instrument.name, "Instrument");
    assert_eq!(instrument.channel.mix.volume.as_normalized().as_f32(), 0.5);
    assert_eq!(instrument.patch.metadata.name, "Patch");
    assert_eq!(instrument.performance.preview_octave.as_i32(), 3);
    assert_eq!(instrument.patch.graph.nodes.len(), 2);
    assert_eq!(instrument.channel.inserts.nodes.len(), 1);
    assert_eq!(instrument.channel.insert_order.len(), 1);
    assert!(instrument.patch.graph.output.is_some());
    assert_eq!(prepared.layout.groups[0].members.len(), 2);
    assert!(
        prepared
            .bindings
            .resolve(f.capture.primary(), prepared.bindings.scope(), "amp-1")
            .is_ok()
    );
    append(&mut f, *prepared);
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    let receipt = trace.emit_report(&mut report).unwrap();
    assert!(receipt.mono().endpoint().is_some());
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    let text = report.export_json();
    assert!(text.contains("unknown_owner"));
    assert!(text.contains("unknown_patch"));
    assert!(text.contains("v1_instrument_native_owner_defaults_v1"));
}
#[test]
fn missing_or_unreadable_required_patch_returns_same_batch_and_does_not_lose_valid_siblings() {
    for broken in [
        json!({"id":7}),
        json!({"id":7,"patch":false}),
        json!({"id":7,"patch":{"modules":[],"connections":false}}),
    ] {
        let mut f = shared::Fixture::new(&json!([broken, row(8)]).to_string());
        let before = f.allocation.candidate_snapshot(&f.authority).unwrap();
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let result = prepare(&f, 7, allocation).unwrap();
        f.allocation = result.allocation;
        let InstrumentPreparationOutcome::Omitted { trace: omitted } = result.outcome else {
            panic!("omitted owner");
        };
        assert_eq!(
            f.allocation.candidate_snapshot(&f.authority).unwrap(),
            before
        );
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let result = prepare(&f, 8, allocation).unwrap();
        f.allocation = result.allocation;
        let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
            panic!("retained sibling");
        };
        append(&mut f, *prepared);
        let native = document(&f);
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        omitted.emit_report(&mut report).unwrap();
        let _receipt = trace.emit_report(&mut report).unwrap();
        assert!(
            report
                .finish()
                .unwrap()
                .export_json()
                .contains("invalid_topology")
        );
    }
}
#[test]
fn a_constructed_omitted_owner_cannot_be_reported_as_absent() {
    let mut f = shared::Fixture::new(r#"[{"id":7}]"#);
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let result = prepare(&f, 7, allocation).unwrap();
    f.allocation = result.allocation;
    let InstrumentPreparationOutcome::Omitted { trace } = result.outcome else {
        panic!("omitted");
    };
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = f
        .owners
        .resolve(
            f.capture.primary(),
            &f.allocation,
            &f.authority,
            ProjectOwnerKey::Instrument(LegacyId::new(7)),
        )
        .unwrap()
    else {
        panic!("reservation");
    };
    let metadata=serde_json::from_value(json!({"name":"Invalid resurrection","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]})).unwrap();
    f.candidate
        .instruments
        .push(shared::instrument(*owner, &metadata));
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(trace.emit_report(&mut report).is_err());
    assert!(report.finish().is_err());
}
#[test]
fn whole_project_sidechain_pass_can_bind_after_independent_instrument_construction() {
    let mut a = row(7);
    a["sidechain_source_id"] = json!(8);
    let mut f = shared::Fixture::new(&json!([a, row(8)]).to_string());
    let mut traces = Vec::new();
    for id in [7, 8] {
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let result = prepare(&f, id, allocation).unwrap();
        f.allocation = result.allocation;
        let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
            panic!("retained");
        };
        append(&mut f, *prepared);
        traces.push(trace);
    }
    let mut sides = Vec::new();
    for (index, id) in [7, 8].into_iter().enumerate() {
        let side = convert_instrument_sidechain(
            &f.owners,
            &f.allocation,
            &f.authority,
            LegacyId::new(id),
            &f.candidate.instruments,
            limits().fields,
        )
        .unwrap();
        side.apply_to(&mut f.candidate.instruments[index]).unwrap();
        sides.push(side);
    }
    assert!(f.candidate.instruments[0].performance.sidechain.is_some());
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    let receipts: Vec<_> = traces
        .into_iter()
        .map(|trace| trace.emit_report(&mut report).unwrap())
        .collect();
    assert_eq!(receipts.len(), 2);
    for side in sides {
        side.emit_report(&mut report).unwrap();
    }
    report.finish().unwrap().verify_candidate(&native).unwrap();
}
#[test]
fn default_tampering_and_child_budget_failure_poison_the_aggregate_report() {
    for case in 0..3 {
        let mut f = shared::Fixture::new(&json!([row(7)]).to_string());
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let result = prepare(&f, 7, allocation).unwrap();
        f.allocation = result.allocation;
        let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
            panic!("retained");
        };
        append(&mut f, *prepared);
        if case == 0 {
            f.candidate.instruments[0].trim = serde_json::from_str("0.5").unwrap();
        }
        if case == 1 {
            f.candidate.instruments[0].patch.metadata.name = "changed".into();
        }
        let native = document(&f);
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if case == 2 {
            limits.entries = ReportEntries::new(5);
        }
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}
#[test]
fn missing_sampler_scope_is_a_fatal_handoff_instead_of_an_unsupported_kind_omission() {
    let f = shared::Fixture::new(
        &json!([{"id":7,"patch":{"modules":[node("sam-1",ModuleType::Sampler)],"connections":[]}}])
            .to_string(),
    );
    let result = prepare_project_instrument(
        InstrumentPreparationContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            source_id: LegacyId::new(7),
            resources: None,
            limits: limits(),
        },
        f.allocation,
    );
    assert!(matches!(
        result,
        Err(InstrumentPreparationError::MissingSamplerResources)
    ));
}

fn resources(f: &mut shared::Fixture) -> synth_v1_import::conversion::sampler::SamplerLibrary {
    use synth_v1_import::{
        authoring::legacy_sample_assets::*,
        conversion::{sample_library::*, sampler::*},
    };
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let library = convert_sample_library(
        f.capture.clone(),
        allocation,
        f.authority.snapshot().namespace(),
        &Catalogue::builtin().unwrap(),
        LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(100_000),
                    pcm: LegacyPcmBytes::new(100_000),
                },
                total_pcm: LegacyPcmBytes::new(100_000),
                samples: LibrarySampleCount::new(100),
            },
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
    )
    .unwrap();
    prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
    )
    .unwrap()
}
#[test]
fn sampler_resources_compose_in_the_original_owner_batch_and_emit_the_v5_report() {
    let mut f = shared::Fixture::new(
        &json!([{"id":7,"patch":{"modules":[node("sam-1",ModuleType::Sampler)],"connections":[]}}])
            .to_string(),
    );
    let resources = resources(&mut f);
    f.candidate.sampling = resources.sampling;
    for asset in resources.assets.iter() {
        let _id = f
            .assets
            .insert_lease(
                resources
                    .assets
                    .lease(asset.id(), asset.encoding())
                    .unwrap(),
            )
            .unwrap();
    }
    let result = prepare_project_instrument(
        InstrumentPreparationContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            source_id: LegacyId::new(7),
            resources: Some(resources.bindings),
            limits: limits(),
        },
        resources.allocation,
    )
    .unwrap();
    f.allocation = result.allocation;
    let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
        panic!("retained sampler");
    };
    assert!(matches!(
        prepared.instrument.patch.graph.nodes[0].definition,
        synth_project_v2::graph::NodeDefinition::Sampler(_)
    ));
    append(&mut f, *prepared);
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v5(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    resources.library_trace.emit_report(&mut report).unwrap();
    let _receipt = trace.emit_report(&mut report).unwrap();
    report.finish().unwrap().verify_candidate(&native).unwrap();
}
#[test]
fn foreign_resources_fresh_batches_and_trusted_graph_limits_fail_without_committing() {
    for case in 0..3 {
        let mut f = shared::Fixture::new(&json!([row(7)]).to_string());
        let before = f.authority.snapshot();
        let mut foreign = shared::Fixture::new(&json!([row(7)]).to_string());
        let foreign_resources = resources(&mut foreign);
        let mut bounds = limits();
        if case == 2 {
            bounds.graph.modules = SavedModuleCount::new(1);
        }
        let allocation = if case == 1 {
            f.authority.begin()
        } else {
            std::mem::replace(&mut f.allocation, f.authority.begin())
        };
        let result = prepare_project_instrument(
            InstrumentPreparationContext {
                owners: &f.owners,
                authority: &f.authority,
                catalogue: &Catalogue::builtin().unwrap(),
                source_id: LegacyId::new(7),
                resources: if case == 0 {
                    Some(foreign_resources.bindings)
                } else {
                    None
                },
                limits: bounds,
            },
            allocation,
        );
        match case {
            0 => assert!(matches!(result, Err(InstrumentPreparationError::Context))),
            1 => assert!(matches!(
                result,
                Err(InstrumentPreparationError::Reservation(
                    ProjectReservationError::BatchContext
                ))
            )),
            _ => assert!(matches!(
                result,
                Err(InstrumentPreparationError::Graph(
                    synth_v1_import::conversion::graph_parts::GraphConversionError::Limit
                ))
            )),
        }
        assert_eq!(f.authority.snapshot(), before);
    }
}

#[test]
fn decoded_wave_assets_and_selected_sampler_maps_survive_composition_with_v5_only_reporting() {
    use std::{io::Cursor, sync::Arc};
    use synth_project_v2::{format::FormatReadLimits, json::CanonicalJsonDepth};
    let mut cursor = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut cursor,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for value in [0.1f32, 0.4, 0.3, 0.2] {
        writer.write_sample(value).unwrap();
    }
    writer.finalize().unwrap();
    let mut sampler = node("sam-1", ModuleType::Sampler);
    sampler["parameters"] = json!({"sample_select":{"sample_id":1}});
    let primary=json!({"file_type":"project","version":"1.1","instruments":[{"id":7,"patch":{"modules":[sampler],"connections":[]}}]}).to_string();
    let mut capture = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(2),
        CaptureLimits {
            members: SourceMemberCount::new(2),
            names: SourceNameBytes::new(100),
            payload: SourcePayloadBytes::new(100_000),
            values: JsonValueCount::new(10_000),
            pointers: JsonPointerBytes::new(1_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    capture
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            primary.as_bytes(),
        )
        .unwrap();
    capture
        .admit_member(
            &SourceMemberName::parse("samples/1.wav".into()).unwrap(),
            &cursor.into_inner(),
        )
        .unwrap();
    let capture = Arc::new(capture.finish().unwrap());
    for version in [4, 5] {
        let mut f = shared::Fixture::from_capture(capture.clone());
        let resources = resources(&mut f);
        assert_eq!(resources.sampling.samples().len(), 1);
        let synth_v1_import::conversion::sampler::SamplerResourceResolution::Retained(selected) =
            resources
                .bindings
                .resolve(&f.capture, synth_core::SampleId::new(1))
                .unwrap()
        else {
            panic!("selected source sample");
        };
        let selected_map = selected.map();
        let selected_sample = selected.sample().unwrap();
        f.candidate.sampling = resources.sampling;
        for asset in resources.assets.iter() {
            let _id = f
                .assets
                .insert_lease(
                    resources
                        .assets
                        .lease(asset.id(), asset.encoding())
                        .unwrap(),
                )
                .unwrap();
        }
        let result = prepare_project_instrument(
            InstrumentPreparationContext {
                owners: &f.owners,
                authority: &f.authority,
                catalogue: &Catalogue::builtin().unwrap(),
                source_id: LegacyId::new(7),
                resources: Some(resources.bindings),
                limits: limits(),
            },
            resources.allocation,
        )
        .unwrap();
        f.allocation = result.allocation;
        let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
            panic!("sampler with PCM");
        };
        let synth_project_v2::graph::NodeDefinition::Sampler(sampler) =
            &prepared.instrument.patch.graph.nodes[0].definition
        else {
            panic!("sampler definition");
        };
        assert_eq!(sampler.map, selected_map);
        let map = f
            .candidate
            .sampling
            .maps()
            .iter()
            .find(|map| map.id() == sampler.map)
            .unwrap();
        assert_eq!(map.zones()[0].sample(), selected_sample);
        append(&mut f, *prepared);
        let native = document(&f);
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = if version == 5 {
            ReportBuilder::new_v5(f.capture.clone(), &native, &catalogue, budget())
        } else {
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget())
        }
        .unwrap();
        resources.library_trace.emit_report(&mut report).unwrap();
        if version == 5 {
            let _receipt = trace.emit_report(&mut report).unwrap();
            let complete = report.finish().unwrap();
            complete.verify_candidate(&native).unwrap();
            assert!(complete.export_json().contains("decoded_sample"));
        } else {
            assert!(trace.emit_report(&mut report).is_err());
            assert!(report.finish().is_err());
        }
    }
}

#[test]
fn resources_from_the_same_capture_in_another_batch_are_rejected_before_construction() {
    let mut f = shared::Fixture::new(&json!([row(7)]).to_string());
    let original = std::mem::replace(&mut f.allocation, f.authority.begin());
    let other = resources(&mut f);
    assert!(std::sync::Arc::ptr_eq(
        other.bindings.capture().primary(),
        f.capture.primary()
    ));
    let result = prepare_project_instrument(
        InstrumentPreparationContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            source_id: LegacyId::new(7),
            resources: Some(other.bindings),
            limits: limits(),
        },
        original,
    );
    assert!(matches!(result, Err(InstrumentPreparationError::Context)));
}
#[test]
fn positional_instrument_and_patch_records_keep_indexed_source_paths_end_to_end() {
    let mut source = vec![Value::Null; 22];
    source[0] = json!(7);
    source[1] = json!("Positional");
    source[21] = json!([
        "Positional patch",
        null,
        "1",
        null,
        null,
        null,
        [],
        [
            ["osc-3", "oscillator", [0, 0]],
            ["amp-1", "amplifier", [1, 2]]
        ],
        [[["osc-3", "out"], ["amp-1", "in"]]]
    ]);
    let mut f = shared::Fixture::new(&json!([source]).to_string());
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let result = prepare(&f, 7, allocation).unwrap();
    f.allocation = result.allocation;
    let InstrumentPreparationOutcome::Retained { prepared, trace } = result.outcome else {
        panic!("retained positional owner");
    };
    assert_eq!(prepared.instrument.name, "Positional");
    assert_eq!(prepared.instrument.patch.metadata.name, "Positional patch");
    assert_eq!(prepared.bindings.scope().as_str(), "/instruments/0/21");
    append(&mut f, *prepared);
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    let _receipt = trace.emit_report(&mut builder).unwrap();
    let report: Value = serde_json::from_str(builder.finish().unwrap().export_json()).unwrap();
    let rows = report["entries"].as_array().unwrap();
    assert!(
        rows.iter()
            .any(|row| row["source_path"] == "/instruments/0/0"
                && row["action"]["destination"]["kind"] == "entity")
    );
    assert!(rows.iter().any(|row| {
        row["source_path"]
            .as_str()
            .is_some_and(|path| path.starts_with("/instruments/0/21/7/"))
    }));
    assert!(!rows.iter().any(|row| {
        row["source_path"]
            .as_str()
            .is_some_and(|path| path.contains("/instruments/0/patch"))
    }));
}

fn prepare_set(
    f: &shared::Fixture,
    allocation: AllocationBatch,
) -> Result<PreparedInstrumentSet, InstrumentSetError> {
    prepare_project_instruments(
        InstrumentSetContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            resources: None,
            limits: limits(),
        },
        allocation,
    )
}
fn append_set(f: &mut shared::Fixture, set: PreparedInstrumentSet) -> InstrumentSetTrace {
    f.allocation = set.allocation;
    f.candidate.instruments = set.instruments;
    f.candidate.editor.layouts.extend(set.layouts);
    set.trace
}
#[test]
fn instrument_set_binds_forward_and_cyclic_sidechains_and_reports_every_retained_owner() {
    let mut a = row(7);
    a["sidechain_source_id"] = json!(8);
    let mut b = row(8);
    b["sidechain_source_id"] = json!(7);
    let mut f = shared::Fixture::new(&json!([a, b]).to_string());
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let set = prepare_set(&f, allocation).unwrap();
    assert_eq!(set.bindings.len(), 2);
    assert!(
        set.bindings
            .contains_key(&ProjectOwnerKey::Instrument(LegacyId::new(7)))
    );
    assert!(
        set.bindings
            .contains_key(&ProjectOwnerKey::Instrument(LegacyId::new(8)))
    );
    for (index, target) in [(0, 1), (1, 0)] {
        let tap = set.instruments[index].performance.sidechain.unwrap();
        assert_eq!(
            tap.owner,
            synth_project_v2::document::AudioTapOwner::Channel(set.instruments[target].channel.id)
        );
        assert_eq!(
            tap.position,
            synth_project_v2::document::TapPosition::PreFader
        );
    }
    let trace = append_set(&mut f, set);
    f.candidate.instruments.reverse();
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    let outputs = trace.emit_report(&mut report).unwrap();
    assert_eq!(outputs.len(), 2);
    assert!(
        outputs[&ProjectOwnerKey::Instrument(LegacyId::new(7))]
            .mono()
            .endpoint()
            .is_some()
    );
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    let text = report.export_json();
    assert!(text.contains("v1_sidechain_previous_callback_timing"));
    assert!(text.contains("v1_sidechain_cycle_rejected"));
    for index in [0, 1] {
        let path = format!("/instruments/{index}/sidechain_source_id");
        assert!(report.entries().any(|entry| entry.path().as_str() == path));
    }
}
#[test]
fn instrument_set_omits_all_colliding_and_broken_owners_without_replacing_sidechain_targets() {
    let mut dependent_omitted = row(9);
    dependent_omitted["sidechain_source_id"] = json!(8);
    let mut dependent_ambiguous = row(10);
    dependent_ambiguous["sidechain_source_id"] = json!(7);
    let mut f = shared::Fixture::new(
        &json!([
            row(7), {"id":7}, false, {"id":8}, dependent_omitted, dependent_ambiguous
        ])
        .to_string(),
    );
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let set = prepare_set(&f, allocation).unwrap();
    assert_eq!(set.instruments.len(), 2);
    assert_eq!(
        set.bindings.keys().copied().collect::<Vec<_>>(),
        [
            ProjectOwnerKey::Instrument(LegacyId::new(9)),
            ProjectOwnerKey::Instrument(LegacyId::new(10))
        ]
    );
    assert!(
        set.instruments
            .iter()
            .all(|instrument| instrument.performance.sidechain.is_none())
    );
    let trace = append_set(&mut f, set);
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert_eq!(trace.emit_report(&mut report).unwrap().len(), 2);
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    let text = report.export_json();
    assert!(text.contains("invalid_identity"));
    assert!(text.contains("invalid_topology"));
    assert!(text.contains("dependent_omission"));
    for path in [
        "/instruments/0",
        "/instruments/1",
        "/instruments/2",
        "/instruments/3",
    ] {
        assert!(text.contains(path), "{path}");
    }
    for index in [0, 1] {
        let path = format!("/instruments/{index}");
        assert!(report.entries().any(|entry| entry.path().as_str() == path
            && matches!(
                entry.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidIdentity
                }
            )));
    }
}
#[test]
fn instrument_set_report_refuses_removed_owners_and_added_owners_after_an_empty_preparation() {
    for empty in [false, true] {
        let mut f = shared::Fixture::new(if empty {
            "[]"
        } else {
            r#"[{"id":7,"patch":{"modules":[],"connections":[]}}, {"id":8,"patch":{"modules":[],"connections":[]}}]"#
        });
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let set = prepare_set(&f, allocation).unwrap();
        let trace = append_set(&mut f, set);
        let native = if empty {
            let mut other = shared::Fixture::new(&json!([row(99)]).to_string());
            let allocation = std::mem::replace(&mut other.allocation, other.authority.begin());
            let set = prepare_set(&other, allocation).unwrap();
            let _trace = append_set(&mut other, set);
            document(&other)
        } else {
            let _removed = f.candidate.instruments.pop().unwrap();
            // Remove the matching instrument-scoped layout as well so the
            // candidate remains valid and report-set checking is what fails.
            let _removed_layout = f.candidate.editor.layouts.pop().unwrap();
            document(&f)
        };
        let catalogue = Catalogue::builtin().unwrap();
        let mut report =
            ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
        assert!(matches!(
            trace.emit_report(&mut report),
            Err(ReportError::Destination)
        ));
        assert!(report.finish().is_err());
    }
}
fn assert_empty_pool_report(
    f: &mut shared::Fixture,
    set: PreparedInstrumentSet,
    reason: Normalization,
) {
    assert!(set.instruments.is_empty());
    let trace = append_set(f, set);
    let native = document(f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(trace.emit_report(&mut builder).unwrap().is_empty());
    let report = builder.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    let rows: Vec<_> = report.entries().collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path().as_str(), "/instruments");
    assert_eq!(rows[0].native_json(), Some("[]"));
    assert!(
        matches!(rows[0].action(), ReportAction::Normalized {reason: actual, policy, destination:ReportDestination::SnapshotField{field},..} if *actual==reason && policy.as_str()=="v1_instrument_pool_empty_v1" && field.as_str()=="/instruments")
    );
}
#[test]
fn instrument_set_checks_original_batch_repairs_unavailable_pools_and_aborts_on_late_child_failure()
{
    let mut f = shared::Fixture::new("[]");
    assert!(matches!(
        prepare_set(&f, f.authority.begin()),
        Err(InstrumentSetError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let set = prepare_set(&f, allocation).unwrap();
    assert!(set.instruments.is_empty());
    let trace = append_set(&mut f, set);
    let native = document(&f);
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v4(f.capture.clone(), &native, &catalogue, budget()).unwrap();
    assert!(trace.emit_report(&mut report).unwrap().is_empty());
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    let rows: Vec<_> = report.entries().collect();
    assert_eq!(rows.len(), 1);
    assert_eq!(rows[0].path().as_str(), "/instruments");
    assert_eq!(rows[0].native_json(), Some("[]"));
    assert!(
        matches!(rows[0].action(),ReportAction::Exact{destination:ReportDestination::SnapshotField{field}} if field.as_str()=="/instruments")
    );
    for rows in ["null", "{}"] {
        let mut f = shared::Fixture::new(rows);
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let set = prepare_set(&f, allocation).unwrap();
        assert_empty_pool_report(&mut f, set, Normalization::NativeDefault);
    }
    let capture = std::sync::Arc::new(
        SourceCapture::plain(
            br#"{"file_type":"project","version":"1.1"}"#,
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(10_000),
                pointers: JsonPointerBytes::new(1_000_000),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                primary: synth_project_v2::format::FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    );
    let mut missing = shared::Fixture::from_capture(capture);
    let allocation = std::mem::replace(&mut missing.allocation, missing.authority.begin());
    let set = prepare_set(&missing, allocation).unwrap();
    assert_empty_pool_report(&mut missing, set, Normalization::NativeDefault);
    let mut second = row(8);
    second["patch"]["modules"]
        .as_array_mut()
        .unwrap()
        .push(node("sam-1", ModuleType::Sampler));
    let mut f = shared::Fixture::new(&json!([row(7), second]).to_string());
    let before = f.authority.snapshot();
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    assert!(matches!(
        prepare_set(&f, allocation),
        Err(InstrumentSetError::Instrument(
            InstrumentPreparationError::MissingSamplerResources
        ))
    ));
    assert_eq!(f.authority.snapshot(), before);
}

#[test]
fn empty_instrument_projection_keeps_unavailable_census_and_rejects_source_budget_and_field_limits()
{
    for budget_failure in [false, true] {
        let mut f = shared::Fixture::new("null");
        let key = ProjectOwnerKey::Instrument(LegacyId::new(0));
        assert!(matches!(
            f.owners.census().resolve(f.capture.primary(), key).unwrap(),
            ProjectOwnerResolution::UnavailablePool(_)
        ));
        let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
        let set = prepare_set(&f, allocation).unwrap();
        let trace = append_set(&mut f, set);
        assert!(matches!(
            f.owners.census().resolve(f.capture.primary(), key).unwrap(),
            ProjectOwnerResolution::UnavailablePool(_)
        ));
        let native = document(&f);
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = budget();
        if budget_failure {
            limits.entries = ReportEntries::new(0);
        }
        let capture = if budget_failure {
            f.capture.clone()
        } else {
            shared::Fixture::new("null").capture
        };
        let mut builder = ReportBuilder::new_v4(capture, &native, &catalogue, limits).unwrap();
        assert!(trace.emit_report(&mut builder).is_err());
        assert!(builder.finish().is_err());
    }
    let mut f = shared::Fixture::new("null");
    let before = f.authority.snapshot().clone();
    let allocation = std::mem::replace(&mut f.allocation, f.authority.begin());
    let mut constrained = limits();
    constrained.fields = SourceRecordFieldCount::new(1);
    assert!(matches!(
        prepare_project_instruments(
            InstrumentSetContext {
                owners: &f.owners,
                authority: &f.authority,
                catalogue: &Catalogue::builtin().unwrap(),
                resources: None,
                limits: constrained
            },
            allocation
        ),
        Err(InstrumentSetError::Record(SourceRecordError::Limit))
    ));
    assert_eq!(f.authority.snapshot(), &before);
}
