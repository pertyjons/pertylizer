//! Actual standalone parameter replay against a separately declared V1 export.
use std::{io::Cursor, sync::Arc};
use synth_core::{ModuleType, SampleId as SourceId};
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    graph::NodeDefinition,
    identity::{AllocationState, ProjectNamespace},
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::legacy_sample_assets::*,
    conversion::{
        catalogue::Catalogue, parameter_object::ParameterTarget, sample_library::*, sampler::*,
        source::*,
    },
};
#[path = "support/captured_standalone_report_controls.rs"]
mod captured_report_controls;
#[path = "support/standalone_sampler_graph_controls.rs"]
mod graph_controls;
fn name(value: &str) -> SourceMemberName {
    SourceMemberName::parse(value.into()).unwrap()
}
fn limits() -> CaptureLimits {
    CaptureLimits {
        members: SourceMemberCount::new(100),
        names: SourceNameBytes::new(10000),
        payload: SourcePayloadBytes::new(1_000_000),
        values: JsonValueCount::new(10000),
        pointers: JsonPointerBytes::new(1_000_000),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    }
}
fn wave() -> Vec<u8> {
    wave_samples(&[0.25_f32, -0.5])
}
fn wave_samples(samples: &[f32]) -> Vec<u8> {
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
    for sample in samples {
        writer.write_sample(*sample).unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

fn replay_module(
    scope: &StandaloneSamplerGraph,
    index: usize,
    library: &mut SamplerLibrary,
    authority: &AllocationAuthority,
) -> StandaloneSamplerNodeConversion {
    let catalogue = Catalogue::builtin().unwrap();
    scope
        .convert_node(
            JsonPointer::parse(format!("/modules/{index}")).unwrap(),
            catalogue
                .module(
                    synth_project_v2::format::LegacyProjectVersion::V1_1,
                    ModuleType::Sampler,
                )
                .unwrap(),
            &mut library.allocation,
            authority,
        )
        .unwrap()
}

#[test]
fn final_node_projection_admits_an_exact_native_package_and_retains_history() {
    use synth_project_v2::{
        document::PatchDefinition,
        graph::{GraphDefinition, GraphEndpoint, GraphNode},
        standalone::{PackageResources, PackageValidationError, PresetCandidate, PresetContent},
        values::PortKey,
    };
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let unused_wave = wave_samples(&[0.75, 0.5]);
        let (capture, mut library, authority) = fixture_modules(
            kind,
            &[
                serde_json::json!({"sample_select":{"sample_id":7},"velocity_sensitivity":{"sample_id":8}}),
                serde_json::json!({"sample_select":{"sample_id":7}}),
                serde_json::json!({}),
                serde_json::json!({"sample_select":{"sample_id":333}}),
            ],
            &[("samples/9.wav", &unused_wave)],
        );
        let scope = StandaloneSamplerGraph::prepare(
            Arc::clone(&capture),
            Arc::clone(&library.bindings),
            &mut library.allocation,
            &authority,
        )
        .unwrap();
        let nodes: Vec<_> = (0..4)
            .map(|index| replay_module(&scope, index, &mut library, &authority))
            .collect();
        assert!(nodes[3].definition.is_none());
        let before = library.allocation.candidate_snapshot(&authority).unwrap();
        let sampling_before = library.sampling.clone();
        let source_before = capture.source().primary().text().to_owned();
        let projection = scope
            .project_resources(&library, &nodes, &authority)
            .unwrap();
        assert_eq!(
            library.allocation.candidate_snapshot(&authority).unwrap(),
            before
        );
        assert_eq!(library.sampling, sampling_before);
        assert_eq!(capture.source().primary().text(), source_before);
        assert_eq!(nodes[0].trace.reference_events().len(), 2);
        assert_eq!(
            nodes[0].trace.reference_events()[0].input().source(),
            SourceId::new(7)
        );
        assert_eq!(
            nodes[0].trace.reference_events()[1].input().source(),
            SourceId::new(8)
        );
        assert_eq!(projection.sampling().maps().len(), 3);
        assert_eq!(projection.sampling().samples().len(), 2);
        let maps: Vec<_> = projection
            .sampling()
            .maps()
            .iter()
            .map(|map| map.id())
            .collect();
        for id in [0, 7, 8] {
            assert!(maps.contains(&mapped(&library, &capture, SourceId::new(id)).map()));
        }
        for id in [9, 16777216, u64::MAX] {
            assert!(!maps.contains(&mapped(&library, &capture, SourceId::new(id)).map()));
        }
        let samples = projection.sampling().samples();
        assert_ne!(samples[0].id(), samples[1].id());
        assert_eq!(samples[0].pcm(), samples[1].pcm());
        assert_eq!(projection.assets().iter().count(), 2);
        assert_eq!(library.assets.iter().count(), 4);
        let patch = PatchDefinition {
            id: library.allocation.allocate().unwrap(),
            metadata: serde_json::from_str(r#"{"name":"Projected fixture","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]}"#).unwrap(),
            graph: GraphDefinition {
                id: scope.graph(),
                nodes: nodes.iter().filter_map(|node| node.definition.as_ref().map(|definition| GraphNode {
                    id: node.trace.target().node, description: String::new(), definition: definition.clone(),
                })).collect(),
                edges: vec![],
                output: Some(GraphEndpoint { node: nodes[0].trace.target().node,
                    port: PortKey::try_from("out".to_owned()).unwrap() }),
            },
            output_trim: serde_json::from_str("1.0").unwrap(),
        };
        let candidate = PresetCandidate {
            resources: PackageResources {
                allocation: library.allocation.candidate_snapshot(&authority).unwrap(),
                sampling: projection.sampling().clone(),
                tunings: vec![],
            },
            source_context: None,
            content: PresetContent::Patch(Box::new(patch)),
            layouts: vec![],
        };
        let admitted = candidate
            .clone()
            .validate(projection.assets().clone())
            .unwrap();
        let mut bloated = candidate;
        bloated.resources.sampling = library.sampling.clone();
        assert!(matches!(
            bloated.validate(library.assets.clone()),
            Err(PackageValidationError::UnexpectedResource(_))
        ));
        drop(projection);
        drop(nodes);
        drop(library);
        drop(scope);
        drop(capture);
        for sample in admitted.body().resources.sampling.samples() {
            let pcm = admitted
                .assets()
                .get(
                    sample.pcm(),
                    synth_project_v2::assets::AssetEncoding::PcmF32LeV1,
                )
                .unwrap();
            assert_eq!(pcm.pcm_shape().unwrap().frames().as_u64(), 2);
            assert!(!pcm.bytes().is_empty());
        }
    }
}

#[test]
fn overwritten_only_empty_and_unavailable_resources_do_not_leak_into_projection() {
    for parameters in [
        serde_json::json!({"sample_select":{"sample_id":7},"velocity_sensitivity":{"sample_id":8}}),
        serde_json::json!({}),
        serde_json::json!({"sample_select":{"sample_id":333}}),
    ] {
        let (capture, mut library, authority) =
            fixture(StandaloneSourceKind::Patch, parameters, &[]);
        let scope = StandaloneSamplerGraph::prepare(
            Arc::clone(&capture),
            Arc::clone(&library.bindings),
            &mut library.allocation,
            &authority,
        )
        .unwrap();
        let nodes = [replay_module(&scope, 0, &mut library, &authority)];
        let projection = scope
            .project_resources(&library, &nodes, &authority)
            .unwrap();
        let selected = nodes[0].trace.selected();
        let expected = usize::from(nodes[0].definition.is_some());
        assert_eq!(projection.sampling().maps().len(), expected);
        if expected > 0 {
            assert_eq!(
                projection.sampling().maps()[0].id(),
                mapped(&library, &capture, selected).map()
            );
        }
        let sample_count = usize::from(selected == SourceId::new(8));
        assert_eq!(projection.sampling().samples().len(), sample_count);
        assert_eq!(projection.assets().iter().count(), sample_count * 2);
        if selected == SourceId::new(8) {
            assert_eq!(nodes[0].trace.reference_events().len(), 2);
            assert_ne!(
                projection.sampling().maps()[0].id(),
                mapped(&library, &capture, SourceId::new(7)).map()
            );
        }
        let empty = scope.project_resources(&library, &[], &authority).unwrap();
        assert!(empty.sampling().maps().is_empty());
        assert!(empty.sampling().samples().is_empty());
        assert_eq!(empty.assets().iter().count(), 0);
    }
}

#[test]
fn projection_refuses_edited_foreign_and_repeated_source_nodes() {
    let (capture, mut library, authority) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7}}),
        &[],
    );
    let scope = StandaloneSamplerGraph::prepare(
        Arc::clone(&capture),
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    let mut nodes = [replay_module(&scope, 0, &mut library, &authority)];
    let original = nodes[0].definition.clone();
    let Some(NodeDefinition::Sampler(sampler)) = &mut nodes[0].definition else {
        panic!("Sampler")
    };
    sampler.map = mapped(&library, &capture, SourceId::new(8)).map();
    assert!(matches!(
        scope.project_resources(&library, &nodes, &authority),
        Err(SamplerError::LibraryContext)
    ));
    nodes[0].definition = None;
    assert!(matches!(
        scope.project_resources(&library, &nodes, &authority),
        Err(SamplerError::LibraryContext)
    ));
    nodes[0].definition = original;
    let other_scope = StandaloneSamplerGraph::prepare(
        Arc::clone(&capture),
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    assert!(matches!(
        other_scope.project_resources(&library, &nodes, &authority),
        Err(SamplerError::LibraryContext)
    ));
    let (other_capture, mut other_library, other_authority) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7}}),
        &[],
    );
    assert!(matches!(
        scope.project_resources(&other_library, &nodes, &other_authority),
        Err(SamplerError::LibraryContext)
    ));
    let foreign_scope = StandaloneSamplerGraph::prepare(
        other_capture,
        Arc::clone(&other_library.bindings),
        &mut other_library.allocation,
        &other_authority,
    )
    .unwrap();
    let foreign_nodes = [replay_module(
        &foreign_scope,
        0,
        &mut other_library,
        &other_authority,
    )];
    assert!(matches!(
        scope.project_resources(&library, &foreign_nodes, &authority),
        Err(SamplerError::LibraryContext)
    ));
    let repeated = [
        nodes.into_iter().next().unwrap(),
        replay_module(&scope, 0, &mut library, &authority),
    ];
    assert_ne!(
        repeated[0].trace.target().node,
        repeated[1].trace.target().node
    );
    assert!(matches!(
        scope.project_resources(&library, &repeated, &authority),
        Err(SamplerError::LibraryContext)
    ));
}

