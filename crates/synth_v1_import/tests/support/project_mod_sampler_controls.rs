//! Joined source/library/batch controls for the numeric Mod Grid Sampler profile.
use super::*;
use std::{io::Cursor, sync::Arc};
use synth_project_v2::{format::FormatReadLimits, graph::NodeDefinition, json::CanonicalJsonDepth};
use synth_v1_import::{
    authoring::legacy_sample_assets::*,
    conversion::{sample_library::*, sampler::*, source::*},
};

fn wave() -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut bytes,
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
    bytes.into_inner()
}
fn source(version: &str, params: Value, members: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut data = input();
    data["version"] = json!(version);
    data["song"]["mod_graphs"][0]["nodes"]["10"] =
        json!({"Module":{"module_type":"sampler","params":params,"seed":u64::MAX}});
    data["song"]["mod_graphs"][0]["connections"][1]["to_port"] = json!("pitch_cv");
    data["song"]["mod_graphs"][0]["connections"]
        .as_array_mut()
        .unwrap()
        .push(json!({"from":5,"from_port":"out","to":30,"to_port":"in"}));
    capture_data(data, members)
}
fn capture_data(data: Value, members: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut builder = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(members.len() + 1),
        CaptureLimits {
            members: SourceMemberCount::new(100),
            names: SourceNameBytes::new(10000),
            payload: SourcePayloadBytes::new(2_000_000),
            values: JsonValueCount::new(100000),
            pointers: JsonPointerBytes::new(2_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    builder
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            data.to_string().as_bytes(),
        )
        .unwrap();
    for (name, bytes) in members {
        builder
            .admit_member(&SourceMemberName::parse((*name).into()).unwrap(), bytes)
            .unwrap();
    }
    Arc::new(builder.finish().unwrap())
}
struct Prepared {
    f: Fixture,
    bindings: Arc<SamplerMapBindings>,
    library: LibraryTrace,
}
fn resources(capture: Arc<SourceCapture>) -> Prepared {
    attach_resources(
        reserve_notes(Fixture::from_capture(capture.clone(), &[], &[0])),
        capture,
    )
}
fn attach_resources(mut f: Fixture, capture: Arc<SourceCapture>) -> Prepared {
    let catalogue = Catalogue::builtin().unwrap();
    let library = convert_sample_library(
        capture,
        f.allocation,
        f.authority.snapshot().namespace(),
        &catalogue,
        LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(100000),
                    pcm: LegacyPcmBytes::new(100000),
                },
                total_pcm: LegacyPcmBytes::new(1_000_000),
                samples: LibrarySampleCount::new(100),
            },
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
    )
    .unwrap();
    let result = prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
    )
    .unwrap();
    f.allocation = result.allocation;
    f.candidate.sampling = result.sampling;
    f.assets = result.assets;
    Prepared {
        f,
        bindings: result.bindings,
        library: result.library_trace,
    }
}
fn prepare(
    f: &mut Fixture,
    bindings: Arc<SamplerMapBindings>,
    bounds: ProjectModGridLimits,
) -> Result<PreparedProjectModGrids, ProjectModGridError> {
    prepare_project_mod_grids(
        ProjectModGridContext {
            owners: &f.owners,
            authority: &f.authority,
            catalogue: &Catalogue::builtin().unwrap(),
            candidate: &f.candidate,
            bindings: &BTreeMap::new(),
            resources: Some(bindings),
            limits: bounds,
        },
        &mut f.allocation,
    )
}
fn install(prepared: &mut Prepared) -> ProjectModGridsTrace {
    let result = prepare(&mut prepared.f, prepared.bindings.clone(), limits()).unwrap();
    prepared.f.candidate.mod_grids = result.graphs;
    prepared.f.candidate.editor.layouts.extend(result.layouts);
    result.trace
}

