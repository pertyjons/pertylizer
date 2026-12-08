//! Checked resource identity, source metadata observations and inactive regions.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use std::{io::Cursor, sync::Arc};
use synth_core::SampleId as SourceId;
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    json::CanonicalJsonDepth,
    sampling::{SampleAsset, SamplingData},
};
use synth_v1_import::{
    authoring::legacy_sample_assets::*,
    conversion::{catalogue::Catalogue, sample_library::*, sampler::*, source::*},
};
fn name(key: &str) -> SourceMemberName {
    SourceMemberName::parse(key.into()).unwrap()
}
fn wave() -> Vec<u8> {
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
    cursor.into_inner()
}
fn capture(entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut capture = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(entries.len() + 1),
        CaptureLimits {
            members: SourceMemberCount::new(100),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(100_000),
            values: JsonValueCount::new(1000),
            pointers: JsonPointerBytes::new(100_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    capture
        .admit_member(
            &name("project.json"),
            br#"{"file_type":"project","version":"1.1"}"#,
        )
        .unwrap();
    for (key, bytes) in entries {
        capture.admit_member(&name(key), bytes).unwrap();
    }
    Arc::new(capture.finish().unwrap())
}
fn convert_library(capture: Arc<SourceCapture>) -> (LibraryConversion, AllocationAuthority) {
    let (root, _) = fixture::fixture();
    let authority = AllocationAuthority::open(root.allocation);
    let library = convert_sample_library(
        capture,
        authority.begin(),
        authority.snapshot().namespace(),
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
    (library, authority)
}
fn limits() -> SamplerResourceLimits {
    SamplerResourceLimits {
        maps: SamplerMapCount::new(100),
        zones: SamplerZoneCount::new(100),
    }
}
fn bound(resources: &SamplerLibrary, source: u64) -> SamplerResource {
    let SamplerResourceResolution::Retained(bound) = resources
        .bindings
        .resolve(resources.bindings.capture(), SourceId::new(source))
        .unwrap()
    else {
        panic!("retained resource expected")
    };
    bound
}
#[test]
fn complete_derived_maps_preserve_entities_and_keep_sample_regions_inactive() {
    let wave = wave();
    let metadata=br#"{"samples":[{"id":4294967297,"name":"high","sample_rate":48000,"channels":1,"frame_count":4,"root_note":48,"crop":{"start":1,"end":3},"loop_region":{"start":1,"end":3,"crossfade":77}}]}"#;
    let capture = capture(&[
        ("samples/4294967297.wav", &wave),
        ("samples/2.wav", &wave),
        ("metadata.json", metadata),
    ]);
    let (library, authority) = convert_library(capture.clone());
    let (mut root, mut assets) = fixture::fixture();
    for asset in library.assets.iter() {
        let _id = assets
            .insert_lease(library.assets.lease(asset.id(), asset.encoding()).unwrap())
            .unwrap();
    }
    let resources = prepare_sampler_resources(library, limits()).unwrap();
    let zero = bound(&resources, 0);
    assert!(zero.sample().is_none());
    assert!(zero.native_root().is_none());
    let low = bound(&resources, 2);
    let high = bound(&resources, 4294967297);
    assert_ne!(low.sample(), high.sample());
    assert_ne!(low.map(), high.map());
    assert!(zero.map() < low.map() && low.map() < high.map());
    assert_eq!(high.native_root().unwrap().as_u8(), 48);
    assert_eq!(high.v1_root(), high.native_root());
    assert!(!high.root_changed());
    let map = resources
        .sampling
        .maps()
        .iter()
        .find(|map| map.id() == high.map())
        .unwrap();
    let zone = map.zones()[0];
    assert_eq!(zone.sample(), high.sample().unwrap());
    assert_eq!(zone.settings().region().start().as_u64(), 0);
    assert_eq!(zone.settings().region().end().as_u64(), 4);
    assert!(zone.settings().loop_region().is_none());
    let sample = resources
        .sampling
        .samples()
        .iter()
        .find(|sample| Some(sample.id()) == high.sample())
        .unwrap();
    assert_eq!(sample.defaults().crop().unwrap().start().as_u64(), 1);
    assert_eq!(
        sample
            .defaults()
            .loop_region()
            .unwrap()
            .crossfade()
            .as_u64(),
        77
    );
    assert_eq!(resources.assets.iter().count(), 2);
    root.sampling = resources.sampling;
    root.allocation = resources.allocation.candidate_snapshot(&authority).unwrap();
    let native = root.validate(&assets).unwrap();
    resources
        .bindings
        .verify_sampling(&native.data().sampling)
        .unwrap();
    assert!(
        resources
            .bindings
            .resolve(
                &Arc::new(
                    SourceCapture::plain(
                        br#"{"file_type":"project","version":"1.1"}"#,
                        CaptureLimits {
                            members: SourceMemberCount::new(1),
                            names: SourceNameBytes::new(100),
                            payload: SourcePayloadBytes::new(1000),
                            values: JsonValueCount::new(100),
                            pointers: JsonPointerBytes::new(1000),
                            depth: CanonicalJsonDepth::MAX,
                            primary: FormatReadLimits::DEFAULT,
                        }
                    )
                    .unwrap()
                ),
                SourceId::new(2)
            )
            .is_err()
    );
}
#[test]
fn source_metadata_observations_distinguish_salvage_from_v1_whole_table_defaults() {
    let wave = wave();
    for (metadata,status,source_root,native_root) in [
        (None,SourceMetadataStatus::Absent,60,60),
        (Some(br#"{"samples":[{"id":1,"name":"accepted","sample_rate":1,"channels":1,"frame_count":4,"root_note":200}]}"#.as_slice()),SourceMetadataStatus::Accepted,127,127),
        (Some(br#"{"samples":[{"id":1,"name":"salvaged","root_note":48}]}"#.as_slice()),SourceMetadataStatus::Rejected,60,48),
        (Some(br#"[[[1,"sequence",48000,1,4,48,null,null]]]"#.as_slice()),SourceMetadataStatus::Accepted,48,48),
    ] {
        let mut entries=vec![("samples/1.wav",wave.as_slice())];if let Some(metadata)=metadata {entries.push(("metadata.json",metadata));}
        let capture=capture(&entries);let (library,_)=convert_library(capture.clone());
        assert_eq!(library.source_metadata.status(),status);
        assert_eq!(library.source_metadata.root_key(&capture,SourceId::new(1)).unwrap().as_u8(),source_root);
        let resources=prepare_sampler_resources(library,limits()).unwrap();let resource=bound(&resources,1);
        assert_eq!(resource.v1_root().unwrap().as_u8(),source_root);assert_eq!(resource.native_root().unwrap().as_u8(),native_root);
        assert_eq!(resource.root_changed(),source_root!=native_root);
        assert_eq!(resource.metadata_repaired(),status==SourceMetadataStatus::Rejected);
    }
}
#[test]
fn unavailable_resources_stay_classified_and_entity_budgets_are_exact() {
    let wave = wave();
    let capture = capture(&[
        ("samples/1.wav", &wave),
        ("samples/01.wav", &wave),
        ("samples/2.wav", b"bad"),
        ("samples/3.wav", &wave),
    ]);
    let (library, authority) = convert_library(capture.clone());
    let original = authority.snapshot().clone();
    let resources = prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(2),
            zones: SamplerZoneCount::new(1),
        },
    )
    .unwrap();
    for source in [1, 2] {
        assert_eq!(
            resources
                .bindings
                .resolve(&capture, SourceId::new(source))
                .unwrap(),
            SamplerResourceResolution::Omitted
        );
    }
    assert_eq!(
        resources
            .bindings
            .resolve(&capture, SourceId::new(4))
            .unwrap(),
        SamplerResourceResolution::Undeclared
    );
    assert_eq!(resources.sampling.maps().len(), 2);
    assert_eq!(authority.snapshot(), &original);
    for bound in [
        SamplerResourceLimits {
            maps: SamplerMapCount::new(1),
            zones: SamplerZoneCount::new(1),
        },
        SamplerResourceLimits {
            maps: SamplerMapCount::new(2),
            zones: SamplerZoneCount::new(0),
        },
    ] {
        let (library, authority) = convert_library(capture.clone());
        let original = authority.snapshot().clone();
        assert!(matches!(
            prepare_sampler_resources(library, bound),
            Err(SamplerError::Budget)
        ));
        assert_eq!(authority.snapshot(), &original);
    }
}
#[test]
fn modified_library_values_and_foreign_source_observations_refuse() {
    let wave = wave();
    let capture = capture(&[("samples/1.wav", &wave)]);
    let (mut library, _) = convert_library(capture.clone());
    let original = &library.sampling.samples()[0];
    library.sampling = SamplingData::new(
        vec![SampleAsset::new(
            original.id(),
            "changed".into(),
            original.description().into(),
            original.pcm(),
            original.defaults(),
            original.source().clone(),
        )],
        vec![],
    )
    .unwrap();
    assert!(matches!(
        prepare_sampler_resources(library, limits()),
        Err(SamplerError::LibraryContext)
    ));
    let (mut first, _) = convert_library(capture.clone());
    let (second, _) = convert_library(self::capture(&[("samples/1.wav", &wave)]));
    first.source_metadata = second.source_metadata;
    assert!(prepare_sampler_resources(first, limits()).is_err());
    let (mut first, _) = convert_library(capture.clone());
    let (second, _) = convert_library(self::capture(&[("samples/1.wav", &wave)]));
    first.trace = second.trace;
    assert!(matches!(
        prepare_sampler_resources(first, limits()),
        Err(SamplerError::LibraryContext)
    ));
}

#[test]
fn reference_interpretation_preserves_object_ids_and_detects_u64_saturation_exactly() {
    use synth_core::params::ModuleType;
    use synth_project_v2::format::LegacyProjectVersion;
    use synth_v1_import::{
        authoring::saved_parameters::LegacyParameterLookup,
        conversion::parameters::InterpretedParameter,
    };
    let catalogue = Catalogue::builtin().unwrap();
    for version in [LegacyProjectVersion::V1_0, LegacyProjectVersion::V1_1] {
        let module = catalogue.module(version, ModuleType::Sampler).unwrap();
        let select = module
            .parameter("sample_select", LegacyParameterLookup::Patch)
            .unwrap();
        for (raw, source, route, numeric_changed, type_changed) in [
            (
                "{\"sample_id\":18446744073709551615}",
                u64::MAX,
                SamplerReferenceRoute::ObjectId,
                false,
                false,
            ),
            (
                "{\"sample_id\":16777217}",
                16_777_217,
                SamplerReferenceRoute::ObjectId,
                false,
                false,
            ),
            (
                "16777217",
                16_777_216,
                SamplerReferenceRoute::Numeric,
                true,
                false,
            ),
            (
                "18446744073709551616",
                u64::MAX,
                SamplerReferenceRoute::Numeric,
                false,
                true,
            ),
            ("1.5", 1, SamplerReferenceRoute::Numeric, false, true),
            ("-1", 0, SamplerReferenceRoute::Numeric, false, true),
            ("-0.0", 0, SamplerReferenceRoute::Numeric, false, true),
            ("1e39", u64::MAX, SamplerReferenceRoute::Numeric, true, true),
            ("true", 1, SamplerReferenceRoute::Bool, false, false),
            (
                "\"unknown\"",
                0,
                SamplerReferenceRoute::Choice,
                false,
                false,
            ),
        ] {
            let interpreted = InterpretedParameter::decode(select, raw).unwrap();
            let reference = SamplerReferenceInput::capture(&interpreted)
                .unwrap()
                .unwrap();
            assert_eq!(reference.source().as_u64(), source, "{raw}");
            assert_eq!(reference.route(), route, "{raw}");
            assert_eq!(reference.numeric_changed(), numeric_changed, "{raw}");
            assert_eq!(reference.type_changed(), type_changed, "{raw}");
            assert_eq!(reference.unknown_choice(), raw == "\"unknown\"");
        }
        let level = module
            .parameter("level", LegacyParameterLookup::Patch)
            .unwrap();
        let input = InterpretedParameter::decode(level, "{\"sample_id\":4294967297}").unwrap();
        assert_eq!(
            SamplerReferenceInput::capture(&input)
                .unwrap()
                .unwrap()
                .source()
                .as_u64(),
            4_294_967_297
        );
        assert!(
            SamplerReferenceInput::capture(&InterpretedParameter::decode(level, "0.5").unwrap())
                .unwrap()
                .is_none()
        );
        for raw in [
            "null",
            "[]",
            "{}",
            "{\"sample_id\":1.0}",
            "{\"sample_id\":-1}",
        ] {
            assert!(InterpretedParameter::decode(select, raw).is_err(), "{raw}");
        }
        let foreign = catalogue
            .module(version, ModuleType::Amplifier)
            .unwrap()
            .parameter("level", LegacyParameterLookup::Patch)
            .unwrap();
        assert!(
            SamplerReferenceInput::capture(
                &InterpretedParameter::decode(foreign, "{\"sample_id\":1}").unwrap()
            )
            .is_err()
        );
    }
}

#[test]
fn sampler_scalar_seed_preserves_native_requests_and_never_treats_ids_as_scalars() {
    use synth_core::{
        Gain,
        params::{ModuleType, Param, SamplerParam},
    };
    use synth_project_v2::{format::LegacyProjectVersion, graph::NodeDefinition};
    use synth_v1_import::{
        authoring::saved_parameters::LegacyParameterLookup,
        conversion::{
            native_values::{NativeAssignment, NativeModuleValues, NativeValueError, ValueOrigin},
            parameters::{InterpretedParameter, ModuleValues, ParameterDisposition},
        },
    };
    let wave = wave();
    let capture = capture(&[("samples/1.wav", &wave)]);
    let (library, _) = convert_library(capture);
    let mut resources = prepare_sampler_resources(library, limits()).unwrap();
    let module = Catalogue::builtin().unwrap();
    let module = module
        .module(LegacyProjectVersion::V1_1, ModuleType::Sampler)
        .unwrap();
    let owner = resources.allocation.allocate().unwrap();
    let map = bound(&resources, 1).map();
    let mut state = NativeModuleValues::sampler(owner, module, map).unwrap();
    let level = module
        .parameter("level", LegacyParameterLookup::Patch)
        .unwrap();
    let request = InterpretedParameter::decode(level, "4.0").unwrap();
    let NativeAssignment::Fields { fields, .. } = state.apply_interpreted(&request).unwrap() else {
        panic!("scalar assignment expected")
    };
    assert_eq!(fields.len(), 1);
    assert_eq!(fields[0].origin(), ValueOrigin::AuthoredRequest);
    let source_level = state
        .source_effective_values()
        .iter()
        .find_map(|p| match p {
            Param::Sampler(SamplerParam::Level(gain)) => Some(*gain),
            _ => None,
        })
        .unwrap();
    assert_eq!(source_level.as_f32(), 1.0);
    let NodeDefinition::Sampler(native) = state.finish().unwrap() else {
        panic!("Sampler expected")
    };
    assert_eq!(native.map, map);
    assert_eq!(serde_json::to_value(native).unwrap()["level"], 4.0);
    let mut source = ModuleValues::new(module);
    let outcome = source.apply(Param::sample_select(u64::MAX)).unwrap();
    assert_eq!(outcome.disposition(), ParameterDisposition::Applied);
    assert!(outcome.effective().is_none());
    assert!(source.values().iter().any(
        |p| matches!(p,Param::Sampler(SamplerParam::SampleSelect(id)) if id.as_u64()==u64::MAX)
    ));
    let level_change = source
        .apply(Param::Sampler(SamplerParam::Level(Gain::new(4.0))))
        .unwrap();
    assert_eq!(level_change.changes().len(), 1);
    assert!(source.values().iter().any(
        |p| matches!(p,Param::Sampler(SamplerParam::SampleSelect(id)) if id.as_u64()==u64::MAX)
    ));
    let mut scalar_only = NativeModuleValues::sampler(owner, module, map).unwrap();
    assert!(matches!(
        scalar_only.apply(Param::sample_select(u64::MAX)),
        Err(NativeValueError::Parameter)
    ));
    assert!(matches!(
        scalar_only.finish(),
        Err(NativeValueError::Failed)
    ));
}

fn capture_node(parameters: &str, extra_entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let node = format!(
        r#"{{"file_type":"project","version":"1.1","node":{{"id":"smp-1","type":"sampler","parameters":{parameters}}}}}"#
    );
    capture_primary(&node, extra_entries)
}
fn capture_primary(node: &str, extra_entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut capture = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(extra_entries.len() + 1),
        CaptureLimits {
            members: SourceMemberCount::new(100),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(100_000),
            values: JsonValueCount::new(1000),
            pointers: JsonPointerBytes::new(100_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    capture
        .admit_member(&name("project.json"), node.as_bytes())
        .unwrap();
    for (key, bytes) in extra_entries {
        capture.admit_member(&name(key), bytes).unwrap();
    }
    Arc::new(capture.finish().unwrap())
}
#[test]
fn node_replay_distinguishes_final_selection_hydration_and_unavailable_predecessors() {
    use synth_core::params::ModuleType;
    use synth_project_v2::{format::LegacyProjectVersion, graph::NodeDefinition};
    use synth_v1_import::conversion::parameter_object::ParameterTarget;
    let wave = wave();
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Sampler)
        .unwrap();
    for (parameters, selected, hydrated, retained) in [
        (
            r#"{"sample_select":{"sample_id":1},"velocity_sensitivity":{"sample_id":2},"level":4}"#,
            2,
            Some(1),
            true,
        ),
        (
            r#"{"Sample Select":{"sample_id":99},"sample_select":{"sample_id":1}}"#,
            1,
            Some(1),
            true,
        ),
        (
            r#"{"sample_select":{"sample_id":1},"velocity_sensitivity":{"sample_id":99}}"#,
            99,
            Some(1),
            false,
        ),
        (
            r#"{"Sample Select":{"sample_id":1},"sample_select":null}"#,
            0,
            None,
            true,
        ),
        (r#"{"level":null}"#, 0, None, true),
        (r#"{"sample_select":2}"#, 2, None, true),
        (r#"[]"#, 0, None, true),
    ] {
        let source = capture_node(
            parameters,
            &[("samples/1.wav", &wave), ("samples/2.wav", &wave)],
        );
        let (library, _) = convert_library(source.clone());
        let mut resources = prepare_sampler_resources(library, limits()).unwrap();
        let target = ParameterTarget {
            graph: resources.allocation.allocate().unwrap(),
            node: resources.allocation.allocate().unwrap(),
        };
        let node = convert_sampler_node(
            source,
            JsonPointer::parse("/node".into()).unwrap(),
            target,
            module,
            resources.bindings.clone(),
        )
        .unwrap();
        assert_eq!(node.trace.selected().as_u64(), selected, "{parameters}");
        assert_eq!(
            node.trace.hydration().map(|h| h.source().as_u64()),
            hydrated,
            "{parameters}"
        );
        assert_eq!(node.definition.is_some(), retained, "{parameters}");
        if let Some(NodeDefinition::Sampler(native)) = node.definition {
            assert_eq!(native.map, bound(&resources, selected).map());
            if parameters.contains("\"level\":4") {
                assert_eq!(serde_json::to_value(native).unwrap()["level"], 4.0);
            }
        }
        if parameters == r#"{"level":null}"# {
            assert_eq!(
                node.trace.reference_events()[0].input().route(),
                SamplerReferenceRoute::SourceDefault
            );
        }
        if parameters.contains("\"Sample Select\":{\"sample_id\":99}") {
            assert_eq!(
                node.trace.reference_events()[0].outcome(),
                SamplerReferenceOutcome::Undeclared
            );
            assert!(node.trace.reference_events()[1].before().is_none());
        }
    }
}

struct PreparedSampler {
    source: Arc<SourceCapture>,
    root: synth_project_v2::document::ProjectCandidate,
    assets: synth_project_v2::assets::CanonicalAssets,
    library_trace: LibraryTrace,
    node_trace: SamplerNodeTrace,
}
fn prepare_sampler(parameters: &str, entries: &[(&str, &[u8])]) -> PreparedSampler {
    let wave = wave();
    let mut members = vec![
        ("samples/1.wav", wave.as_slice()),
        ("samples/2.wav", wave.as_slice()),
    ];
    members.extend_from_slice(entries);
    prepare_sampler_source(capture_node(parameters, &members))
}
fn prepare_sampler_source(source: Arc<SourceCapture>) -> PreparedSampler {
    use synth_core::params::ModuleType;
    use synth_project_v2::{
        format::LegacyProjectVersion,
        graph::{GraphDefinition, GraphNode},
        identity::{ChannelId, GraphId, InstrumentId, PatchId},
    };
    use synth_v1_import::conversion::parameter_object::ParameterTarget;
    let (library, authority) = convert_library(source.clone());
    let mut resources = prepare_sampler_resources(library, self::limits()).unwrap();
    let target = ParameterTarget {
        graph: resources.allocation.allocate().unwrap(),
        node: resources.allocation.allocate().unwrap(),
    };
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Sampler)
        .unwrap();
    let node = convert_sampler_node(
        source.clone(),
        JsonPointer::parse("/node".into()).unwrap(),
        target,
        module,
        resources.bindings.clone(),
    )
    .unwrap();
    let mut nodes = Vec::new();
    if let Some(definition) = node.definition {
        nodes.push(GraphNode {
            id: target.node,
            description: String::new(),
            definition,
        });
    }
    let voice = GraphDefinition {
        id: target.graph,
        nodes,
        edges: vec![],
        output: None,
    };
    let instrument: InstrumentId = resources.allocation.allocate().unwrap();
    let patch: PatchId = resources.allocation.allocate().unwrap();
    let channel: ChannelId = resources.allocation.allocate().unwrap();
    let effects: GraphId = resources.allocation.allocate().unwrap();
    let (mut root, mut assets) = fixture::fixture();
    root.instruments.push(serde_json::from_value(serde_json::json!({
        "id":instrument,"name":"Converted","description":"","category":"uncategorized","color":null,
        "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":2,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
        "trim":1.0,"patch":{"id":patch,"metadata":{"name":"Converted","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]},"graph":voice,"output_trim":1.0},
        "channel":{"id":channel,"mix":{"volume":1.0,"pan":0.0,"mute":false},"inserts":{"id":effects,"nodes":[],"edges":[],"output":null},"insert_order":[]}
    })).unwrap());
    root.sampling = resources.sampling;
    root.allocation = resources.allocation.candidate_snapshot(&authority).unwrap();
    for asset in resources.assets.iter() {
        let _id = assets
            .insert_lease(
                resources
                    .assets
                    .lease(asset.id(), asset.encoding())
                    .unwrap(),
            )
            .unwrap();
    }
    PreparedSampler {
        source,
        root,
        assets,
        library_trace: resources.library_trace,
        node_trace: node.trace,
    }
}
fn reported_sampler(
    parameters: &str,
    version: u32,
    limits: synth_v1_import::conversion::report::ReportLimits,
) -> Result<
    synth_v1_import::conversion::report::ConversionReport,
    synth_v1_import::conversion::report::ReportError,
> {
    use synth_v1_import::conversion::report::ReportBuilder;
    let PreparedSampler {
        source,
        root,
        assets,
        library_trace,
        node_trace,
    } = prepare_sampler(parameters, &[]);
    let catalogue = Catalogue::builtin().unwrap();
    let native = root.validate(&assets).unwrap();
    let mut report = if version == 5 {
        ReportBuilder::new_v5(source, &native, &catalogue, limits)?
    } else {
        ReportBuilder::new_v4(source, &native, &catalogue, limits)?
    };
    library_trace.emit_report(&mut report)?;
    node_trace.emit_report(&mut report)?;
    report.finish()
}
fn report_limits() -> synth_v1_import::conversion::report::ReportLimits {
    use synth_v1_import::conversion::report::*;
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(10000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}

#[test]
fn standalone_reports_refuse_real_project_sample_evidence_on_public_and_direct_paths() {
    use synth_project_v2::{
        format::package::ValidatedPackage,
        graph::NodeDefinition,
        standalone::{PackageResources, PresetCandidate, PresetContent},
    };
    use synth_v1_import::conversion::report::{ReportAction, ReportBuilder, ReportError};
    let catalogue = Catalogue::builtin().unwrap();
    let parameters = r#"{"sample_select":{"sample_id":1}}"#;
    let evidence_report = reported_sampler(parameters, 5, report_limits()).unwrap();
    let actions: Vec<_> =
        evidence_report
            .entries()
            .filter_map(|entry| match entry.action() {
                action @ (ReportAction::DecodedSample { .. }
                | ReportAction::SamplerResource { .. }) => Some(action.clone()),
                _ => None,
            })
            .collect();
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, ReportAction::DecodedSample { .. }))
    );
    assert!(
        actions
            .iter()
            .any(|action| matches!(action, ReportAction::SamplerResource { .. }))
    );
    let prepared = prepare_sampler(parameters, &[]);
    let instrument = prepared.root.instruments[0].clone();
    let NodeDefinition::Sampler(sampler) = &instrument.patch.graph.nodes[0].definition else {
        panic!("Sampler");
    };
    let map = prepared
        .root
        .sampling
        .maps()
        .iter()
        .find(|map| map.id() == sampler.map)
        .unwrap()
        .clone();
    let samples = prepared
        .root
        .sampling
        .samples()
        .iter()
        .filter(|sample| map.zones().iter().any(|zone| zone.sample() == sample.id()))
        .cloned()
        .collect();
    let sampling = SamplingData::new(samples, vec![map]).unwrap();
    let mut assets = synth_project_v2::assets::CanonicalAssets::default();
    for (id, encoding) in sampling.asset_references() {
        let inserted = assets
            .insert_lease(prepared.assets.lease(id, encoding).unwrap())
            .unwrap();
        assert_eq!(inserted, id);
    }
    let body = PresetCandidate {
        resources: PackageResources {
            allocation: prepared.root.allocation,
            sampling,
            tunings: vec![],
        },
        source_context: None,
        content: PresetContent::Instrument(Box::new(instrument)),
        layouts: vec![],
    };
    let package = ValidatedPackage::Preset(Box::new(body.validate(assets).unwrap()));
    let source = Arc::new(
        SourceDocument::decode_standalone(
            Arc::from(r#"{"name":"Sampler"}"#),
            StandaloneSourceKind::Patch,
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(100),
                pointer_bytes: JsonPointerBytes::new(1000),
            },
        )
        .unwrap(),
    );
    for action in actions {
        for direct in [false, true] {
            let mut builder = ReportBuilder::new_standalone(
                source.clone(),
                &package,
                &catalogue,
                report_limits(),
            )
            .unwrap();
            let result = if direct {
                builder.record(JsonPointer::root().member("name"), action.clone())
            } else {
                match action.clone() {
                    ReportAction::DecodedSample { evidence, .. } => {
                        builder.record_sample_decode(evidence)
                    }
                    ReportAction::SamplerResource { evidence } => {
                        builder.record_sampler_resource(evidence)
                    }
                    _ => unreachable!(),
                }
            };
            assert!(matches!(
                result,
                Err(ReportError::StandaloneCaptureRequired)
            ));
            assert!(matches!(builder.finish(), Err(ReportError::Failed)));
        }
    }
}
#[test]
fn version_five_reports_intended_maps_and_hydration_without_changing_older_profiles() {
    use synth_v1_import::conversion::report::{ReportBytes, ReportError};
    let parameters = r#"{"sample_select":{"sample_id":1}}"#;
    let report = reported_sampler(parameters, 5, report_limits()).unwrap();
    let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    assert_eq!(json["header"]["version"], 5);
    let row = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["action"]["kind"] == "sampler_resource")
        .unwrap();
    assert_eq!(row["action"]["source_sample"], 1);
    assert_eq!(row["action"]["route"], "object_id");
    assert_eq!(row["action"]["hydration_request"], 1);
    assert_eq!(row["action"]["native_root"], 60);
    let root: std::collections::BTreeMap<String, &serde_json::value::RawValue> =
        serde_json::from_str(report.export_json()).unwrap();
    let entries: Vec<&serde_json::value::RawValue> =
        serde_json::from_str(root["entries"].get()).unwrap();
    let action = entries
        .iter()
        .find_map(|entry| {
            let fields: std::collections::BTreeMap<String, &serde_json::value::RawValue> =
                serde_json::from_str(entry.get()).unwrap();
            let action = fields["action"].get();
            action
                .starts_with("{\"kind\":\"sampler_resource\"")
                .then_some(action)
        })
        .unwrap();
    let mut action = action.to_owned();
    for key in ["graph", "node", "map", "sample"] {
        action = action.replace(
            &format!("\"{}\"", row["action"][key].as_str().unwrap()),
            &format!("\"<{key}>\""),
        );
    }
    assert_eq!(
        action,
        include_str!("fixtures/v1_sampler_resource_v5.json").trim_end()
    );

    let map: serde_json::Value =
        serde_json::from_str(row["native_json"].as_str().unwrap()).unwrap();
    assert_eq!(map["id"], row["action"]["map"]);
    assert_eq!(map["zones"][0]["sample"], row["action"]["sample"]);
    let report = reported_sampler(
        r#"{"sample_select":{"sample_id":1},"velocity_sensitivity":{"sample_id":2}}"#,
        5,
        report_limits(),
    )
    .unwrap();
    let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    let observations = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|row| row["action"]["kind"] == "sampler_resource")
        .collect::<Vec<_>>();
    assert_eq!(observations.len(), 2);
    assert_eq!(observations[0]["action"]["source_sample"], 1);
    assert_eq!(observations[1]["action"]["source_sample"], 2);
    assert_eq!(observations[1]["action"]["hydration_request"], 1);
    assert!(
        report
            .export_json()
            .contains("v1_sampler_project_hydration")
    );
    assert!(matches!(
        reported_sampler(parameters, 4, report_limits()),
        Err(ReportError::Version)
    ));
    let baseline = reported_sampler(parameters, 5, report_limits()).unwrap();
    let mut exact = report_limits();
    exact.encoded_bytes = ReportBytes::new(baseline.export_json().len());
    assert_eq!(
        reported_sampler(parameters, 5, exact)
            .unwrap()
            .export_json(),
        baseline.export_json()
    );
    exact.encoded_bytes = ReportBytes::new(baseline.export_json().len() - 1);
    assert!(matches!(
        reported_sampler(parameters, 5, exact),
        Err(ReportError::Budget)
    ));
    for parameters in [
        "{}",
        r#"{"sample_select":null}"#,
        r#"{"sample_select":{"sample_id":99}}"#,
    ] {
        let report = reported_sampler(parameters, 5, report_limits()).unwrap();
        assert!(!report.export_json().is_empty());
    }
}

#[test]
fn sampler_report_binding_failures_poison_completion_and_cloned_evidence_cannot_retarget() {
    use synth_v1_import::conversion::report::{ReportAction, ReportBuilder, ReportError};
    let PreparedSampler {
        source,
        root,
        assets,
        library_trace,
        node_trace,
    } = prepare_sampler(r#"{"sample_select":{"sample_id":1}}"#, &[]);
    let native = root.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_v5(source.clone(), &native, &catalogue, report_limits()).unwrap();
    library_trace.emit_report(&mut builder).unwrap();
    node_trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    let evidence = report
        .entries()
        .find_map(|row| match row.action() {
            ReportAction::SamplerResource { evidence } => Some(evidence.clone()),
            _ => None,
        })
        .unwrap();
    // Identical IDs/bytes do not grant a fresh capture the original authority.
    let foreign = prepare_sampler(r#"{"sample_select":{"sample_id":1}}"#, &[]);
    let mut builder =
        ReportBuilder::new_v5(foreign.source, &native, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        builder.record_sampler_resource(evidence.clone()),
        Err(ReportError::Source)
    ));
    assert!(builder.finish().is_err());
    let other = source
        .coordinate(
            &SourceMemberName::primary(),
            JsonPointer::parse("/node/parameters".into()).unwrap(),
        )
        .unwrap();
    let mut builder =
        ReportBuilder::new_v5(source.clone(), &native, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        builder.record_at(
            other,
            ReportAction::SamplerResource {
                evidence: evidence.clone()
            }
        ),
        Err(ReportError::Source)
    ));
    assert!(builder.finish().is_err());
    // A resource observation cannot invent the library's single SampleMappings binding.
    let mut builder = ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        builder.record_sampler_resource(evidence),
        Err(ReportError::Source)
    ));
    assert!(builder.finish().is_err());
}

#[test]
fn sampler_traces_reject_modified_nodes_maps_and_missing_library_bindings() {
    use synth_project_v2::{graph::NodeDefinition, sampling::SampleMap};
    use synth_v1_import::conversion::report::{ReportBuilder, ReportError};
    let catalogue = Catalogue::builtin().unwrap();
    for mutation in ["node", "map", "membership", "unbound", "version"] {
        let PreparedSampler {
            source,
            mut root,
            assets,
            library_trace,
            node_trace,
        } = prepare_sampler(r#"{"sample_select":{"sample_id":1}}"#, &[]);
        match mutation {
            "node" => {
                let NodeDefinition::Sampler(node) =
                    &mut root.instruments[0].patch.graph.nodes[0].definition
                else {
                    panic!("expected Sampler")
                };
                node.pitch_tracking = !node.pitch_tracking;
            }
            "map" => {
                let maps = root
                    .sampling
                    .maps()
                    .iter()
                    .map(|map| {
                        SampleMap::new(
                            map.id(),
                            "modified".into(),
                            map.selection(),
                            map.zones().to_vec(),
                        )
                        .unwrap()
                    })
                    .collect();
                root.sampling = SamplingData::new(root.sampling.samples().to_vec(), maps).unwrap();
            }
            "membership" => root.instruments[0].patch.graph.nodes.clear(),
            _ => {}
        }
        let native = root.validate(&assets).unwrap();
        let mut builder = if mutation == "version" {
            ReportBuilder::new_v4(source, &native, &catalogue, report_limits()).unwrap()
        } else {
            ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap()
        };
        if mutation != "unbound" {
            library_trace.emit_report(&mut builder).unwrap();
        }
        let error = node_trace.emit_report(&mut builder).unwrap_err();
        if mutation == "version" {
            assert!(matches!(error, ReportError::Version));
        }
        assert!(builder.finish().is_err(), "{mutation}");
    }
}

#[test]
fn sampler_report_resource_budgets_and_metadata_hydration_differences_are_explicit() {
    use synth_v1_import::conversion::report::{
        ReportBuilder, ReportBytes, ReportEntries, ReportError,
    };
    let parameters = r#"{"sample_select":{"sample_id":1}}"#;
    let baseline = reported_sampler(parameters, 5, report_limits()).unwrap();
    let count = baseline.entries().count();
    let mut exact = report_limits();
    exact.entries = ReportEntries::new(count);
    assert_eq!(
        reported_sampler(parameters, 5, exact)
            .unwrap()
            .export_json(),
        baseline.export_json()
    );
    exact.entries = ReportEntries::new(count - 1);
    assert!(matches!(
        reported_sampler(parameters, 5, exact),
        Err(ReportError::Budget)
    ));
    let mut tiny = report_limits();
    tiny.native_capture_bytes = ReportBytes::new(0);
    assert!(matches!(
        reported_sampler(parameters, 5, tiny),
        Err(ReportError::Budget)
    ));
    let PreparedSampler {
        source,
        root,
        assets,
        library_trace,
        node_trace,
    } = prepare_sampler(
        parameters,
        &[(
            "metadata.json",
            br#"{"samples":[{"id":1,"name":"salvaged","root_note":48}]}"#,
        )],
    );
    let native = root.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap();
    library_trace.emit_report(&mut builder).unwrap();
    node_trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    let row = json["entries"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["action"]["kind"] == "sampler_resource")
        .unwrap();
    assert_eq!(row["action"]["v1_hydration_root"], 60);
    assert_eq!(row["action"]["native_root"], 48);
    assert_eq!(row["action"]["metadata_repaired"], true);
    assert!(
        report
            .export_json()
            .contains("v1_sampler_metadata_root_repair")
    );
}

fn positional_sampler_graph_source(primary: &str, short: bool) -> String {
    let mut root: serde_json::Value = serde_json::from_str(primary).unwrap();
    fn module(node: &serde_json::Value) -> serde_json::Value {
        serde_json::json!([
            node.get("id")
                .cloned()
                .unwrap_or_else(|| serde_json::json!("sam-9")),
            node["type"],
            [0, 0],
            "",
            node.get("parameters")
                .cloned()
                .unwrap_or_else(|| serde_json::json!({})),
            {}
        ])
    }
    root["node"] = module(&root["node"]);
    if short {
        root["node"].as_array_mut().unwrap().truncate(3);
    }
    let modules: Vec<_> = root["patch"]["modules"]
        .as_array()
        .unwrap()
        .iter()
        .map(|node| {
            let mut row = module(node);
            if short {
                row.as_array_mut().unwrap().truncate(3);
            }
            row
        })
        .collect();
    let connections: Vec<_> = root["patch"]["connections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| serde_json::json!([edge["from"], edge["to"]]))
        .collect();
    root["patch"] = serde_json::json!([
        "Patch",
        null,
        "1",
        null,
        null,
        null,
        [],
        modules,
        connections,
        [],
        {}
    ]);
    root.to_string()
}

fn assert_short_sampler_anchors(
    report: &synth_v1_import::conversion::report::ConversionReport,
    path: &str,
) {
    use synth_v1_import::conversion::report::{
        Normalization, ReportAction, ReportDestination, ReportOwner,
    };
    let defaults: Vec<_> = report.entries().filter(|entry| matches!(entry.action(),
        ReportAction::Normalized { reason:Normalization::SourceDefault, destination:ReportDestination::NodeField { field,.. },.. }
        if field.as_str().starts_with("/sampler/"))).collect();
    assert!(!defaults.is_empty());
    assert!(defaults.iter().all(|entry| entry.path().as_str() == path));
    let ReportAction::Normalized {
        destination: ReportDestination::NodeField { node, .. },
        ..
    } = defaults[0].action()
    else {
        panic!("sampler field default")
    };
    let summaries: Vec<_> = report.entries().filter(|entry| matches!(entry.action(),
        ReportAction::Unqualified {owner,capability} if *owner == ReportOwner::entity(*node) && capability.as_str() == "v1_execution")).collect();
    assert_eq!(summaries.len(), 1);
    assert_eq!(summaries[0].path().as_str(), path);
}

fn assert_short_sampler_report(source: Arc<SourceCapture>) {
    use synth_v1_import::conversion::report::ReportBuilder;
    let PreparedSampler {
        root,
        assets,
        library_trace,
        node_trace,
        ..
    } = prepare_sampler_source(source.clone());
    let native = root.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap();
    library_trace.emit_report(&mut builder).unwrap();
    node_trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    assert_short_sampler_anchors(&report, "/node");
    assert!(
        report
            .entries()
            .any(|entry| entry.path().as_str() == "/node")
    );
    assert!(
        !report
            .entries()
            .any(|entry| entry.path().as_str().starts_with("/node/4"))
    );
}

#[test]
fn graph_parent_reports_sampler_maps_and_omits_unavailable_nodes_with_dependent_edges() {
    use synth_project_v2::editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout};
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount,
            saved_modules::SavedModuleCount,
        },
        conversion::{graph_parts::*, report::ReportBuilder},
    };
    let catalogue = Catalogue::builtin().unwrap();
    let wave = wave();
    for (source_id, retained) in [(1, true), (99, false)] {
        for mode in 0..3 {
            if mode == 2 && source_id == 99 {
                continue;
            }
            let positional = mode != 0;
            let parameters = format!(r#"{{"sample_select":{{"sample_id":{source_id}}}}}"#);
            let primary = format!(
                r#"{{"file_type":"project","version":"1.1","node":{{"type":"sampler","parameters":{parameters}}},"patch":{{"modules":[{{"id":"sam-1","type":"sampler","position":{{"x":0,"y":0}},"parameters":{parameters}}},{{"id":"amp-1","type":"amplifier","position":{{"x":10,"y":0}}}}],"connections":[{{"from":["sam-1","out"],"to":["amp-1","in"]}}]}}}}"#
            );
            let primary = if positional {
                positional_sampler_graph_source(&primary, mode == 2)
            } else {
                primary
            };
            let source = capture_primary(&primary, &[("samples/1.wav", &wave)]);
            if mode == 2 {
                assert_short_sampler_report(source.clone());
            }
            let PreparedSampler {
                mut root,
                assets,
                library_trace,
                node_trace,
                ..
            } = prepare_sampler_source(source.clone());
            let authority = AllocationAuthority::open(root.allocation.clone());
            let targets = InstrumentGraphTargets::new(
                root.instruments[0].patch.graph.id,
                root.instruments[0].channel.inserts.id,
            )
            .unwrap();
            let scope = JsonPointer::parse("/patch".into()).unwrap();
            let converted = convert_graph_parts_with_sampler_resources(
                scope.clone(),
                targets,
                &catalogue,
                authority.begin(),
                GraphSourceLimits {
                    modules: SavedModuleCount::new(2),
                    connections: LegacyConnectionCount::new(1),
                },
                node_trace.bindings().clone(),
            )
            .unwrap();
            let GraphConversionOutcome::Retained { parts, trace } = converted.outcome else {
                panic!("graph omitted")
            };
            assert_eq!(parts.voice.nodes.len(), if retained { 2 } else { 1 });
            assert_eq!(parts.voice.edges.len(), usize::from(retained));
            assert!(
                matches!(
                    parts
                        .bindings
                        .resolve(source.primary(), &scope, "sam-1")
                        .unwrap(),
                    ModuleResolution::Retained(_)
                ) == retained
            );
            let mut allocation = converted.allocation;
            root.editor.layouts.push(GraphLayout {
                version: EditorLayoutVersion,
                id: allocation.allocate().unwrap(),
                scope: EditorLayoutScope::Instrument {
                    instrument: root.instruments[0].id,
                },
                nodes: parts.positions,
                groups: vec![],
                viewport: None,
            });
            root.instruments[0].patch.graph = parts.voice;
            root.instruments[0].channel.inserts = parts.effects;
            root.allocation = allocation.candidate_snapshot(&authority).unwrap();
            let native = root.validate(&assets).unwrap();
            let mut report =
                ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap();
            library_trace.emit_report(&mut report).unwrap();
            trace.emit_report(&mut report).unwrap();
            let report = report.finish().unwrap();
            if mode == 2 {
                assert_short_sampler_anchors(&report, "/patch/7/0");
                assert!(
                    report
                        .entries()
                        .any(|entry| entry.path().as_str() == "/patch/7/0")
                );
                assert!(
                    !report
                        .entries()
                        .any(|entry| entry.path().as_str().starts_with("/patch/7/0/4"))
                );
            }
            let rows: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
            let entries = rows["entries"].as_array().unwrap();
            assert_eq!(
                entries
                    .iter()
                    .filter(|row| row["action"]["kind"] == "sampler_resource"
                        && row["action"]["outcome"] == "mapped")
                    .count(),
                usize::from(retained)
            );
            if !retained {
                let paths = if positional {
                    ["/patch/7/0", "/patch/8/0"]
                } else {
                    ["/patch/modules/0", "/patch/connections/0"]
                };
                for pointer in paths {
                    assert!(
                        entries.iter().any(|row| row["source_path"] == pointer
                            && row["action"]["kind"] == "omitted"),
                        "{pointer}"
                    );
                }
            }
        }
    }
}

#[test]
fn zero_selection_and_unavailable_writes_keep_hydration_exact_ids_and_single_omissions() {
    let report = reported_sampler(
        r#"{"sample_select":{"sample_id":1},"start_offset":{"sample_id":0}}"#,
        5,
        report_limits(),
    )
    .unwrap();
    assert!(
        report
            .export_json()
            .contains("v1_sampler_project_hydration")
    );
    assert!(report.export_json().contains("v1_sampler_hydration_root"));
    for (raw, source_id, numeric_changed, type_changed) in [
        ("1e39", u64::MAX, true, true),
        ("16777217", 16_777_216, true, false),
        ("{\"sample_id\":99}", 99, false, false),
    ] {
        for retained in [false, true] {
            let later = if retained {
                r#", "start_offset":{"sample_id":1}"#
            } else {
                ""
            };
            let parameters = format!(r#"{{"sample_select":{raw}{later}}}"#);
            let report = reported_sampler(&parameters, 5, report_limits()).unwrap();
            let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
            let entries = json["entries"].as_array().unwrap();
            let row = entries
                .iter()
                .find(|row| row["action"]["kind"] == "sampler_resource")
                .unwrap();
            assert_eq!(row["action"]["source_sample"].as_u64(), Some(source_id));
            assert_eq!(row["action"]["numeric_changed"], numeric_changed);
            assert_eq!(row["action"]["type_changed"], type_changed);
            assert_eq!(row["action"]["outcome"], "undeclared");
            for key in ["map", "sample"] {
                assert!(row["action"][key].is_null());
            }
            assert_eq!(row["action"]["node"].is_string(), retained);
            assert_eq!(row["action"]["graph"].is_string(), retained);
            assert!(row["native_json"].is_null());
            assert_eq!(
                entries
                    .iter()
                    .filter(|row| row["source_path"] == "/node/parameters/sample_select"
                        && row["action"]["kind"] == "omitted")
                    .count(),
                1
            );
        }
    }
}

#[test]
fn unavailable_aliases_and_differing_hydration_roots_have_typed_observations() {
    use synth_v1_import::conversion::report::ReportBuilder;
    let alias = wave();
    for (parameters, extras, expected_outcome, root_difference) in [
        (r#"{"sample_select":1.5,"start_offset":{"sample_id":2}}"#,
         vec![("samples/01.wav", alias.as_slice())], "omitted", false),
        (r#"{"sample_select":{"sample_id":1},"start_offset":{"sample_id":2}}"#,
         vec![("metadata.json", br#"{"samples":[{"id":1,"name":"A","sample_rate":48000,"channels":1,"frame_count":4,"root_note":60},{"id":2,"name":"B","sample_rate":48000,"channels":1,"frame_count":4,"root_note":48}]}"#.as_slice())], "mapped", true),
    ] {
        let PreparedSampler { source, root, assets, library_trace, node_trace } = prepare_sampler(parameters, &extras);
        let native = root.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut builder = ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap();
        library_trace.emit_report(&mut builder).unwrap();
        node_trace.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
        let row = json["entries"].as_array().unwrap().iter().find(|row| row["action"]["kind"] == "sampler_resource").unwrap();
        assert_eq!(row["action"]["outcome"], expected_outcome);
        assert_eq!(row["action"]["source_sample"], 1);
        if expected_outcome == "omitted" { assert_eq!(row["action"]["type_changed"], true); }
        assert_eq!(report.export_json().contains("v1_sampler_hydration_root"), root_difference);
    }
}

#[test]
fn converted_sampler_round_trips_native_identity_assets_and_report_source_lifetimes() {
    use synth_project_v2::format::{DecodedEnvelope, SemanticProjectDigest, encode_envelope};
    use synth_v1_import::conversion::report::ReportBuilder;
    let PreparedSampler {
        source,
        root,
        assets,
        library_trace,
        node_trace,
    } = prepare_sampler(
        r#"{"sample_select":{"sample_id":1},"level":2.5,"direction":"Reverse","play_mode":"Loop"}"#,
        &[],
    );
    let native = root.validate(&assets).unwrap();
    let encoded = encode_envelope(
        &native,
        &assets,
        synth_project_v2::format::PublicationId::from([7; 32]),
        FormatReadLimits::DEFAULT,
    )
    .unwrap();
    let decoded = DecodedEnvelope::decode(&encoded, FormatReadLimits::DEFAULT)
        .unwrap()
        .validate(&assets)
        .unwrap();
    assert_eq!(native, decoded);
    assert_eq!(
        SemanticProjectDigest::of(&native).unwrap(),
        SemanticProjectDigest::of(&decoded).unwrap()
    );
    assert_eq!(
        encoded,
        encode_envelope(
            &decoded,
            &assets,
            synth_project_v2::format::PublicationId::from([7; 32]),
            FormatReadLimits::DEFAULT
        )
        .unwrap()
    );
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new_v5(source, &native, &catalogue, report_limits()).unwrap();
    library_trace.emit_report(&mut builder).unwrap();
    node_trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(&decoded).unwrap();
    let export = report.export_json().to_owned();
    drop(native);
    drop(decoded);
    drop(assets);
    assert_eq!(report.export_json(), export);
    assert!(
        report
            .entries()
            .any(|entry| entry.original() == Some(r#"{"sample_id":1}"#))
    );
}