#[test]
fn projection_refuses_missing_assets_modified_library_and_stale_authority() {
    let (capture, mut library, mut authority) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7}}),
        &[],
    );
    let scope = StandaloneSamplerGraph::prepare(
        capture,
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    let nodes = [replay_module(&scope, 0, &mut library, &authority)];
    let assets = std::mem::take(&mut library.assets);
    assert!(
        scope
            .project_resources(&library, &nodes, &authority)
            .is_err()
    );
    library.assets = assets;
    let sampling = std::mem::replace(
        &mut library.sampling,
        synth_project_v2::sampling::SamplingData::new(vec![], vec![]).unwrap(),
    );
    assert!(matches!(
        scope.project_resources(&library, &nodes, &authority),
        Err(SamplerError::LibraryContext)
    ));
    library.sampling = sampling;
    assert!(
        scope
            .project_resources(&library, &nodes, &authority)
            .is_ok()
    );
    let snapshot = authority.snapshot().clone();
    authority.restore(&snapshot).unwrap();
    assert!(matches!(
        scope.project_resources(&library, &nodes, &authority),
        Err(SamplerError::Allocation(
            synth_project_v2::identity::AllocationError::StaleBatch
        ))
    ));
}
fn fixture(
    kind: StandaloneSourceKind,
    params: serde_json::Value,
    extra: &[(&str, &[u8])],
) -> (
    Arc<StandaloneSamplerCapture>,
    SamplerLibrary,
    AllocationAuthority,
) {
    fixture_modules(kind, &[params], extra)
}
fn fixture_modules(
    kind: StandaloneSourceKind,
    params: &[serde_json::Value],
    extra: &[(&str, &[u8])],
) -> (
    Arc<StandaloneSamplerCapture>,
    SamplerLibrary,
    AllocationAuthority,
) {
    let modules: Vec<_> = params
        .iter()
        .enumerate()
        .map(|(index, params)| {
            serde_json::json!({"id":format!("smp-{}",index+1),"type":ModuleType::Sampler,
            "position":{"x":0.0,"y":0.0},"parameters":params})
        })
        .collect();
    fixture_source(
        kind,
        &serde_json::json!({"name":"Actual standalone Sampler input",
        "modules":modules,"connections":[]}),
        extra,
    )
}
fn fixture_source(
    kind: StandaloneSourceKind,
    source: &serde_json::Value,
    extra: &[(&str, &[u8])],
) -> (
    Arc<StandaloneSamplerCapture>,
    SamplerLibrary,
    AllocationAuthority,
) {
    let wav = wave();
    let mut export =
        SourceCaptureBuilder::bundle(SourceMemberCount::new(5 + extra.len()), limits()).unwrap();
    export
        .admit_member(
            &name("project.json"),
            br#"{"file_type":"project","version":"1.0"}"#,
        )
        .unwrap();
    for key in [
        "samples/7.wav",
        "samples/8.wav",
        "samples/16777216.wav",
        "samples/18446744073709551615.wav",
    ] {
        export.admit_member(&name(key), &wav).unwrap();
    }
    for (key, bytes) in extra {
        export.admit_member(&name(key), bytes).unwrap();
    }
    let export = Arc::new(export.finish().unwrap());
    let text = serde_json::to_vec(source).unwrap();
    let capture = Arc::new(
        StandaloneSamplerCapture::from_library_export(kind, &text, export, limits()).unwrap(),
    );
    let authority = AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes(
        [181; 16],
    )));
    let library = convert_sample_library(
        Arc::clone(capture.library_export()),
        authority.begin(),
        authority.snapshot().namespace(),
        &Catalogue::builtin().unwrap(),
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
    let library = prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
    )
    .unwrap();
    (capture, library, authority)
}
fn convert(
    capture: Arc<StandaloneSamplerCapture>,
    library: &mut SamplerLibrary,
    authority: &AllocationAuthority,
) -> StandaloneSamplerNodeConversion {
    let catalogue = Catalogue::builtin().unwrap();
    let scope = StandaloneSamplerGraph::prepare(
        capture,
        Arc::clone(&library.bindings),
        &mut library.allocation,
        authority,
    )
    .unwrap();
    let converted = scope
        .convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            catalogue
                .module(
                    synth_project_v2::format::LegacyProjectVersion::V1_1,
                    ModuleType::Sampler,
                )
                .unwrap(),
            &mut library.allocation,
            authority,
        )
        .unwrap();
    assert_eq!(scope.graph(), converted.trace.target().graph);
    assert!(library.allocation.candidate_snapshot(authority).is_ok());
    converted
}
fn mapped(
    library: &SamplerLibrary,
    capture: &StandaloneSamplerCapture,
    id: SourceId,
) -> SamplerResource {
    let SamplerResourceResolution::Retained(resource) = library
        .bindings
        .resolve(capture.library_export(), id)
        .unwrap()
    else {
        panic!("retained staged map")
    };
    resource
}