#[test]
fn resource_capture_batch_sampling_and_raw_limits_refuse_before_child_allocation() {
    let bytes = wave();
    for case in 0..4 {
        let capture = source(
            "1.1",
            json!({"sample_select":1}),
            &[("samples/1.wav", &bytes)],
        );
        let mut prepared = if case == 1 {
            let f = reserve_notes(Fixture::from_capture(capture.clone(), &[], &[0]));
            attach_resources(
                f,
                source(
                    "1.1",
                    json!({"sample_select":1}),
                    &[("samples/1.wav", &bytes)],
                ),
            )
        } else {
            resources(capture.clone())
        };
        let bindings = if matches!(case, 0 | 3) {
            resources(capture).bindings
        } else {
            prepared.bindings.clone()
        };
        if case == 2 {
            prepared.f.candidate.sampling =
                serde_json::from_value(json!({"samples":[],"maps":[]})).unwrap();
        }
        let mut bounds = limits();
        if case == 3 {
            bounds.parameters = LegacyModParameterCount::new(0);
        }
        let before = prepared
            .f
            .allocation
            .candidate_snapshot(&prepared.f.authority)
            .unwrap();
        let error = prepare(&mut prepared.f, bindings, bounds).unwrap_err();
        if case == 3 {
            assert!(matches!(error, ProjectModGridError::Limit));
        } else if case == 2 {
            assert!(
                matches!(
                    error,
                    ProjectModGridError::Sampler(SamplerError::LibraryContext)
                ),
                "{error:?}"
            );
        } else {
            assert!(
                matches!(error, ProjectModGridError::Context),
                "case {case}: {error:?}"
            );
        }
        assert_eq!(
            prepared
                .f
                .allocation
                .candidate_snapshot(&prepared.f.authority)
                .unwrap(),
            before
        );
    }
}

#[test]
fn changed_resources_node_binding_report_version_and_budget_poison_completion() {
    let bytes = wave();
    let params = json!({"sample_select":1,"level":0.25});
    for case in 0..5 {
        let capture = source("1.1", params.clone(), &[("samples/1.wav", &bytes)]);
        let mut prepared = resources(capture);
        let trace = install(&mut prepared);
        let mut bounds = budget();
        let trace = if case == 4 {
            let count = emit(prepared, trace).entries().count();
            prepared = resources(source("1.1", params.clone(), &[("samples/1.wav", &bytes)]));
            bounds.entries = ReportEntries::new(count - 1);
            install(&mut prepared)
        } else {
            trace
        };
        match case {
            0 | 1 => {
                let mut raw = serde_json::to_value(&prepared.f.candidate.sampling).unwrap();
                raw[if case == 0 { "maps" } else { "samples" }][0]["name"] =
                    json!("Changed after preparation");
                prepared.f.candidate.sampling = serde_json::from_value(raw).unwrap();
            }
            2 => {
                let SamplerResourceResolution::Retained(empty) = prepared
                    .bindings
                    .resolve(&prepared.f.capture, synth_core::SampleId::new(0))
                    .unwrap()
                else {
                    panic!("empty")
                };
                let mut grid = prepared.f.candidate.mod_grids.pop().unwrap().data().clone();
                let ModGridConfig::Module { definition, .. } = &mut grid.nodes[3].config else {
                    panic!("module")
                };
                let NodeDefinition::Sampler(node) = definition.as_mut() else {
                    panic!("sampler")
                };
                node.map = empty.map();
                prepared
                    .f
                    .candidate
                    .mod_grids
                    .push(ModGridDefinition::try_from(grid).unwrap());
            }
            _ => {}
        }
        let native = prepared.f.native();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = if case == 3 {
            ReportBuilder::new_v4(prepared.f.capture.clone(), &native, &catalogue, bounds).unwrap()
        } else {
            ReportBuilder::new_v5(prepared.f.capture.clone(), &native, &catalogue, bounds).unwrap()
        };
        let library = prepared.library.emit_report(&mut report);
        if case == 1 {
            assert!(library.is_err());
            assert!(report.finish().is_err());
            continue;
        }
        library.unwrap();
        let error = trace.emit_report(&mut report).unwrap_err();
        if case == 4 {
            assert!(matches!(error, ReportError::Budget), "{error:?}");
        }
        assert!(report.finish().is_err());
    }
}

