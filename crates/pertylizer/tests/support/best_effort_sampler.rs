//! Actual V1 source selection/hydration controls for the standalone importer.
use pertylizer::patch::ParamValue;
use std::collections::BTreeMap;
use synth_core::{
    Cents, Describable, Gain, ModuleParam, NormalizedValue, PolyModule, SampleId,
    params::{Param, PlayDirection, SamplerParam, SamplerPlayMode},
};
use synth_modules::Sampler;
fn selected(module: &Sampler) -> SampleId {
    module
        .get_params()
        .into_iter()
        .find_map(|p| match p {
            Param::Sampler(SamplerParam::SampleSelect(id)) => Some(id),
            _ => None,
        })
        .unwrap()
}
#[test]
fn actual_sampler_constructor_and_setters_keep_exact_foreign_ids() {
    let mut module = Sampler::new();
    let expected = [
        Param::Sampler(SamplerParam::SampleSelect(SampleId::new(0))),
        Param::Sampler(SamplerParam::PitchTracking(true)),
        Param::Sampler(SamplerParam::Level(Gain::new(0.8))),
        Param::Sampler(SamplerParam::PlayMode(SamplerPlayMode::Sustain)),
        Param::Sampler(SamplerParam::Direction(PlayDirection::Forward)),
        Param::Sampler(SamplerParam::VelocitySensitivity(NormalizedValue::MAX)),
        Param::Sampler(SamplerParam::FineTune(Cents::ZERO)),
        Param::Sampler(SamplerParam::StartOffset(NormalizedValue::MIN)),
    ];
    assert_eq!(
        serde_json::to_value(module.get_params()).unwrap(),
        serde_json::to_value(expected).unwrap()
    );
    module.set_param(Param::sample_select(u64::MAX));
    assert_eq!(selected(&module), SampleId::new(u64::MAX));
    assert!(module.get_param(&Param::sample_select(u64::MAX)).is_none());
    for request in [
        SamplerParam::PitchTracking(false),
        SamplerParam::Level(Gain::new(4.0)),
        SamplerParam::PlayMode(SamplerPlayMode::Loop),
        SamplerParam::Direction(PlayDirection::Reverse),
        SamplerParam::VelocitySensitivity(NormalizedValue::new(0.25)),
        SamplerParam::FineTune(Cents::new(-30.0)),
        SamplerParam::StartOffset(NormalizedValue::new(0.75)),
    ] {
        let request = Param::Sampler(request);
        let before = module.get_params();
        module.set_param(request);
        let after = module.get_params();
        assert_eq!(selected(&module), SampleId::new(u64::MAX));
        for value in before.iter().filter(|p| !p.same_kind(&request)) {
            assert!(
                after
                    .iter()
                    .any(|p| serde_json::to_value(p).unwrap()
                        == serde_json::to_value(value).unwrap())
            );
        }
        let expected = if matches!(request, Param::Sampler(SamplerParam::Level(_))) {
            1.0
        } else {
            request.as_f32()
        };
        assert_eq!(
            module.get_param(&request).unwrap().to_bits(),
            expected.to_bits()
        );
    }
}
#[test]
fn actual_saved_values_distinguish_object_ids_from_numeric_reference_interpretation() {
    let module = Sampler::new();
    let descriptor = module.descriptor();
    let select = descriptor.find_parameter("sample_select").unwrap();
    for (raw, expected) in [
        ("{\"sample_id\":18446744073709551615}", u64::MAX),
        ("{\"sample_id\":4294967297}", 4_294_967_297),
        ("{\"sample_id\":16777217}", 16_777_217),
        ("4294967297", 4_294_967_296),
        ("16777217", 16_777_216),
        ("1.5", 1),
        ("-1", 0),
        ("1e30", u64::MAX),
        ("1e39", u64::MAX),
        ("true", 1),
        ("\"unknown\"", 0),
    ] {
        let value: ParamValue = serde_json::from_str(raw).unwrap();
        let Param::Sampler(SamplerParam::SampleSelect(actual)) = value.to_param(select) else {
            panic!("reference kind changed")
        };
        assert_eq!(actual.as_u64(), expected, "{raw}");
    }
    for raw in [
        "{\"sample_id\":-1}",
        "{\"sample_id\":1.0}",
        "{\"sample_id\":\"1\"}",
        "{\"sample_id\":18446744073709551616}",
    ] {
        assert!(serde_json::from_str::<ParamValue>(raw).is_err(), "{raw}");
    }
}
#[test]
fn recognized_scalar_key_sample_objects_select_without_overwriting_the_scalar() {
    let mut module = Sampler::new();
    let descriptor = module.descriptor();
    let level = descriptor.find_parameter("level").unwrap();
    module.set_param(
        ParamValue::SampleId {
            sample_id: 4_294_967_297,
        }
        .to_param(level),
    );
    assert_eq!(selected(&module), SampleId::new(4_294_967_297));
    assert_eq!(module.get_param(&level.id), Some(0.8));
    let parameters:BTreeMap<String,ParamValue>=serde_json::from_str(r#"{"Sample Select":{"sample_id":1},"sample_select":{"sample_id":2},"level":{"sample_id":3}}"#).unwrap();
    let mut writes = Vec::new();
    for (key, value) in parameters {
        let parameter = descriptor.find_parameter(&key).unwrap();
        module.set_param(value.to_param(parameter));
        writes.push(selected(&module).as_u64());
    }
    assert_eq!(writes, [1, 3, 2]);
    assert_eq!(selected(&module), SampleId::new(2));
}
#[test]
fn project_hydration_consults_only_the_exact_saved_object_key() {
    use pertylizer::{
        patch::{ModuleBuilder, Patch},
        project::{GlobalProjectState, ProjectFile, default_instrument_state},
        project_apply::apply_project,
        project_diagnostics::DiagnosticCode,
        session::SynthSession,
    };
    use std::sync::{Arc, RwLock};
    use synth_core::{AudioCallbackContext, AudioProcessor, Seconds, audio::DeviceSampleRate};
    use synth_engine::SynthEngine;
    for version in ["1.0", "1.1"] {
        for (key, value, hydrates) in [
            ("sample_select", ParamValue::SampleId { sample_id: 9 }, true),
            (
                "Sample Select",
                ParamValue::SampleId { sample_id: 9 },
                false,
            ),
            ("level", ParamValue::SampleId { sample_id: 9 }, false),
            ("sample_select", ParamValue::Float(9.0), false),
        ] {
            let (mut engine, handle) = SynthEngine::new();
            let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
            let mut instrument = default_instrument_state();
            let id = instrument.id;
            instrument.patch = Patch::new("Sampler hydration");
            let mut module = ModuleBuilder::new(1, synth_core::ModuleType::Sampler).build();
            module.parameters.clear();
            module.parameters.insert(key.into(), value);
            instrument.patch.add_module(module);
            let mut project = ProjectFile::new(
                vec![instrument],
                0,
                None,
                synth_sequencer::Song::new("Sampler hydration"),
                GlobalProjectState::default(),
            );
            project.version = version.into();
            let song = Arc::new(synth_sequencer::SharedSong::new(project.song.clone()));
            let library = Arc::new(RwLock::new(synth_sampler::SampleLibrary::new()));
            let report = apply_project(&project, &session, &song, &library).unwrap();
            let missing = report
                .diagnostics
                .iter()
                .filter(|d| d.code == DiagnosticCode::SampleMissing)
                .count();
            assert_eq!(missing, usize::from(hydrates), "{version} {key}");
            let mut output = [0.0f32; 512];
            engine.process(
                &mut output,
                &AudioCallbackContext {
                    sample_rate: DeviceSampleRate::new(48000),
                    frames: 256,
                    channels: 2,
                    stream_time: 0.0,
                    sample_position: 0,
                    output_latency: Seconds::ZERO,
                },
            );
            let modules = session.state().shared_graph.get_modules_for_instrument(id);
            let sampler = modules
                .iter()
                .find(|m| m.module_type == synth_core::ModuleType::Sampler)
                .unwrap();
            let selected = sampler
                .parameters
                .iter()
                .find_map(|p| match p {
                    Param::Sampler(SamplerParam::SampleSelect(id)) => Some(*id),
                    _ => None,
                })
                .unwrap();
            assert_eq!(selected.as_u64(), 9, "{version} {key}");
        }
    }
}

#[test]
fn actual_project_can_store_one_id_while_playing_another_samples_full_buffer() {
    use pertylizer::{
        patch::{ModuleBuilder, Patch},
        project::{GlobalProjectState, ProjectFile, default_instrument_state},
        project_apply::apply_project,
        session::SynthSession,
    };
    use std::sync::{Arc, RwLock};
    use synth_core::{
        AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, MidiNote, SampleCount,
        Seconds, StreamInfo, Velocity, audio::DeviceSampleRate,
    };
    use synth_engine::SynthEngine;
    use synth_sampler::{
        CropRegion, FrameIndex, LoopRegion, Sample, SampleLibrary, SampleMeta, SampleSource,
    };
    fn render(exact: u64, late: Option<u64>, with_regions: bool) -> (SampleId, f32) {
        let (mut engine, mut handle) = SynthEngine::new();
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        let mut instrument = default_instrument_state();
        let instrument_id = instrument.id;
        let mut patch = Patch::new("Hydration data");
        let mut sampler = ModuleBuilder::new(1, synth_core::ModuleType::Sampler).build();
        sampler.parameters.clear();
        sampler.parameters.insert(
            "sample_select".into(),
            ParamValue::SampleId { sample_id: exact },
        );
        if let Some(late) = late {
            sampler.parameters.insert(
                "velocity_sensitivity".into(),
                ParamValue::SampleId { sample_id: late },
            );
        }
        let sampler_id = sampler.id.clone();
        patch.add_module(sampler);
        patch.add_module(
            ModuleBuilder::new(1, synth_core::ModuleType::Amplifier)
                .param_f("level", 1.0)
                .build(),
        );
        patch.add_module(
            ModuleBuilder::new(1, synth_core::ModuleType::StereoOutput)
                .param_f("master", 1.0)
                .build(),
        );
        patch.add_connection(&sampler_id, "out", "amp-1", "in");
        patch.add_connection("amp-1", "out_l", "out-1", "in_l");
        patch.add_connection("amp-1", "out_r", "out-1", "in_r");
        instrument.patch = patch;
        let project = ProjectFile::new(
            vec![instrument],
            0,
            None,
            synth_sequencer::Song::new("Hydration data"),
            GlobalProjectState::default(),
        );
        let mut library = SampleLibrary::new();
        for id in [1u64, 2] {
            let data = if id == 1 {
                (0..4096)
                    .map(|i| if i < 512 { 0.1 } else { 0.4 })
                    .collect::<Vec<_>>()
            } else {
                vec![0.3; 4096]
            };
            let sample = Sample::new(
                SampleMeta {
                    id: SampleId::new(id),
                    name: format!("sample {id}"),
                    description: String::new(),
                    sample_rate: DeviceSampleRate::new(48000),
                    channels: ChannelCount::Mono,
                    frame_count: SampleCount::new(4096),
                    root_note: Some(MidiNote::new(60)),
                    crop: with_regions.then_some(CropRegion {
                        start: FrameIndex::new(1024),
                        end: FrameIndex::new(2048),
                    }),
                    loop_region: with_regions.then_some(LoopRegion {
                        start: FrameIndex::new(1024),
                        end: FrameIndex::new(2048),
                        crossfade: SampleCount::new(77),
                    }),
                    source: SampleSource::Generated,
                },
                data.into(),
            );
            assert_eq!(
                library.add_with_id(sample, SampleId::new(id)),
                SampleId::new(id)
            );
        }
        let song = Arc::new(synth_sequencer::SharedSong::new(project.song.clone()));
        let library = Arc::new(RwLock::new(library));
        apply_project(&project, &session, &song, &library).unwrap();
        engine.on_stream_start(&StreamInfo {
            sample_rate: DeviceSampleRate::new(48000),
            buffer_size: BufferSize::new(256),
            channels: ChannelCount::Stereo,
            output_latency: std::time::Duration::ZERO,
            input_latency: None,
        });
        let context = AudioCallbackContext {
            sample_rate: DeviceSampleRate::new(48000),
            frames: 256,
            channels: 2,
            stream_time: 0.0,
            sample_position: 0,
            output_latency: Seconds::ZERO,
        };
        let mut output = [0.0f32; 512];
        for _ in 0..4 {
            engine.process(&mut output, &context);
        }
        assert!(handle.note_on(MidiNote::new(60), Velocity::MAX));
        engine.process(&mut output, &context);
        let snapshot = session
            .state()
            .shared_graph
            .get_modules_for_instrument(instrument_id);
        let selected = snapshot
            .iter()
            .find(|m| m.module_type == synth_core::ModuleType::Sampler)
            .unwrap()
            .parameters
            .iter()
            .find_map(|p| match p {
                Param::Sampler(SamplerParam::SampleSelect(id)) => Some(*id),
                _ => None,
            })
            .unwrap();
        (
            selected,
            output.iter().map(|v| v.abs()).fold(0.0f32, f32::max),
        )
    }
    let (selected_a, a) = render(1, None, false);
    let (selected_b, b) = render(2, None, false);
    let (selected_late, late) = render(1, Some(2), false);
    let (selected_zero, zero) = render(1, Some(0), false);
    let (_, regions) = render(1, None, true);
    assert_eq!(selected_a, SampleId::new(1));
    assert_eq!(selected_b, SampleId::new(2));
    assert_eq!(selected_late, SampleId::new(2));
    assert_eq!(selected_zero, SampleId::new(0));
    assert_eq!(zero.to_bits(), a.to_bits());
    assert!(a > 0.001);
    assert!(b > a * 2.0, "{a} {b}");
    assert_eq!(
        late.to_bits(),
        a.to_bits(),
        "late selection must keep exact-key sample A's buffer"
    );
    assert_eq!(
        regions.to_bits(),
        a.to_bits(),
        "project hydration must not activate the sample's crop/loop metadata"
    );
}

fn capture_echoing() -> std::sync::Arc<synth_v1_import::conversion::source::SourceCapture> {
    use std::io::Read;
    use synth_project_v2::{format::FormatReadLimits, json::CanonicalJsonDepth};
    use synth_v1_import::conversion::source::*;
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../assets/examples/projects/echoing.ptz.zip");
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut capture = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(archive.len()),
        CaptureLimits {
            members: SourceMemberCount::new(20),
            names: SourceNameBytes::new(4096),
            payload: SourcePayloadBytes::new(2_000_000),
            values: JsonValueCount::new(100_000),
            pointers: JsonPointerBytes::new(8_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    for index in 0..archive.len() {
        let mut member = archive.by_index(index).unwrap();
        let name = SourceMemberName::parse(member.name().into()).unwrap();
        assert!(member.size() <= 2_000_000);
        let mut bytes = Vec::new();
        member.read_to_end(&mut bytes).unwrap();
        capture.admit_member(&name, &bytes).unwrap();
    }
    std::sync::Arc::new(capture.finish().unwrap())
}

#[test]
fn echoing_retains_nine_sampler_nodes_with_exact_source_resources_and_full_pcm_regions() {
    use synth_project_v2::{
        assets::AssetEncoding,
        authoring::AllocationAuthority,
        graph::NodeDefinition,
        identity::{AllocationState, ProjectNamespace},
    };
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount, legacy_sample_assets::*,
            saved_modules::SavedModuleCount,
        },
        conversion::{
            catalogue::Catalogue, graph_parts::*, sample_library::*, sampler::*, source::*,
        },
    };
    let capture = capture_echoing();
    let catalogue = Catalogue::builtin().unwrap();
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([29; 16])));
    let library = convert_sample_library(
        capture.clone(),
        authority.begin(),
        authority.snapshot().namespace(),
        &catalogue,
        LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(1_000_000),
                    pcm: LegacyPcmBytes::new(2_000_000),
                },
                total_pcm: LegacyPcmBytes::new(4_000_000),
                samples: LibrarySampleCount::new(9),
            },
            metadata_rows: LegacyMetadataEntryCount::new(20),
        },
    )
    .unwrap();
    let resources = prepare_sampler_resources(
        library,
        SamplerResourceLimits {
            maps: SamplerMapCount::new(10),
            zones: SamplerZoneCount::new(9),
        },
    )
    .unwrap();
    assert_eq!(resources.sampling.samples().len(), 9);
    assert_eq!(resources.sampling.maps().len(), 10);
    let project: serde_json::Value =
        serde_json::from_str(capture.primary().value(&JsonPointer::root()).unwrap()).unwrap();
    let instruments = project["instruments"].as_array().unwrap();
    assert_eq!(instruments.len(), 9);
    let mut allocation = resources.allocation;
    let mut count = 0;
    for (index, instrument) in instruments.iter().enumerate() {
        let targets = InstrumentGraphTargets::new(
            allocation.allocate().unwrap(),
            allocation.allocate().unwrap(),
        )
        .unwrap();
        let scope = JsonPointer::parse(format!("/instruments/{index}/patch")).unwrap();
        let converted = convert_graph_parts_with_sampler_resources(
            scope.clone(),
            targets,
            &catalogue,
            allocation,
            GraphSourceLimits {
                modules: SavedModuleCount::new(64),
                connections: LegacyConnectionCount::new(256),
            },
            resources.bindings.clone(),
        )
        .unwrap();
        allocation = converted.allocation;
        let GraphConversionOutcome::Retained { parts, .. } = converted.outcome else {
            panic!("Echoing graph omitted")
        };
        assert!(parts.effects.nodes.is_empty());
        assert_eq!(parts.voice.nodes.len(), 2);
        assert_eq!(
            parts.voice.edges.len(),
            instrument["patch"]["connections"].as_array().unwrap().len()
        );
        for source in instrument["patch"]["modules"].as_array().unwrap() {
            let ModuleResolution::Retained(binding) = parts
                .bindings
                .resolve(capture.primary(), &scope, source["id"].as_str().unwrap())
                .unwrap()
            else {
                panic!("source node omitted")
            };
            let native = parts
                .voice
                .nodes
                .iter()
                .find(|n| n.id == binding.node())
                .unwrap();
            if source["type"] != "sampler" {
                continue;
            }
            let NodeDefinition::Sampler(sampler) = &native.definition else {
                panic!("wrong native kind")
            };
            count += 1;
            let source_id = SampleId::new(
                source["parameters"]["sample_select"]["sample_id"]
                    .as_u64()
                    .unwrap(),
            );
            let SamplerResourceResolution::Retained(resource) =
                resources.bindings.resolve(&capture, source_id).unwrap()
            else {
                panic!("resource omitted")
            };
            assert_eq!(sampler.map, resource.map());
            let map = resources
                .sampling
                .maps()
                .iter()
                .find(|m| m.id() == sampler.map)
                .unwrap();
            assert_eq!(map.zones().len(), 1);
            let zone = map.zones()[0];
            assert_eq!(Some(zone.sample()), resource.sample());
            let sample = resources
                .sampling
                .samples()
                .iter()
                .find(|s| s.id() == zone.sample())
                .unwrap();
            let pcm = resources
                .assets
                .get(sample.pcm(), AssetEncoding::PcmF32LeV1)
                .unwrap();
            assert_eq!(zone.settings().region().start().as_u64(), 0);
            assert_eq!(
                zone.settings().region().end().as_u64(),
                pcm.pcm_shape().unwrap().frames().as_u64()
            );
            assert_eq!(zone.settings().loop_region(), None);
        }
    }
    assert_eq!(count, 9);
}