#[test]
fn both_source_kinds_keep_native_scalars_and_separate_reference_coordinates() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let (capture, mut library, authority) = fixture(
            kind,
            serde_json::json!({"sample_select":{"sample_id":7},
            "level":0.25,"pitch_tracking":false,"velocity_sensitivity":0.5,"fine_tune":12.0,"start_offset":0.2,
            "unknown_parameter":{"sample_id":8}}),
            &[("metadata.json", br#"{"samples":[{"id":7,"name":"Declared export sample","sample_rate":48000,"channels":1,"frame_count":2,"root_note":48,"crop":null,"loop_region":null}]}"#)],
        );
        let before = capture.source().primary().text().to_owned();
        let converted = convert(Arc::clone(&capture), &mut library, &authority);
        let Some(NodeDefinition::Sampler(node)) = &converted.definition else {
            panic!("native Sampler")
        };
        assert_eq!(node.map, mapped(&library, &capture, SourceId::new(7)).map());
        let resource = mapped(&library, &capture, SourceId::new(7));
        assert_eq!(resource.v1_root().unwrap().as_u8(), 48);
        assert_eq!(resource.native_root(), resource.v1_root());
        assert!(!resource.metadata_repaired());
        assert_eq!(node.level.as_gain().as_f32(), 0.25);
        assert!(!node.pitch_tracking);
        assert_eq!(node.velocity_sensitivity.as_normalized().as_f32(), 0.5);
        assert_eq!(node.fine_tune.as_cents().as_f32(), 12.0);
        assert_eq!(node.start_offset.as_normalized().as_f32(), 0.2);
        assert_eq!(converted.trace.expected(), converted.definition.as_ref());
        assert_eq!(converted.trace.selected(), SourceId::new(7));
        assert!(!converted.trace.parameter_repaired());
        assert!(Arc::ptr_eq(converted.trace.capture(), &capture));
        assert!(Arc::ptr_eq(
            converted.trace.bindings().capture(),
            capture.library_export()
        ));
        assert_eq!(converted.trace.reference_events().len(), 1);
        let event = &converted.trace.reference_events()[0];
        assert!(event.coordinate().belongs_to(capture.source()));
        assert!(!event.coordinate().belongs_to(capture.library_export()));
        assert_eq!(event.coordinate().member().as_str(), "source");
        assert_eq!(
            event.coordinate().pointer().as_str(),
            "/modules/0/parameters/sample_select"
        );
        assert_eq!(capture.source().primary().text(), before);
    }
}