#[test]
fn root_patch_sampler_trace_cannot_bind_a_hosted_grid_definition() {
    use synth_core::ModuleType;
    use synth_v1_import::conversion::parameter_object::ParameterTarget;
    let bytes = wave();
    let initial = source("1.1", json!({"sample_select":1,"level":0.25}), &[]);
    let mut data: Value = serde_json::from_str(initial.primary().text()).unwrap();
    data["root_sampler"] = json!({"type":"sampler","parameters":{"sample_select":1,"level":0.25}});
    let mut prepared = resources(capture_data(data, &[("samples/1.wav", &bytes)]));
    let _grid_trace = install(&mut prepared);
    let catalogue = Catalogue::builtin().unwrap();
    let target = ParameterTarget {
        graph: prepared.f.candidate.mod_grids[0].data().id,
        node: prepared.f.candidate.mod_grids[0].data().nodes[3].id,
    };
    let node = convert_sampler_node(
        prepared.f.capture.clone(),
        JsonPointer::parse("/root_sampler".into()).unwrap(),
        target,
        catalogue
            .module(prepared.f.capture.primary().version(), ModuleType::Sampler)
            .unwrap(),
        prepared.bindings.clone(),
    )
    .unwrap();
    assert_eq!(
        node.definition,
        Some(NodeDefinition::Sampler(
            sampler(&prepared.f).unwrap().clone()
        ))
    );
    let native = prepared.f.native();
    let mut report =
        ReportBuilder::new_v5(prepared.f.capture.clone(), &native, &catalogue, budget()).unwrap();
    prepared.library.emit_report(&mut report).unwrap();
    assert!(node.trace.emit_report(&mut report).is_err());
    assert!(report.finish().is_err());
}

#[test]
fn hosted_grid_trace_cannot_follow_its_sampler_into_a_root_dsp_graph() {
    let bytes = wave();
    let mut prepared = resources(source(
        "1.1",
        json!({"sample_select":1}),
        &[("samples/1.wav", &bytes)],
    ));
    let trace = install(&mut prepared);
    let mut grid = prepared.f.candidate.mod_grids.pop().unwrap().data().clone();
    let root_graph = grid.id;
    grid.id = prepared.f.allocation.allocate().unwrap();
    let moved = grid.nodes.remove(3);
    grid.edges
        .retain(|edge| edge.from.node != moved.id && edge.to.node != moved.id);
    let ModGridConfig::Module { definition, .. } = moved.config else {
        panic!("sampler")
    };
    prepared.f.candidate.master.effects.id = root_graph;
    prepared
        .f
        .candidate
        .master
        .effects
        .nodes
        .push(synth_project_v2::graph::GraphNode {
            id: moved.id,
            description: String::new(),
            definition: *definition,
        });
    prepared.f.candidate.master.effect_order.push(moved.id);
    prepared
        .f
        .candidate
        .mod_grids
        .push(ModGridDefinition::try_from(grid).unwrap());
    prepared.f.candidate.editor.layouts.clear();
    let native = prepared.f.native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v5(prepared.f.capture.clone(), &native, &catalogue, budget()).unwrap();
    prepared.library.emit_report(&mut report).unwrap();
    assert!(trace.emit_report(&mut report).is_err());
    assert!(report.finish().is_err());
}