#[test]
fn object_alias_replay_retains_overwritten_resources_without_claiming_package_closure() {
    let (capture, mut library, authority) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7},"velocity_sensitivity":{"sample_id":8,"extra":"retained source"}}),
        &[],
    );
    let converted = convert(Arc::clone(&capture), &mut library, &authority);
    let events = converted.trace.reference_events();
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].input().source(), SourceId::new(7));
    assert_eq!(events[1].input().source(), SourceId::new(8));
    assert_eq!(
        events[0].before(),
        Some(mapped(&library, &capture, SourceId::new(0)).map())
    );
    assert_eq!(
        events[1].before(),
        Some(mapped(&library, &capture, SourceId::new(7)).map())
    );
    assert_eq!(events[1].additive_fields().len(), 1);
    let Some(NodeDefinition::Sampler(node)) = converted.definition else {
        panic!("final native node")
    };
    assert_eq!(node.map, mapped(&library, &capture, SourceId::new(8)).map());
    assert_ne!(node.map, mapped(&library, &capture, SourceId::new(7)).map());
    assert_eq!(node.velocity_sensitivity.as_normalized().as_f32(), 1.0);
}

#[test]
fn source_numeric_and_exact_object_ids_keep_distinct_meanings() {
    for (input, expected) in [
        (serde_json::json!(16777217_u64), SourceId::new(16777216)),
        (
            serde_json::json!({"sample_id":18446744073709551615_u64}),
            SourceId::new(u64::MAX),
        ),
        (serde_json::json!(-1.0), SourceId::new(0)),
        (serde_json::json!(false), SourceId::new(0)),
        (serde_json::json!("unknown source choice"), SourceId::new(0)),
    ] {
        let (capture, mut library, authority) = fixture(
            StandaloneSourceKind::Patch,
            serde_json::json!({"sample_select":input}),
            &[],
        );
        let converted = convert(Arc::clone(&capture), &mut library, &authority);
        assert_eq!(converted.trace.selected(), expected);
        let Some(NodeDefinition::Sampler(node)) = converted.definition else {
            panic!("retained selection")
        };
        assert_eq!(node.map, mapped(&library, &capture, expected).map());
    }
}