#[test]
fn an_omitted_sampler_identity_cannot_be_reused_as_a_cheap_grid_node() {
    use synth_core::ModuleType;
    use synth_v1_import::conversion::parameter_object::ParameterTarget;
    for reuse_as_graph in [false, true] {
        let bytes = wave();
        let initial = source("1.1", json!({"sample_select":1}), &[]);
        let mut data: Value = serde_json::from_str(initial.primary().text()).unwrap();
        data["root_sampler"] = json!({"type":"sampler","parameters":{"sample_select":999}});
        let mut prepared = resources(capture_data(data, &[("samples/1.wav", &bytes)]));
        let _grid_trace = install(&mut prepared);
        let catalogue = Catalogue::builtin().unwrap();
        let target = ParameterTarget {
            graph: prepared.f.candidate.master.effects.id,
            node: prepared.f.allocation.allocate().unwrap(),
        };
        let node = convert_sampler_node(
            prepared.f.capture.clone(),
            JsonPointer::parse("/root_sampler".into()).unwrap(),
            target,
            catalogue
                .module(prepared.f.capture.primary().version(), ModuleType::Sampler)
                .unwrap(),
            prepared.bindings.clone(),
        )
        .unwrap();
        assert!(node.definition.is_none());
        let mut grid = prepared.f.candidate.mod_grids.pop().unwrap().data().clone();
        if reuse_as_graph {
            grid.id = serde_json::from_value(serde_json::to_value(target.node).unwrap()).unwrap();
            prepared.f.candidate.editor.layouts.clear();
        } else {
            grid.nodes.push(ModGridNode {
                id: target.node,
                description: String::new(),
                config: ModGridConfig::Macro {
                    name: "Reused".into(),
                    value: synth_project_v2::sampling::UnitValue::try_from(0.5).unwrap(),
                },
            });
        }
        prepared
            .f
            .candidate
            .mod_grids
            .push(ModGridDefinition::try_from(grid).unwrap());
        let native = prepared.f.native();
        let mut report =
            ReportBuilder::new_v5(prepared.f.capture.clone(), &native, &catalogue, budget())
                .unwrap();
        prepared.library.emit_report(&mut report).unwrap();
        assert!(node.trace.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}
fn emit(prepared: Prepared, trace: ProjectModGridsTrace) -> ConversionReport {
    let native = prepared.f.native();
    let encoded = serde_json::to_string(&native).unwrap();
    let decoded = synth_project_v2::document::ProjectDocument::decode_json(
        &encoded,
        &prepared.f.assets,
        synth_project_v2::json::CanonicalJsonLimits {
            bytes: synth_project_v2::json::CanonicalJsonBytes::new(encoded.len()),
            depth: CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    assert_eq!(decoded.data(), native.data());
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_v5(prepared.f.capture.clone(), &native, &catalogue, budget()).unwrap();
    prepared.library.emit_report(&mut report).unwrap();
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    report.verify_candidate(&native).unwrap();
    report
}
fn sampler(f: &Fixture) -> Option<&synth_project_v2::graph::SamplerDefinition> {
    f.candidate
        .mod_grids
        .iter()
        .flat_map(|grid| &grid.data().nodes)
        .find_map(|node| {
            if let ModGridConfig::Module { definition, .. } = &node.config
                && let NodeDefinition::Sampler(value) = definition.as_ref()
            {
                Some(value)
            } else {
                None
            }
        })
}
#[test]
fn numeric_selection_uses_real_source_cast_and_checked_maps_without_hydration_in_both_versions() {
    use synth_core::{
        ModuleParam,
        params::{Param, SamplerParam},
    };
    let bytes = wave();
    for version in ["1.0", "1.1"] {
        for (request, selected, may_refuse) in [
            (json!(0), 0, false),
            (json!(-17.5), 0, false),
            (json!(0.875), 0, false),
            (json!(1.75), 1, false),
            (json!(42), 42, false),
            (json!(16_777_217u64), 16_777_216, false),
            (json!(u64::MAX), u64::MAX, false),
            (json!(1e-50), 0, false),
            (json!(1e100), u64::MAX, true),
            (json!(-1e100), 0, true),
        ] {
            let capture = source(
                version,
                json!({"sample_select":request,"level":0.25}),
                &[
                    ("samples/1.wav", &bytes),
                    ("samples/42.wav", &bytes),
                    ("samples/16777216.wav", &bytes),
                    ("samples/18446744073709551615.wav", &bytes),
                ],
            );
            let body = capture
                .primary()
                .value(&JsonPointer::parse("/song/mod_graphs/0/nodes/10/Module".into()).unwrap())
                .unwrap();
            let (id, selected) = match serde_json::from_str::<ModuleNode>(body) {
                Ok(actual) => {
                    let Param::Sampler(SamplerParam::SampleSelect(id)) =
                        Param::Sampler(SamplerParam::SampleSelect(synth_core::SampleId::new(0)))
                            .with_f32(actual.params["sample_select"])
                    else {
                        panic!("source selection")
                    };
                    assert_eq!(id.as_u64(), selected);
                    (id, selected)
                }
                Err(error) => {
                    assert!(may_refuse && error.to_string().contains("number out of range"));
                    (synth_core::SampleId::new(0), 0)
                }
            };
            let mut prepared = resources(capture);
            let trace = install(&mut prepared);
            let SamplerResourceResolution::Retained(bound) =
                prepared.bindings.resolve(&prepared.f.capture, id).unwrap()
            else {
                panic!("resource")
            };
            let native = sampler(&prepared.f).unwrap();
            assert_eq!(native.map, bound.map());
            assert_eq!(native.level.as_gain().as_f32(), 0.25);
            assert_eq!(prepared.f.candidate.mod_grids[0].data().edges.len(), 2);
            let report = emit(prepared, trace);
            assert!(
                report
                    .entries()
                    .any(|row| matches!(row.action(), ReportAction::SamplerResource { .. }))
            );
            let text = report.export_json();
            assert!(text.contains("v1_mod_grid_sampler_resource_v1"));
            assert!(text.contains("\"hydration_request\":null"));
            assert_eq!(report.entries().any(|row|matches!(row.action(),ReportAction::Unqualified {capability,..} if capability.as_str()=="v1_mod_grid_sampler_selection_without_hydration")),selected!=0);
        }
    }
}

#[test]
fn source_metadata_is_preserved_without_inventing_a_grid_hydration_observation() {
    let bytes = wave();
    let metadata=br#"{"samples":[{"id":1,"name":"Known","sample_rate":48000,"channels":1,"frame_count":4,"root_note":48,"crop":{"start":1,"end":3}}]}"#;
    let mut prepared = resources(source(
        "1.1",
        json!({"sample_select":1}),
        &[("samples/1.wav", &bytes), ("metadata.json", metadata)],
    ));
    let trace = install(&mut prepared);
    let map = prepared
        .f
        .candidate
        .sampling
        .maps()
        .iter()
        .find(|map| map.id() == sampler(&prepared.f).unwrap().map)
        .unwrap();
    assert_eq!(map.zones()[0].settings().region().start().as_u64(), 0);
    assert_eq!(map.zones()[0].settings().region().end().as_u64(), 4);
    assert_eq!(
        prepared.f.candidate.sampling.samples()[0]
            .defaults()
            .crop()
            .unwrap()
            .start()
            .as_u64(),
        1
    );
    let report = emit(prepared, trace);
    let row = report
        .entries()
        .find(|row| matches!(row.action(), ReportAction::SamplerResource { .. }))
        .unwrap();
    let row = serde_json::to_value(row).unwrap();
    assert_eq!(
        row["action"]["policy"],
        json!("v1_mod_grid_sampler_resource_v1")
    );
    assert_eq!(row["action"]["route"], json!("numeric"));
    assert_eq!(row["action"]["hydration_request"], json!(null));
    assert_eq!(row["action"]["v1_hydration_root"], json!(null));
    assert_eq!(row["action"]["v1_selected_root"], json!(48));
    assert_eq!(row["action"]["native_root"], json!(48));
}
#[test]
fn absent_or_invalid_numeric_requests_use_empty_map_but_missing_positive_assets_omit_the_node() {
    let bytes = wave();
    for (params, retained) in [
        (json!({}), true),
        (json!({"Sample_Select":1}), true),
        (json!({"sample_select":false}), true),
        (json!({"sample_select":{"sample_id":1}}), true),
        (json!({"sample_select":"1"}), true),
        (json!({"sample_select":999}), false),
        (json!({"sample_select":2}), false),
    ] {
        let mut prepared = resources(source(
            "1.1",
            params,
            &[("samples/1.wav", &bytes), ("samples/2.wav", b"corrupt")],
        ));
        let trace = install(&mut prepared);
        assert_eq!(sampler(&prepared.f).is_some(), retained);
        if retained {
            let SamplerResourceResolution::Retained(empty) = prepared
                .bindings
                .resolve(&prepared.f.capture, synth_core::SampleId::new(0))
                .unwrap()
            else {
                panic!("empty map")
            };
            assert_eq!(sampler(&prepared.f).unwrap().map, empty.map());
        } else {
            assert!(prepared.f.candidate.mod_grids[0].data().edges.is_empty());
        }
        let report = emit(prepared, trace);
        assert!(
            report
                .entries()
                .any(|row| matches!(row.action(), ReportAction::SamplerResource { .. }))
        );
        assert!(report.entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/connections/2"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            )));
    }
    for body in [json!({"module_type":"sampler"}), json!(["sampler"])] {
        assert!(serde_json::from_str::<ModuleNode>(&body.to_string()).is_ok());
        let base = source("1.1", json!({}), &[]);
        let mut data: Value = serde_json::from_str(base.primary().text()).unwrap();
        data["song"]["mod_graphs"][0]["nodes"]["10"]["Module"] = body;
        let mut prepared = resources(capture_data(data, &[]));
        let trace = install(&mut prepared);
        let report = emit(prepared, trace);
        let row = report
            .entries()
            .find(|row| matches!(row.action(), ReportAction::SamplerResource { .. }))
            .unwrap();
        let row = serde_json::to_value(row).unwrap();
        assert_eq!(row["action"]["route"], json!("source_default"));
    }
}

#[test]
fn omitted_sampler_keeps_matrix_factory_instance_addresses_and_mandatory_resource_evidence() {
    use synth_core::{ModDestination, ModSource};
    use synth_project_v2::mod_matrix::ModulationSource;
    for version in ["1.0", "1.1"] {
        let capture = source(version, json!({"sample_select":999}), &[]);
        let mut data: Value = serde_json::from_str(capture.primary().text()).unwrap();
        let nodes = &mut data["song"]["mod_graphs"][0]["nodes"];
        nodes["3"] = json!({"Module":{"module_type":"lfo","params":{"depth":0.25}}});
        nodes["11"] = json!({"Module":{"module_type":"lfo","params":{"depth":0.75}}});
        nodes["12"] = json!({"Module":{"module_type":"mod_matrix","params":{
            "slot_1_source":ModSource::Lfo(1).index(),
            "slot_1_dest":ModDestination::FilterCutoff(0).index(),"slot_1_enabled":1
        }}});
        nodes["21"] = json!({"Module":{"module_type":"filter","params":{}}});
        let mut prepared = resources(capture_data(data, &[]));
        let trace = install(&mut prepared);
        assert!(sampler(&prepared.f).is_none());
        let grid = prepared.f.candidate.mod_grids[0].data();
        let lfos: Vec<_> = grid.nodes.iter().filter(|node| matches!(&node.config,
            ModGridConfig::Module { definition,.. } if matches!(definition.as_ref(), NodeDefinition::Lfo(_))))
            .map(|node| node.id).collect();
        assert_eq!(lfos.len(), 2);
        let matrix = grid
            .nodes
            .iter()
            .find_map(|node| {
                if let ModGridConfig::Module { definition, .. } = &node.config
                    && let NodeDefinition::ModMatrix(matrix) = definition.as_ref()
                {
                    Some(matrix.as_ref())
                } else {
                    None
                }
            })
            .unwrap();
        assert!(matches!(&matrix.slots()[0].source,
            Some(ModulationSource::Signal {node,..}) if *node==lfos[1]));
        assert!(matrix.slots()[0].destination.is_some());
        let report = emit(prepared, trace);
        assert!(
            report
                .entries()
                .any(|row| matches!(row.action(), ReportAction::SamplerResource { .. }))
        );
        assert!(
            report
                .export_json()
                .contains("v1_mod_grid_matrix_numeric_role_projection_v1")
        );
    }
}