#[test]
fn absent_and_invalid_selection_use_the_declared_constructor_map() {
    for params in [
        serde_json::json!({}),
        serde_json::json!({"sample_select":null}),
        serde_json::json!({"sample_select":{"sample_id":-1}}),
    ] {
        let (capture, mut library, authority) =
            fixture(StandaloneSourceKind::GroupTemplate, params.clone(), &[]);
        let converted = convert(Arc::clone(&capture), &mut library, &authority);
        assert_eq!(converted.trace.selected(), SourceId::new(0));
        let Some(NodeDefinition::Sampler(node)) = converted.definition else {
            panic!("unassigned native Sampler")
        };
        assert_eq!(node.map, mapped(&library, &capture, SourceId::new(0)).map());
        assert_eq!(
            converted.trace.parameter_repaired(),
            params.get("sample_select").is_some()
        );
    }
}

#[test]
fn unavailable_final_selection_is_omitted_instead_of_becoming_an_empty_success() {
    let wav = wave();
    for extra in [
        vec![],
        vec![("samples/9.wav", b"not a WAV".as_slice())],
        vec![
            ("samples/9.wav", wav.as_slice()),
            ("samples/+9.wav", wav.as_slice()),
        ],
    ] {
        let (capture, mut library, authority) = fixture(
            StandaloneSourceKind::Patch,
            serde_json::json!({"sample_select":{"sample_id":9}}),
            &extra,
        );
        let converted = convert(Arc::clone(&capture), &mut library, &authority);
        assert!(converted.definition.is_none());
        assert!(converted.trace.expected().is_none());
        assert!(converted.trace.scalar_trace().is_none());
        assert_eq!(converted.trace.selected(), SourceId::new(9));
        assert_eq!(converted.trace.reference_events().len(), 1);
        assert!(!matches!(
            converted.trace.reference_events()[0].outcome(),
            SamplerReferenceOutcome::Mapped(_)
        ));
    }
}

#[test]
fn equal_byte_foreign_pairs_and_old_project_entry_cannot_cross_the_binding_scope() {
    let (capture, mut library, authority) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7}}),
        &[],
    );
    let (other, _, _) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7}}),
        &[],
    );
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(
            synth_project_v2::format::LegacyProjectVersion::V1_1,
            ModuleType::Sampler,
        )
        .unwrap();
    let target = ParameterTarget {
        graph: library.allocation.allocate().unwrap(),
        node: library.allocation.allocate().unwrap(),
    };
    assert!(library.allocation.candidate_snapshot(&authority).is_ok());
    assert!(matches!(
        StandaloneSamplerGraph::prepare(
            other,
            Arc::clone(&library.bindings),
            &mut library.allocation,
            &authority
        ),
        Err(SamplerError::LibraryContext)
    ));
    assert!(matches!(
        convert_sampler_node(
            Arc::clone(capture.source()),
            JsonPointer::parse("/modules/0".into()).unwrap(),
            target,
            module,
            Arc::clone(&library.bindings)
        ),
        Err(SamplerError::LibraryContext)
    ));
    let wrong_version = catalogue
        .module(
            synth_project_v2::format::LegacyProjectVersion::V1_0,
            ModuleType::Sampler,
        )
        .unwrap();
    let scope = StandaloneSamplerGraph::prepare(
        capture,
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    assert!(matches!(
        scope.convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            wrong_version,
            &mut library.allocation,
            &authority
        ),
        Err(SamplerError::LibraryContext)
    ));
}

#[test]
fn sibling_foreign_and_stale_batches_refuse_before_target_allocation() {
    let (capture, mut library, mut authority) = fixture(
        StandaloneSourceKind::Patch,
        serde_json::json!({"sample_select":{"sample_id":7}}),
        &[],
    );
    let mut sibling = authority.begin();
    let before = sibling.candidate_snapshot(&authority).unwrap();
    assert!(matches!(
        StandaloneSamplerGraph::prepare(
            Arc::clone(&capture),
            Arc::clone(&library.bindings),
            &mut sibling,
            &authority
        ),
        Err(SamplerError::LibraryContext)
    ));
    assert_eq!(sibling.candidate_snapshot(&authority).unwrap(), before);
    let foreign = AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes(
        [182; 16],
    )));
    let mut foreign_batch = foreign.begin();
    let before = foreign_batch.candidate_snapshot(&foreign).unwrap();
    assert!(matches!(
        StandaloneSamplerGraph::prepare(
            Arc::clone(&capture),
            Arc::clone(&library.bindings),
            &mut foreign_batch,
            &foreign
        ),
        Err(SamplerError::LibraryContext)
    ));
    assert_eq!(foreign_batch.candidate_snapshot(&foreign).unwrap(), before);
    let scope = StandaloneSamplerGraph::prepare(
        Arc::clone(&capture),
        Arc::clone(&library.bindings),
        &mut library.allocation,
        &authority,
    )
    .unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(
            synth_project_v2::format::LegacyProjectVersion::V1_1,
            ModuleType::Sampler,
        )
        .unwrap();
    assert!(matches!(
        scope.convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            module,
            &mut sibling,
            &authority
        ),
        Err(SamplerError::LibraryContext)
    ));
    let other_lifetime = AllocationAuthority::open(authority.snapshot().clone());
    assert!(matches!(
        scope.convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            module,
            &mut library.allocation,
            &other_lifetime
        ),
        Err(SamplerError::Allocation(
            synth_project_v2::identity::AllocationError::StaleBatch
        ))
    ));
    let snapshot = authority.snapshot().clone();
    authority.restore(&snapshot).unwrap();
    assert!(matches!(
        scope.convert_node(
            JsonPointer::parse("/modules/0".into()).unwrap(),
            module,
            &mut library.allocation,
            &authority
        ),
        Err(SamplerError::Allocation(
            synth_project_v2::identity::AllocationError::StaleBatch
        ))
    ));
}
