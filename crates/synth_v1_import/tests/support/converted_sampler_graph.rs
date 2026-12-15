use super::*;
use synth_core::ModuleParam;
use synth_core::{
    PolyModule,
    params::{EnvelopeParam, ModuleType, Param, SamplerParam},
};
use synth_v1_import::authoring::{
    copy::{
        legacy_modules::connections::{
            LegacyConnectionBytes, LegacyConnectionCount, LegacyConnectionLimits,
            SavedLegacyConnections,
        },
        legacy_sampler::{LegacySamplerBindingCount, LegacySamplerMapBinding},
    },
    saved_modules::{
        SavedModuleBytes, SavedModuleCount, SavedModuleLimits, SavedNativeModuleContext,
        SavedNativeModuleEffective, SavedNativeModules,
    },
    saved_parameters::{SavedParameterBytes, SavedParameterCount, SavedParameterLimits},
};
enum ModuleHost {
    Voice(Box<dyn PolyModule>),
    Effect(Box<dyn synth_core::AudioEffect>),
}
impl ModuleHost {
    fn descriptor(&self) -> synth_core::ModuleDescriptor {
        match self {
            Self::Voice(m) => m.descriptor(),
            Self::Effect(m) => m.descriptor(),
        }
    }
    fn get_params(&self) -> Vec<Param> {
        match self {
            Self::Voice(m) if m.module_type() == ModuleType::Mseg => {
                // V1 get_params omits dormant slots; query their stored values by address.
                m.descriptor()
                    .parameters
                    .iter()
                    .map(|field| {
                        let value = m.get_param(&field.id).unwrap();
                        field.id.with_f32(value)
                    })
                    .collect()
            }
            Self::Voice(m) => m.get_params(),
            Self::Effect(m) => m.get_params(),
        }
    }
    fn set_param(&mut self, value: Param) {
        match self {
            Self::Voice(m) => m.set_param(value),
            Self::Effect(m) => m.set_param(value),
        }
    }
}
fn host(kind: ModuleType) -> ModuleHost {
    match kind {
        ModuleType::Reverb => ModuleHost::Effect(Box::new(synth_modules::effects::Reverb::new())),
        ModuleType::Eq => ModuleHost::Effect(Box::new(synth_modules::effects::Eq::new())),
        ModuleType::Limiter => ModuleHost::Effect(Box::new(synth_modules::effects::Limiter::new())),
        ModuleType::Chorus => ModuleHost::Effect(Box::new(synth_modules::effects::Chorus::new())),
        ModuleType::Waveshaper => {
            ModuleHost::Effect(Box::new(synth_modules::effects::Waveshaper::new()))
        }
        ModuleType::Phaser => ModuleHost::Effect(Box::new(synth_modules::effects::Phaser::new())),
        ModuleType::Univibe => ModuleHost::Effect(Box::new(synth_modules::effects::Univibe::new())),
        ModuleType::Flanger => ModuleHost::Effect(Box::new(synth_modules::effects::Flanger::new())),
        ModuleType::EnsembleChorus => {
            ModuleHost::Effect(Box::new(synth_modules::effects::EnsembleChorus::new()))
        }
        ModuleType::TransientShaper => {
            ModuleHost::Effect(Box::new(synth_modules::effects::TransientShaper::new()))
        }
        ModuleType::CrossoverSplitter => {
            ModuleHost::Effect(Box::new(synth_modules::effects::CrossoverSplitter::new()))
        }
        ModuleType::FrequencyShifter => {
            ModuleHost::Effect(Box::new(synth_modules::effects::FrequencyShifter::new()))
        }
        ModuleType::ModalResonator => {
            ModuleHost::Effect(Box::new(synth_modules::effects::ModalResonator::new()))
        }
        ModuleType::BbdDelay => {
            ModuleHost::Effect(Box::new(synth_modules::effects::BbdDelay::new()))
        }
        ModuleType::ReverseGateReverb => {
            ModuleHost::Effect(Box::new(synth_modules::effects::ReverseGateReverb::new()))
        }
        ModuleType::GranularFx => {
            ModuleHost::Effect(Box::new(synth_modules::effects::GranularFx::new()))
        }
        ModuleType::ShimmerReverb => {
            ModuleHost::Effect(Box::new(synth_modules::effects::ShimmerReverb::new()))
        }
        ModuleType::Convolver => {
            ModuleHost::Effect(Box::new(synth_modules::effects::Convolver::new()))
        }
        ModuleType::PhaseVocoder => {
            ModuleHost::Effect(Box::new(synth_modules::effects::PhaseVocoder::new()))
        }
        ModuleType::SpectralBlur => {
            ModuleHost::Effect(Box::new(synth_modules::effects::SpectralBlur::new()))
        }
        ModuleType::Vocoder => ModuleHost::Effect(Box::new(synth_modules::effects::Vocoder::new())),
        ModuleType::MidSide => ModuleHost::Effect(Box::new(synth_modules::effects::MidSide::new())),
        ModuleType::TiltEq => ModuleHost::Effect(Box::new(synth_modules::effects::TiltEq::new())),
        ModuleType::Distortion => {
            ModuleHost::Effect(Box::new(synth_modules::effects::Distortion::new()))
        }
        ModuleType::Delay => ModuleHost::Effect(Box::new(synth_modules::effects::Delay::new())),
        ModuleType::Compressor => {
            ModuleHost::Effect(Box::new(synth_modules::effects::Compressor::new()))
        }
        _ => ModuleHost::Voice(match kind {
            ModuleType::Sampler => Box::new(synth_modules::Sampler::new()),
            ModuleType::Envelope => Box::new(synth_modules::Envelope::new()),
            ModuleType::SubOscillator => Box::new(synth_modules::SubOscillator::new()),
            ModuleType::AdditiveOsc => Box::new(synth_modules::AdditiveOsc::new()),
            ModuleType::AmFormant => Box::new(synth_modules::AmFormant::new()),
            ModuleType::Noise => Box::new(synth_modules::NoiseGenerator::new()),
            ModuleType::Mixer => Box::new(synth_modules::Mixer::new()),
            ModuleType::Mseg => Box::new(synth_modules::Mseg::new()),
            ModuleType::AudioInput => Box::new(synth_modules::AudioInput::new()),
            ModuleType::WavetableOsc => Box::new(synth_modules::WavetableOsc::new()),
            ModuleType::MechanicalNoise => Box::new(synth_modules::MechanicalNoise::new()),
            ModuleType::RingMod => Box::new(synth_modules::RingMod::new()),
            ModuleType::VectorMixer => Box::new(synth_modules::VectorMixer::new()),
            ModuleType::LadderFilter => Box::new(synth_modules::LadderFilter::new()),
            ModuleType::FormantFilter => Box::new(synth_modules::FormantFilter::new()),
            ModuleType::BodyResonance => Box::new(synth_modules::BodyResonance::new()),
            ModuleType::KineticModulator => Box::new(synth_modules::KineticModulator::new()),
            ModuleType::Fooglers => Box::new(synth_modules::Fooglers::new()),
            ModuleType::LaSynth => Box::new(synth_modules::LaSynth::new()),
            ModuleType::PadSynth => Box::new(synth_modules::PadSynth::new()),
            ModuleType::ChaoticOsc => Box::new(synth_modules::ChaoticOsc::new()),
            ModuleType::MathOscillator => Box::new(synth_modules::MathOscillator::new()),
            ModuleType::BeatDetector => Box::new(synth_modules::BeatDetector::new()),
            ModuleType::PitchTracker => Box::new(synth_modules::PitchTracker::new()),
            ModuleType::KeyboardPanner => Box::new(synth_modules::KeyboardPanner::new()),
            ModuleType::FractalOsc => Box::new(synth_modules::FractalOscillator::new()),
            ModuleType::Euclidean => Box::new(synth_modules::Euclidean::new()),
            ModuleType::RandomGates => Box::new(synth_modules::RandomGates::new()),
            ModuleType::TuringMachine => Box::new(synth_modules::TuringMachine::new()),
            ModuleType::GranularOsc => Box::new(synth_modules::GranularOsc::new()),
            ModuleType::VocalTract => Box::new(synth_modules::VocalTract::new()),
            ModuleType::SpatialPanner => Box::new(synth_modules::SpatialPanner::new()),
            ModuleType::Fof => Box::new(synth_modules::Fof::new()),
            ModuleType::VoiceSynth => Box::new(synth_modules::VoiceSynth::new()),
            ModuleType::SidOscillator => Box::new(synth_modules::SidOscillator::new()),
            ModuleType::EnvelopeFollower => Box::new(synth_modules::EnvelopeFollower::new()),
            ModuleType::DriftGenerator => Box::new(synth_modules::DriftGenerator::new()),
            ModuleType::Amplifier => Box::new(synth_modules::Amplifier::new()),
            ModuleType::Oscillator => Box::new(synth_modules::Oscillator::new()),
            ModuleType::Filter => Box::new(synth_modules::Filter::new()),
            ModuleType::Lfo => Box::new(synth_modules::Lfo::new()),
            ModuleType::ModMatrix => Box::new(synth_modules::ModMatrix::new()),
            ModuleType::StereoOutput => Box::new(synth_modules::StereoOutput::new()),
            _ => panic!("unsupported source fixture module"),
        }),
    }
}
fn convert(snapshot: &ProjectSnapshot, level: f32) -> ProjectSnapshot {
    convert_input(snapshot, level, None)
}
fn voice_text(source_id: u64, level: f32) -> (String, String) {
    let sampler = format!("{}-01", ModuleType::Sampler.prefix());
    let data=json!([
        {"id":sampler,"type":"sampler","position":{"x":17.0,"y":29.0},"description":"Converted sampler",
            "parameters":{"sample_select":{"sample_id":source_id},"level":level,"play_mode":"one_shot"}},
        {"id":"env-01","type":"envelope","position":{"x":30.0,"y":40.0},"description":"Converted envelope",
            "parameters":{"attack":0.0,"decay":0.0,"sustain":1.0,"release":0.0,"time_scale":1.0,
                "atk_curve":0.0,"dec_curve":0.0,"rel_curve":0.0,"vel_sens":0.0}},
        {"id":"amp-01","type":"amplifier","position":{"x":50.0,"y":60.0},"description":"Converted amp","parameters":{}}
    ]).to_string();
    (data, sampler)
}
fn saved_voice(graph: GraphId, source_id: u64, level: f32) -> (SavedNativeModules, String) {
    let (data, sampler) = voice_text(source_id, level);
    let source = SavedNativeModules::parse(
        graph,
        &data,
        SavedModuleLimits {
            bytes: SavedModuleBytes::new(65536),
            modules: SavedModuleCount::new(3),
            parameters: SavedParameterLimits {
                bytes: SavedParameterBytes::new(4096),
                entries: SavedParameterCount::new(16),
            },
        },
    )
    .unwrap();
    (source, sampler)
}
fn captured_library(
    snapshot: &ProjectSnapshot,
    scale: f32,
    source_id: u64,
) -> (
    synth_v1_import::authoring::legacy_sample_assets::LegacyBundleMetadata,
    synth_v1_import::authoring::legacy_sample_assets::LegacyWaveCapture,
) {
    use synth_project_v2::assets::AssetEncoding;
    use synth_v1_import::authoring::legacy_sample_assets::*;
    let asset = snapshot
        .assets()
        .get(
            snapshot.document().data().sampling.samples()[0].pcm(),
            AssetEncoding::PcmF32LeV1,
        )
        .unwrap();
    let mut bytes = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut bytes,
        hound::WavSpec {
            channels: 1,
            sample_rate: 44100,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for value in asset.bytes()[24..].as_chunks::<4>().0 {
        writer
            .write_sample(f32::from_le_bytes(*value) * scale)
            .unwrap();
    }
    writer.finalize().unwrap();
    let wave = LegacyWaveCapture::decode(
        LegacyWaveKey::parse(format!("samples/{source_id}.wav")).unwrap(),
        bytes.into_inner().into_boxed_slice(),
        LegacyWaveLimits {
            source: LegacyWaveBytes::new(65536),
            pcm: LegacyPcmBytes::new(65536),
        },
    )
    .unwrap();
    let metadata=json!({"samples":[{"id":source_id,"name":"Captured PCM source","sample_rate":44100,"channels":1,"frame_count":4096,"root_note":69,"crop":null,"loop_region":null}]}).to_string();
    let metadata = LegacyBundleMetadata::parse(
        &metadata,
        LegacyMetadataLimits {
            bytes: LegacyMetadataBytes::new(4096),
            entries: LegacyMetadataEntryCount::new(1),
        },
    )
    .unwrap();
    (metadata, wave)
}
fn module_contexts(
    plan: &synth_v1_import::authoring::copy::legacy_modules::LegacyModuleIdentityPlan,
) -> Vec<SavedNativeModuleContext> {
    module_contexts_from_bindings(plan.bindings())
}
fn module_contexts_from_bindings<'a>(
    bindings: impl Iterator<
        Item = &'a synth_v1_import::authoring::copy::legacy_modules::LegacyModuleBinding,
    >,
) -> Vec<SavedNativeModuleContext> {
    bindings
        .map(|binding| {
            let module = host(binding.address().kind());
            SavedNativeModuleContext {
                source: binding.source().clone(),
                node: binding.node(),
                kind: binding.address().kind(),
                constructor: module.get_params(),
                descriptor: module.descriptor(),
            }
        })
        .collect()
}
fn effective(
    contexts: &[SavedNativeModuleContext],
    level: f32,
    source_id: u64,
) -> Vec<SavedNativeModuleEffective> {
    contexts
        .iter()
        .map(|context| {
            let mut module = host(context.kind);
            match context.kind {
                ModuleType::Sampler => {
                    module.set_param(Param::sample_select(source_id));
                    module.set_param(Param::Sampler(SamplerParam::Level(synth_core::Gain::new(
                        level,
                    ))));
                    module.set_param(Param::Sampler(SamplerParam::PlayMode(
                        synth_core::SamplerPlayMode::OneShot,
                    )));
                }
                ModuleType::Envelope => {
                    for parameter in [
                        EnvelopeParam::Attack(synth_core::Seconds::ZERO),
                        EnvelopeParam::Decay(synth_core::Seconds::ZERO),
                        EnvelopeParam::Sustain(synth_core::NormalizedValue::MAX),
                        EnvelopeParam::Release(synth_core::Seconds::ZERO),
                        EnvelopeParam::TimeScale(synth_core::TimeScale::UNITY),
                        EnvelopeParam::AttackCurve(synth_core::BipolarValue::CENTER),
                        EnvelopeParam::DecayCurve(synth_core::BipolarValue::CENTER),
                        EnvelopeParam::ReleaseCurve(synth_core::BipolarValue::CENTER),
                        EnvelopeParam::VelocitySensitivity(synth_core::NormalizedValue::MIN),
                    ] {
                        module.set_param(Param::Envelope(parameter));
                    }
                }
                ModuleType::Amplifier => {}
                _ => unreachable!(),
            }
            SavedNativeModuleEffective {
                node: context.node,
                parameters: module.get_params(),
            }
        })
        .collect()
}
fn convert_input(
    snapshot: &ProjectSnapshot,
    level: f32,
    wave_scale: Option<f32>,
) -> ProjectSnapshot {
    let mut initial = snapshot.document().candidate();
    let mut scaffold = initial.editor.layouts[0].clone();
    scaffold.nodes.clear();
    scaffold.groups.clear();
    if wave_scale.is_some() {
        initial.instruments[0].patch.graph.nodes.clear();
        initial.instruments[0].patch.graph.edges.clear();
        initial.instruments[0].patch.graph.output = None;
        initial.editor.layouts.clear();
    }
    let source_id = if wave_scale.is_some() {
        u64::MAX - 1
    } else {
        u64::MAX
    };
    let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_with(initial, snapshot.assets().clone(), |bytes| {
            bytes.fill(211);
            Ok(())
        })
        .unwrap();
    let captured = owner.snapshot();
    let instance = &captured.document().data().instruments[0];
    let sample_map = &captured.document().data().sampling.maps()[0];
    let declarations = [LegacySamplerMapBinding {
        source: synth_core::SampleId::new(source_id),
        sample: Some(sample_map.zones()[0].sample()),
        map: sample_map.id(),
    }];
    let (source, sampler) = saved_voice(instance.patch.graph.id, source_id, level);
    let (library, standalone) = if let Some(scale) = wave_scale {
        use synth_v1_import::authoring::copy::legacy_modules::library::*;
        let (metadata, wave) = captured_library(snapshot, scale, source_id);
        (
            Some(
                owner
                    .plan_legacy_library_graph(
                        source,
                        metadata,
                        vec![wave],
                        LegacyLibraryLimits {
                            entries: LegacyLibraryEntries::new(1),
                            bytes: LegacyLibraryBytes::new(131072),
                        },
                    )
                    .unwrap(),
            ),
            None,
        )
    } else {
        (
            None,
            Some(owner.plan_legacy_module_identities(source).unwrap()),
        )
    };
    let plan = library.as_ref().map(synth_v1_import::authoring::copy::legacy_modules::library::LegacyLibraryGraphPlan::module_plan).or(standalone.as_ref()).unwrap();
    let contexts = module_contexts(plan);
    let cables = json!([
        {"from":[sampler,"out"],"to":["amp-1","in"]},
        {"from":["env-1","out"],"to":["amp-1","cv"]}
    ])
    .to_string();
    let connections = SavedLegacyConnections::parse(
        plan.graph(),
        &cables,
        LegacyConnectionLimits {
            bytes: LegacyConnectionBytes::new(4096),
            connections: LegacyConnectionCount::new(2),
        },
    )
    .unwrap();
    let effective = effective(&contexts, level, source_id);
    let prepared = if let Some(library) = &library {
        let prepared = library
            .prepare(&owner, &connections, &contexts, &effective, scaffold)
            .unwrap();
        assert_eq!(owner.snapshot().revision(), captured.revision());
        assert_eq!(
            owner.snapshot().document().data(),
            captured.document().data()
        );
        prepared.into_parts().0
    } else {
        let prepared = plan
            .prepare_bound_voice_graph(
                &connections,
                &contexts,
                &declarations,
                LegacySamplerBindingCount::new(1),
            )
            .unwrap();
        let admitted = prepared.admit(&effective).unwrap();
        admitted.check_source(plan).unwrap();
        admitted.check_destination(&owner).unwrap();
        let (graph, layouts, proof) = admitted.into_parts();
        let mut candidate = captured.document().candidate();
        candidate.allocation = proof.candidate_allocation().clone();
        candidate.instruments[0].patch.graph = graph;
        assert_eq!(candidate.editor.layouts.len(), 1);
        candidate.editor.layouts[0].nodes = layouts;
        proof.check_destination(&owner).unwrap();
        owner
            .prepare(
                captured.revision().expected(),
                candidate,
                captured.assets().clone(),
            )
            .unwrap()
    };
    let mut owner = owner;
    let publication = owner.commit(prepared).unwrap();
    let published = publication.snapshot();
    let text = serde_json::to_string(published.document()).unwrap();
    let restored = synth_project_v2::document::ProjectDocument::decode_json(
        &text,
        published.assets(),
        synth_project_v2::json::CanonicalJsonLimits {
            bytes: synth_project_v2::json::CanonicalJsonBytes::new(text.len()),
            depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    assert_eq!(restored.data(), published.document().data());
    published.clone()
}
#[test]
fn captured_instrument_creation_from_an_empty_root_drives_actual_common_core_audio() {
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            effects::{EmbeddedSettingsBytes, EmbeddedSettingsLimits, LegacyEffectOrderCount},
            library::{batch::*, instruments::*, *},
        },
        saved_metadata::{SavedMetadataBytes, SavedMetadataLimits, SavedMetadataTagCount},
    };
    let (data, assets) = fixture();
    let authored = capture(data, assets);
    let expected = render(&compile(&authored, MixPolicy::FloatHeadroom), 256);
    assert!(expected.iter().any(|s| *s != 0.0));
    let mut empty = authored.document().candidate();
    let mut scaffold = empty.editor.layouts[0].clone();
    scaffold.nodes.clear();
    scaffold.groups.clear();
    empty.instruments.clear();
    empty.editor.layouts.clear();
    empty.editor.focused_instrument = None;
    let Track::Instrument(track) = &mut empty.tracks[0] else {
        panic!("track")
    };
    track.instrument = None;
    let mut owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_with(empty, authored.assets().clone(), |b| {
            b.fill(239);
            Ok(())
        })
        .unwrap();
    let before = owner.snapshot();
    assert!(before.document().data().instruments.is_empty());
    let (metadata, wave) = captured_library(&authored, 0.5, 1);
    // The temporary graph selects a raw source fixture only; no native shell
    // or synthetic document owner is created to qualify imported identities.
    let (raw, sampler) = voice_text(1, 1.0);
    let modules: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let row = json!({"id":0,"name":"Created from captured source","channel":0,"volume":1.0,"pan":0.0,"muted":false,"solo":false,"max_voices":2,"stealing_strategy":"None","unison_detune":0.0,
        "patch":{"name":"Captured sampler","modules":modules,"connections":[{"from":[sampler,"out"],"to":["amp-1","in"]},{"from":["env-1","out"],"to":["amp-1","cv"]}]}});
    let source = SavedLegacyInstruments::parse(
        &json!([row]).to_string(),
        LegacyInstrumentSourceLimits {
            bytes: LegacyInstrumentBytes::new(65536),
            entries: LegacyInstrumentCount::new(1),
        },
    )
    .unwrap();
    let plan = owner
        .plan_legacy_instrument_import(
            source,
            LegacyInstrumentFocus::Source(synth_core::InstrumentId::FIRST),
            metadata,
            vec![wave],
            LegacyInstrumentImportLimits {
                metadata: SavedMetadataLimits {
                    bytes: SavedMetadataBytes::new(4096),
                    tags: SavedMetadataTagCount::new(16),
                },
                settings: EmbeddedSettingsLimits {
                    bytes: EmbeddedSettingsBytes::new(4096),
                    order: LegacyEffectOrderCount::new(0),
                },
                modules: SavedModuleLimits {
                    bytes: SavedModuleBytes::new(65536),
                    modules: SavedModuleCount::new(3),
                    parameters: SavedParameterLimits {
                        bytes: SavedParameterBytes::new(4096),
                        entries: SavedParameterCount::new(16),
                    },
                },
                connections: LegacyConnectionLimits {
                    bytes: LegacyConnectionBytes::new(4096),
                    connections: LegacyConnectionCount::new(2),
                },
                library: LegacyLibraryLimits {
                    entries: LegacyLibraryEntries::new(1),
                    bytes: LegacyLibraryBytes::new(131072),
                },
                graphs: LegacyGraphSetLimits {
                    graphs: LegacyGraphCount::new(2),
                    order: LegacyEffectOrderCount::new(0),
                },
            },
        )
        .unwrap();
    let binding = plan.bindings().next().unwrap();
    let inputs = plan
        .graphs()
        .map(|p| {
            assert!(p.destination().document().data().instruments.is_empty());
            let contexts = module_contexts(p);
            let mut layout = scaffold.clone();
            // Rebind the typed fixture through its serialized vocabulary so
            // this witness also compiles in isolated pending editor proposals.
            fn rebind(
                value: &mut serde_json::Value,
                old: &serde_json::Value,
                new: &serde_json::Value,
            ) {
                if value == old {
                    *value = new.clone();
                    return;
                }
                match value {
                    serde_json::Value::Object(map) => {
                        for value in map.values_mut() {
                            rebind(value, old, new);
                        }
                    }
                    serde_json::Value::Array(array) => {
                        for value in array {
                            rebind(value, old, new);
                        }
                    }
                    _ => {}
                }
            }
            let mut value = serde_json::to_value(&layout).unwrap();
            rebind(
                &mut value,
                &json!(authored.document().data().instruments[0].patch.graph.id),
                &json!(p.graph()),
            );
            layout = serde_json::from_value(value).unwrap();
            LegacyInstrumentGraphContext {
                graph: p.graph(),
                effective: effective(&contexts, 1.0, 1),
                contexts,
                layout,
            }
        })
        .collect();
    let prepared = plan.prepare(&owner, inputs).unwrap();
    assert_eq!(owner.snapshot().document().data(), before.document().data());
    let publication = owner.commit(prepared.into_parts().0).unwrap();
    let imported = publication.snapshot();
    assert_eq!(imported.document().data().instruments.len(), 1);
    // Track conversion is a separate open boundary. This explicit native
    // authoring edit selects the newly imported identity for the Core oracle.
    let mut selected = imported.document().candidate();
    let Track::Instrument(track) = &mut selected.tracks[0] else {
        panic!("track")
    };
    track.instrument = Some(binding.instance());
    let selected = capture(selected, imported.assets().clone());
    assert_eq!(
        render(&compile(&selected, MixPolicy::FloatHeadroom), 256),
        expected.iter().map(|s| s * 0.5).collect::<Vec<_>>()
    );
    assert!(
        owner.snapshot().document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .any(|n| matches!(n.definition, NodeDefinition::Sampler(_)))
    );
}
#[test]
fn captured_mixer_track_and_instrument_publish_together_and_drive_common_core_without_later_edits()
{
    use synth_v1_import::authoring::{
        copy::legacy_modules::{
            effects::{EmbeddedSettingsBytes, EmbeddedSettingsLimits, LegacyEffectOrderCount},
            library::{
                batch::*,
                instruments::{mixer::*, *},
                *,
            },
        },
        saved_metadata::{SavedMetadataBytes, SavedMetadataLimits, SavedMetadataTagCount},
    };
    let (data, assets) = fixture();
    let authored = capture(data, assets);
    let expected = render(&compile(&authored, MixPolicy::FloatHeadroom), 256);
    assert!(expected.iter().any(|s| *s != 0.0));
    let mut empty = authored.document().candidate();
    let mut scaffold = empty.editor.layouts[0].clone();
    scaffold.nodes.clear();
    scaffold.groups.clear();
    empty.instruments.clear();
    empty.editor.layouts.clear();
    empty.editor.focused_instrument = None;
    let Track::Instrument(track) = &mut empty.tracks[0] else {
        panic!("track")
    };
    track.instrument = None;
    let mut owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_with(empty, authored.assets().clone(), |b| {
            b.fill(241);
            Ok(())
        })
        .unwrap();
    let before = owner.snapshot();
    assert!(before.document().data().instruments.is_empty());
    let (metadata, wave) = captured_library(&authored, 0.5, 1);
    // The temporary graph selects a raw source fixture only; no native shell
    // or synthetic document owner is created to qualify imported identities.
    let (raw, sampler) = voice_text(1, 1.0);
    let modules: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let row = json!({"id":0,"name":"Created from captured source","channel":0,"volume":1.0,"pan":0.0,"muted":false,"solo":false,"max_voices":2,"stealing_strategy":"None","unison_detune":0.0,
        "patch":{"name":"Captured sampler","modules":modules,"connections":[{"from":[sampler,"out"],"to":["amp-1","in"]},{"from":["env-1","out"],"to":["amp-1","cv"]}]}});
    let source = SavedLegacyInstruments::parse(
        &json!([row]).to_string(),
        LegacyInstrumentSourceLimits {
            bytes: LegacyInstrumentBytes::new(65536),
            entries: LegacyInstrumentCount::new(1),
        },
    )
    .unwrap();
    let placed = before.document().data().placements[0].id();
    let Track::Instrument(reference_track) = &authored.document().data().tracks[0] else {
        panic!("reference track")
    };
    let mixer=SavedLegacyMixer::parse(&json!({"tracks":[{"id":0,"name":"Imported track","instrument":0,"volume":reference_track.mix.volume,"pan":reference_track.mix.pan,"mute":reference_track.mix.mute,"solo":false,"color":{"r":1,"g":2,"b":3},"mode":"Polyphonic"}],"global":{"master_volume":authored.document().data().master.volume,"glide_time":0.0}}).to_string(),LegacyMixerSourceLimits{bytes:LegacyMixerBytes::new(65536),tracks:LegacyTrackCount::new(1),returns:LegacyReturnCount::new(0),sends:LegacySendCount::new(0),return_effects:LegacyReturnEffectCount::new(0)}).unwrap();
    let plan = owner
        .plan_legacy_mixer_import(
            LegacyMixerImportRequest {
                instruments: source,
                focus: LegacyInstrumentFocus::Source(synth_core::InstrumentId::FIRST),
                mixer,
                placements: vec![LegacyMixerPlacementJoin {
                    placement: placed,
                    track: LegacyTrackKey::new(0),
                }],
                metadata,
                waves: vec![wave],
            },
            LegacyMixerImportLimits {
                instruments: LegacyInstrumentImportLimits {
                    metadata: SavedMetadataLimits {
                        bytes: SavedMetadataBytes::new(4096),
                        tags: SavedMetadataTagCount::new(16),
                    },
                    settings: EmbeddedSettingsLimits {
                        bytes: EmbeddedSettingsBytes::new(4096),
                        order: LegacyEffectOrderCount::new(0),
                    },
                    modules: SavedModuleLimits {
                        bytes: SavedModuleBytes::new(65536),
                        modules: SavedModuleCount::new(3),
                        parameters: SavedParameterLimits {
                            bytes: SavedParameterBytes::new(4096),
                            entries: SavedParameterCount::new(16),
                        },
                    },
                    connections: LegacyConnectionLimits {
                        bytes: LegacyConnectionBytes::new(4096),
                        connections: LegacyConnectionCount::new(2),
                    },
                    library: LegacyLibraryLimits {
                        entries: LegacyLibraryEntries::new(1),
                        bytes: LegacyLibraryBytes::new(131072),
                    },
                    graphs: LegacyGraphSetLimits {
                        graphs: LegacyGraphCount::new(3),
                        order: LegacyEffectOrderCount::new(0),
                    },
                },
                placements: LegacyPlacementJoinCount::new(1),
            },
        )
        .unwrap();
    let binding = plan.report().tracks()[0];
    let inputs = plan
        .graphs()
        .map(|p| {
            assert!(p.destination().document().data().instruments.is_empty());
            let contexts = module_contexts(p);
            let mut layout = scaffold.clone();
            // Rebind the typed fixture through its serialized vocabulary so
            // this witness also compiles in isolated pending editor proposals.
            fn rebind(
                value: &mut serde_json::Value,
                old: &serde_json::Value,
                new: &serde_json::Value,
            ) {
                if value == old {
                    *value = new.clone();
                    return;
                }
                match value {
                    serde_json::Value::Object(map) => {
                        for value in map.values_mut() {
                            rebind(value, old, new);
                        }
                    }
                    serde_json::Value::Array(array) => {
                        for value in array {
                            rebind(value, old, new);
                        }
                    }
                    _ => {}
                }
            }
            let mut value = serde_json::to_value(&layout).unwrap();
            rebind(
                &mut value,
                &json!(authored.document().data().instruments[0].patch.graph.id),
                &json!(p.graph()),
            );
            layout = serde_json::from_value(value).unwrap();
            LegacyInstrumentGraphContext {
                graph: p.graph(),
                effective: effective(&contexts, 1.0, 1),
                contexts,
                layout,
            }
        })
        .collect();
    let prepared = plan.prepare(&owner, inputs).unwrap();
    assert_eq!(owner.snapshot().document().data(), before.document().data());
    let publication = owner
        .commit(prepared.into_parts().0.into_parts().0)
        .unwrap();
    let imported = publication.snapshot();
    assert_eq!(imported.document().data().instruments.len(), 1);
    assert_eq!(
        imported.document().data().placements[0].track(),
        binding.track
    );
    assert!(imported.document().data().tracks.iter().any(|track|matches!(track,Track::Instrument(track) if track.id==binding.track && track.instrument==Some(binding.instrument))));
    assert_eq!(
        imported.revision().ordinal().as_u64(),
        before.revision().ordinal().as_u64() + 1
    );
    assert_eq!(
        render(&compile(imported, MixPolicy::FloatHeadroom), 256),
        expected.iter().map(|s| s * 0.5).collect::<Vec<_>>()
    );
    assert!(
        owner.snapshot().document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .any(|n| matches!(n.definition, NodeDefinition::Sampler(_)))
    );
}
#[test]
fn captured_song_clock_and_mixer_publish_once_and_immediately_drive_common_core_audio() {
    captured_song_and_source_timeline_drive_audio(CapturedSource::RetainedTimeline);
}
#[test]
fn captured_source_pattern_note_and_placement_publish_once_and_drive_core_without_native_scaffold()
{
    captured_song_and_source_timeline_drive_audio(CapturedSource::Timeline);
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum CapturedSource {
    RetainedTimeline,
    Timeline,
    Pool,
    Project,
    FreshProject,
}
impl CapturedSource {
    fn pooled(self) -> bool {
        matches!(self, Self::Pool | Self::Project | Self::FreshProject)
    }
}
#[test]
fn complete_project_file_ingress_publishes_once_and_drives_source_pool_audio() {
    captured_song_and_source_timeline_drive_audio(CapturedSource::Project);
}
#[test]
fn fresh_project_opening_drives_source_pool_audio_at_revision_zero_without_native_scaffold() {
    captured_song_and_source_timeline_drive_audio(CapturedSource::FreshProject);
}
#[test]
fn fresh_project_without_a_host_seed_stays_editable_but_source_compilation_refuses() {
    use synth_project_v2::{
        note_intervals::NoteIntervalError, note_shaping::NoteShapeError,
        note_transforms::ScriptedNoteTransformError, placement_source::PlacementSourceError,
    };
    let recipe = note_corpus::dsp_recipe(MidiNote::A4);
    let snapshot =
        try_captured_source(CapturedSource::FreshProject, Some(&recipe), None, None).unwrap();
    assert!(snapshot.document().data().seed.is_none());
    assert_eq!(snapshot.revision().ordinal().as_u64(), 0);
    let result = owned_patch::compile(
        &snapshot,
        &requests(&snapshot),
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    );
    assert!(matches!(
        result,
        Err(owned_patch::Fault::Source {
            source: PlacementSourceError::Intervals(NoteIntervalError::Shape(
                NoteShapeError::Transform(ScriptedNoteTransformError::MissingProjectSeed)
            )),
            ..
        })
    ));
    assert!(snapshot.document().data().seed.is_none());
}
#[test]
fn captured_pooled_pattern_and_note_script_publish_once_and_change_common_core_audio() {
    captured_song_and_source_timeline_drive_audio(CapturedSource::Pool);
}
fn captured_song_and_source_timeline_drive_audio(mode: CapturedSource) {
    let _capture = captured_source_with_recipe(mode, None);
}
use super::note_corpus;
pub(super) fn captured_source_with_recipe(
    mode: CapturedSource,
    recipe: Option<&note_corpus::Recipe>,
) -> ProjectSnapshot {
    try_captured_source_with_recipe(mode, recipe).unwrap()
}
pub(super) fn try_captured_source_with_recipe(
    mode: CapturedSource,
    recipe: Option<&note_corpus::Recipe>,
) -> Result<ProjectSnapshot, Box<dyn std::error::Error>> {
    try_captured_source(
        mode,
        recipe,
        None,
        Some(synth_project_v2::values::ProjectSeed::new(42)),
    )
}
#[derive(Clone)]
pub(super) struct DspSource {
    pub pitch: synth_core_v2::MidiNote,
    pub modules: serde_json::Value,
    pub connections: serde_json::Value,
    pub patch_settings: serde_json::Value,
    pub instrument_mix: serde_json::Value,
    pub global: serde_json::Value,
    pub effect_order_limit:
        synth_v1_import::authoring::copy::legacy_modules::effects::LegacyEffectOrderCount,
}
pub(super) fn captured_dsp_source(source: &DspSource) -> ProjectSnapshot {
    try_captured_dsp_source(source).unwrap()
}
pub(super) fn try_captured_dsp_source(
    source: &DspSource,
) -> Result<ProjectSnapshot, Box<dyn std::error::Error>> {
    let recipe = note_corpus::dsp_recipe(source.pitch);
    try_captured_source(CapturedSource::Project, Some(&recipe), Some(source), None)
}
pub(super) fn captured_fresh_dsp_source(source: &DspSource) -> ProjectSnapshot {
    let recipe = note_corpus::dsp_recipe(source.pitch);
    try_captured_source(
        CapturedSource::FreshProject,
        Some(&recipe),
        Some(source),
        Some(synth_project_v2::values::ProjectSeed::new(42)),
    )
    .unwrap()
}
fn load_module(kind: ModuleType, parameters: &serde_json::Value, global: bool) -> ModuleHost {
    let mut module = host(kind);
    let descriptor = module.descriptor();
    for (key, value) in parameters.as_object().unwrap() {
        let declaration = if global {
            descriptor.parameters.iter().find(|p| p.type_id == *key)
        } else {
            descriptor.find_parameter(key)
        };
        // Actual V1 global loading uses exact IDs and ignores other keys.
        // Patch loading likewise cannot send an undeclared parameter.
        let Some(declaration) = declaration else {
            continue;
        };
        if let Some(sample) = value.get("sample_id") {
            module.set_param(Param::sample_select(sample.as_u64().unwrap()));
            continue;
        }
        if let (Param::ModMatrix(parameter), Some(text)) = (declaration.id, value.as_str()) {
            use synth_core::params::ModMatrixParam;
            let parameter = match parameter {
                ModMatrixParam::SlotSource(slot, _) => Some(Param::ModMatrix(
                    ModMatrixParam::SlotSource(slot, synth_core::SrcAddr::parse(text)),
                )),
                ModMatrixParam::SlotDestination(slot, _) => Some(Param::ModMatrix(
                    ModMatrixParam::SlotDestination(slot, synth_core::DestAddr::parse(text)),
                )),
                _ => None,
            };
            if let Some(parameter) = parameter {
                module.set_param(parameter);
                continue;
            }
        }
        let scalar = if let Some(choice) = value.as_str() {
            let ordinal = declaration
                .choices
                .as_ref()
                .unwrap()
                .iter()
                .position(|c| c.id == choice)
                .unwrap_or(0);
            f32::from(u16::try_from(ordinal).unwrap())
        } else if let Some(flag) = value.as_bool() {
            f32::from(u8::from(flag))
        } else {
            serde_json::from_value::<f32>(value.clone()).unwrap()
        };
        assert!(scalar.is_finite());
        module.set_param(declaration.id.with_f32(scalar));
    }
    module
}
pub(super) fn loaded_voice(
    kind: ModuleType,
    parameters: &serde_json::Value,
) -> Box<dyn PolyModule> {
    match load_module(kind, parameters, false) {
        ModuleHost::Voice(voice) => voice,
        ModuleHost::Effect(_) => panic!("expected voice module"),
    }
}
pub(super) fn loaded_effect(
    raw: &serde_json::Value,
    global: bool,
) -> Box<dyn synth_core::AudioEffect> {
    let kind = serde_json::from_value(raw["type"].clone()).unwrap();
    match load_module(kind, &raw["parameters"], global) {
        ModuleHost::Effect(effect) => effect,
        _ => panic!("effect source required"),
    }
}
fn source_effective(
    contexts: &[SavedNativeModuleContext],
    source: &DspSource,
    global: bool,
) -> Vec<SavedNativeModuleEffective> {
    let modules = if global {
        source
            .global
            .get("master_effects")
            .and_then(serde_json::Value::as_array)
            .map_or(&[][..], Vec::as_slice)
    } else {
        source.modules.as_array().unwrap().as_slice()
    };
    contexts
        .iter()
        .map(|context| {
            let raw = modules
                .iter()
                .find(|raw| raw["id"].as_str() == Some(context.source.as_str()))
                .unwrap();
            let module = load_module(context.kind, &raw["parameters"], global);
            SavedNativeModuleEffective {
                node: context.node,
                parameters: module.get_params(),
            }
        })
        .collect()
}
fn try_captured_source(
    mode: CapturedSource,
    recipe: Option<&note_corpus::Recipe>,
    dsp: Option<&DspSource>,
    fresh_seed: Option<synth_project_v2::values::ProjectSeed>,
) -> Result<ProjectSnapshot, Box<dyn std::error::Error>> {
    use synth_v1_import::authoring::saved_legacy_project::*;
    let import_timeline = mode != CapturedSource::RetainedTimeline;
    use synth_v1_import::authoring::{saved_note_pool::*, saved_note_config::*};
    use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::*;
    use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::*;
    use synth_v1_import::authoring::{copy::legacy_modules::{
            effects::{EmbeddedSettingsBytes, EmbeddedSettingsLimits, LegacyEffectOrderCount},
            library::{
                batch::*,
                instruments::{
                    mixer::{song::*, *},
                    *,
                },
                *,
            },
        }, saved_metadata::{SavedMetadataBytes, SavedMetadataLimits, SavedMetadataTagCount}};
    let (mut data, mut assets) = fixture();
    if mode.pooled() {
        // A varying signal makes pitch differences audible before NoteOff;
        // the older flat-gain fixture cannot distinguish these programs.
        let waveform: Vec<_> = (0..4096)
            .map(|i| f32::from(u8::try_from(i % 32).unwrap()) / 32.0 - 0.5)
            .collect();
        let pcm = assets
            .insert(
                CanonicalAsset::from_pcm(
                    PcmShape::new(
                        SourceSampleRate::try_from(DeviceSampleRate::CD_QUALITY).unwrap(),
                        SourceChannelCount::try_from(1).unwrap(),
                        SourceFrameCount::try_from(4096).unwrap(),
                    ),
                    &waveform,
                )
                .unwrap(),
            )
            .unwrap();
        let sample = &data.sampling.samples()[0];
        let replacement = SampleAsset::new(
            sample.id(),
            sample.name().into(),
            sample.description().into(),
            pcm,
            sample.defaults(),
            sample.source().clone(),
        );
        data.sampling =
            SamplingData::new(vec![replacement], data.sampling.maps().to_vec()).unwrap();
    }
    if mode == CapturedSource::FreshProject {
        // The retained fixture deliberately uses one octave per keyboard
        // degree. V1 fresh opening instead supplies A4=440 12-TET. Use an
        // independent authored semitone-period scale for the reference only;
        // the opening implementation uses twelve degrees per octave.
        use synth_project_v2::tuning::{
            ReferenceFrequency, ScaleCents, ScaleDefinition, ScaleInterval, TuningDefinition,
        };
        let old = &data.tunings[0];
        data.tunings[0] = TuningDefinition::new(
            old.id(),
            "Independent V1 pitch control".into(),
            ScaleDefinition::new(
                ScaleInterval::Cents {
                    value: ScaleCents::try_from(synth_core_v2::Cents::new(100.0).unwrap()).unwrap(),
                },
                vec![ScaleInterval::Cents {
                    value: ScaleCents::try_from(synth_core_v2::Cents::ZERO).unwrap(),
                }],
            )
            .unwrap(),
            old.mapping().clone(),
            MidiNote::A4,
            ReferenceFrequency::try_from(synth_core_v2::Hertz::A4).unwrap(),
            None,
        )
        .unwrap();
    }
    data.transport.default_tempo = synth_project_v2::transport::TempoBpm::try_from(90.0).unwrap();
    data.transport.tempo_changes = vec![
        synth_project_v2::transport::TempoChange {
            at: SongTick::new(0),
            bpm: synth_project_v2::transport::TempoBpm::try_from(90.0).unwrap(),
            shape: synth_project_v2::transport::TempoShape::LinearPeriod,
        },
        synth_project_v2::transport::TempoChange {
            at: SongTick::new(1920),
            bpm: synth_project_v2::transport::TempoBpm::try_from(180.0).unwrap(),
            shape: synth_project_v2::transport::TempoShape::Step,
        },
    ];
    data.patterns[0].length = synth_project_v2::patterns::ClipLength::try_from(3840_u64).unwrap();
    data.patterns[0].notes[0].start = ClipTick::new(960);
    if mode.pooled() {
        // Imported note Script fixes pitch65, then the pooled D-only scale
        // selects62. The reference has that result without either graph.
        data.patterns[0].notes[0].pitch = MidiNote::new(62).unwrap();
    }
    let authored = capture(data, assets);
    let expected = render(&clock_program(&authored), 44100);
    assert!(expected.iter().any(|s| *s != 0.0));
    if mode.pooled() {
        for pitch in [69, 74, 65] {
            let mut control = authored.document().candidate();
            control.patterns[0].notes[0].pitch = MidiNote::new(pitch).unwrap();
            let control = capture(control, authored.assets().clone());
            assert!(
                render(&clock_program(&control), 44100) != expected,
                "pitch{pitch} must distinguish the programs"
            );
        }
    }
    let mut empty = authored.document().candidate();
    let mut scaffold = empty.editor.layouts[0].clone();
    scaffold.nodes.clear();
    scaffold.groups.clear();
    empty.instruments.clear();
    empty.editor.layouts.clear();
    empty.editor.focused_instrument = None;
    empty.transport.default_tempo = synth_project_v2::transport::TempoBpm::try_from(120.0).unwrap();
    empty.transport.tempo_changes.clear();
    empty.metadata.name = "Before clock import".into();
    let Track::Instrument(track) = &mut empty.tracks[0] else {
        panic!("track")
    };
    track.instrument = None;
    if import_timeline {
        empty.patterns.clear();
        empty.placements.clear();
        empty.tracks.clear();
        empty.editor.note_lanes.clear();
    }
    let mut owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_with(empty, authored.assets().clone(), |b| {
            b.fill(243);
            Ok(())
        })
        .unwrap();
    let before = owner.snapshot();
    assert!(before.document().data().instruments.is_empty());
    let (metadata, wave) = captured_library(&authored, 0.5, 1);
    // The temporary graph selects a raw source fixture only; no native shell
    // or synthetic document owner is created to qualify imported identities.
    let (raw, sampler) = voice_text(1, 1.0);
    let modules: serde_json::Value = serde_json::from_str(&raw).unwrap();
    let mut row = json!({"id":0,"name":"Created from captured source","channel":0,"volume":1.0,"pan":0.0,"muted":false,"solo":false,"max_voices":2,"stealing_strategy":"None","unison_detune":0.0,
        "patch":{"name":"Captured sampler","modules":modules,"connections":[{"from":[sampler,"out"],"to":["amp-1","in"]},{"from":["env-1","out"],"to":["amp-1","cv"]}]}});
    if let Some(recipe) = recipe {
        row["max_voices"] = json!(recipe.voices().as_u32());
    }
    if let Some(dsp) = dsp {
        row["patch"]["modules"] = dsp.modules.clone();
        row["patch"]["connections"] = dsp.connections.clone();
        row["patch"]["settings"] = dsp.patch_settings.clone();
        for (key, value) in dsp.instrument_mix.as_object().unwrap() {
            row[key] = value.clone();
        }
    }
    let source = SavedLegacyInstruments::parse(
        &json!([row]).to_string(),
        LegacyInstrumentSourceLimits {
            bytes: LegacyInstrumentBytes::new(65536),
            entries: LegacyInstrumentCount::new(1),
        },
    )
    .unwrap();
    let placed = before.document().data().placements.first().map(|p| p.id());
    let Track::Instrument(reference_track) = &authored.document().data().tracks[0] else {
        panic!("reference track")
    };
    let mut mixer_value = json!({"tracks":[{"id":0,"name":"Imported track","instrument":0,"volume":reference_track.mix.volume,"pan":reference_track.mix.pan,"mute":reference_track.mix.mute,"solo":false,"color":{"r":1,"g":2,"b":3},"mode":"Polyphonic"}],"global":{"master_volume":authored.document().data().master.volume,"glide_time":0.0}});
    if let Some(dsp) = dsp {
        for (key, value) in dsp.global.as_object().unwrap() {
            mixer_value["global"][key] = value.clone();
        }
    }
    let mixer = SavedLegacyMixer::parse(
        &mixer_value.to_string(),
        LegacyMixerSourceLimits {
            bytes: LegacyMixerBytes::new(65536),
            tracks: LegacyTrackCount::new(1),
            returns: LegacyReturnCount::new(0),
            sends: LegacySendCount::new(0),
            return_effects: LegacyReturnEffectCount::new(0),
        },
    )
    .unwrap();
    let mut song_value = json!({"name":"Imported clock song","author":"Independent free author","project_author":{"name":"Separate project credit"},"default_tempo":90.0,"default_time_signature":{"numerator":4,"denominator":4},"tempo_changes":[{"tick":0,"bpm":90.0,"ramp":true},{"tick":1920,"bpm":180.0}],"time_signature_changes":[],"row_resolution":{"rows":128,"ticks_per_row":120},"sections":[{"id":0,"name":"Imported section","kind":"intro","start":0,"length":1920,"color":{"red":13,"green":17,"blue":19}}]});
    if recipe.is_some() {
        song_value["default_tempo"] = json!(120.0);
        song_value["tempo_changes"] = json!([]);
    }
    let song = SavedLegacySong::parse(
        &song_value.to_string(),
        LegacySongSourceLimits {
            bytes: LegacySongBytes::new(65536),
            tempo_changes: LegacyTempoChangeCount::new(2),
            meter_changes: LegacyMeterChangeCount::new(0),
            sections: LegacySectionCount::new(1),
        },
    )
    .unwrap();
    let request = LegacySongImportRequest {
        mixer: LegacyMixerImportRequest {
            instruments: source,
            focus: LegacyInstrumentFocus::Source(synth_core::InstrumentId::FIRST),
            mixer,
            placements: placed
                .into_iter()
                .map(|placement| LegacyMixerPlacementJoin {
                    placement,
                    track: LegacyTrackKey::new(0),
                })
                .collect(),
            metadata,
            waves: vec![wave],
        },
        song,
        tempo: LegacySongTempoInterpretation::UseAcceptedPeriodLaw,
    };
    let import_limits = LegacyMixerImportLimits {
        instruments: LegacyInstrumentImportLimits {
            metadata: SavedMetadataLimits {
                bytes: SavedMetadataBytes::new(4096),
                tags: SavedMetadataTagCount::new(16),
            },
            settings: EmbeddedSettingsLimits {
                bytes: EmbeddedSettingsBytes::new(4096),
                order: dsp.map_or(LegacyEffectOrderCount::new(0), |dsp| dsp.effect_order_limit),
            },
            modules: SavedModuleLimits {
                bytes: SavedModuleBytes::new(65536),
                modules: SavedModuleCount::new(dsp.map_or(3, |dsp| {
                    dsp.modules
                        .as_array()
                        .unwrap()
                        .len()
                        .max(dsp.global["master_effects"].as_array().map_or(0, Vec::len))
                })),
                parameters: SavedParameterLimits {
                    bytes: SavedParameterBytes::new(4096),
                    entries: SavedParameterCount::new(16),
                },
            },
            connections: LegacyConnectionLimits {
                bytes: LegacyConnectionBytes::new(4096),
                connections: LegacyConnectionCount::new(
                    dsp.map_or(2, |dsp| dsp.connections.as_array().unwrap().len()),
                ),
            },
            library: LegacyLibraryLimits {
                entries: LegacyLibraryEntries::new(1),
                bytes: LegacyLibraryBytes::new(131072),
            },
            graphs: LegacyGraphSetLimits {
                graphs: LegacyGraphCount::new(3),
                order: dsp.map_or(LegacyEffectOrderCount::new(0), |dsp| dsp.effect_order_limit),
            },
        },
        placements: LegacyPlacementJoinCount::new(if recipe.is_some() { 2 } else { 1 }),
    };
    let (timeline_plan, song_plan, pool_plan, project_plan) = if import_timeline {
        let synth_project_v2::timeline::Placement::Pattern(reference_placement) =
            &authored.document().data().placements[0]
        else {
            panic!("reference pattern placement")
        };
        let loop_mode = match reference_placement.loop_mode {
            synth_project_v2::timeline::LoopMode::Clip => "clip",
            synth_project_v2::timeline::LoopMode::Repeat => "repeat",
        };
        let mut raw = json!({"patterns":[{"id":0,"name":"Actual source notes","description":"No retained native pattern scaffold","length":3840,"notes":[{"id":0,"start":960,"duration":8,"pitch":69,"velocity":1.0,"track":65535,"lane":255}],"automation":[],"next_note_id":1}],"arrangement":[{"pattern_id":0,"track_id":0,"start":reference_placement.start,"transpose":reference_placement.transpose,"gain":reference_placement.gain,"length_override":reference_placement.length_override,"loop_mode":loop_mode}]});
        if mode.pooled() {
            raw["patterns"][0]["note_graph"] = json!(0);
            raw["patterns"][0]["notes"][0]["note_graph"] = json!(1);
        }
        if let Some(recipe) = recipe {
            recipe.timeline(&mut raw);
        }
        let timeline_limits = LegacyTimelineSourceLimits {
            bytes: LegacyTimelineBytes::new(65536),
            patterns: LegacyPatternCount::new(1),
            notes: recipe.map_or(LegacyNoteCount::new(1), note_corpus::Recipe::notes_capacity),
            notes_per_pattern: recipe
                .map_or(LegacyNoteCount::new(1), note_corpus::Recipe::notes_capacity),
            placements: LegacyArrangementCount::new(if recipe.is_some() { 2 } else { 1 }),
        };
        let timeline = (!matches!(mode, CapturedSource::Project | CapturedSource::FreshProject))
            .then(|| SavedLegacyTimeline::parse(&raw.to_string(), timeline_limits))
            .transpose()?;
        if mode.pooled() {
            let config = LegacyNoteConfigLimits {
                bytes: LegacyNoteConfigBytes::new(65536),
                step_levels: LegacyNoteConfigEntries::new(64),
                custom_offsets: LegacyNoteConfigEntries::new(16),
            };
            let raw_pool = recipe.map_or_else(|| json!([{"id":0,"name":"Pattern D-only","nodes":{"0":{"Processor":{"ScaleQuantize":{"root":2,"mask":1}}}},"node_positions":{"0":{"x":7.0,"y":13.0}}},{"id":1,"name":"Per-note pitch","nodes":{"0":{"NoteScriptTransform":{"source":"out.pitch = 65"}}}}]), note_corpus::Recipe::pool);
            let pool_limits = recipe.map_or(
                LegacyNotePoolLimits {
                    bytes: LegacyNotePoolBytes::new(65536),
                    graphs: LegacyNotePoolGraphCount::new(2),
                    nodes: LegacyNotePoolNodeCount::new(2),
                    nodes_per_graph: LegacyNotePoolNodeCount::new(1),
                    edges: LegacyNotePoolEdgeCount::new(0),
                    edges_per_graph: LegacyNotePoolEdgeCount::new(0),
                    configuration: config,
                },
                |recipe| recipe.pool_limits(config),
            );
            let pool = (!matches!(mode, CapturedSource::Project | CapturedSource::FreshProject))
                .then(|| SavedLegacyNotePool::parse(&raw_pool.to_string(), pool_limits))
                .transpose()?;
            let join_limits = LegacyNotePoolJoinLimits {
                mixer: import_limits,
                graph: limits().source.graph,
                script_source_work: NoteTransformWork::new(65536),
                racks: LegacyRetiredRackLimits {
                    stages: recipe.map_or(
                        LegacyRetiredStageCount::new(0),
                        note_corpus::Recipe::rack_capacity,
                    ),
                    stages_per_pattern: recipe.map_or(
                        LegacyRetiredStageCount::new(0),
                        note_corpus::Recipe::rack_capacity,
                    ),
                    configuration: config,
                },
            };
            if matches!(mode, CapturedSource::Project | CapturedSource::FreshProject) {
                let mut song: serde_json::Value = serde_json::from_str(request.song.raw()).unwrap();
                let author = song
                    .as_object_mut()
                    .unwrap()
                    .remove("project_author")
                    .unwrap();
                let mixer: serde_json::Value =
                    serde_json::from_str(request.mixer.mixer.raw()).unwrap();
                for key in ["tracks", "return_busses"] {
                    song[key] = mixer.get(key).cloned().unwrap_or(json!([]));
                }
                song["patterns"] = raw["patterns"].clone();
                song["arrangement"] = raw["arrangement"].clone();
                song["note_graphs"] = raw_pool;
                song["mod_graphs"] = json!([]);
                for (key, value) in [
                    ("next_pattern_id", 1),
                    ("next_track_id", 1),
                    ("next_section_id", 1),
                    ("next_return_bus_id", 0),
                    ("next_note_graph_id", 2),
                    ("next_mod_graph_id", 0),
                ] {
                    song[key] = json!(value);
                }
                let instruments: Vec<serde_json::Value> = request
                    .mixer
                    .instruments
                    .entries()
                    .iter()
                    .map(|i| serde_json::from_str(i.raw()).unwrap())
                    .collect();
                let root = json!({"file_type":"project","version":"1.1","instruments":instruments,"active_instrument_id":0,"author":author,"song":song,"global":mixer["global"]});
                let project = SavedLegacyProject::parse(
                    &root.to_string(),
                    LegacyProjectSourceLimits {
                        bytes: LegacyProjectBytes::new(65536),
                        instruments: LegacyInstrumentSourceLimits {
                            bytes: LegacyInstrumentBytes::new(65536),
                            entries: LegacyInstrumentCount::new(1),
                        },
                        mixer: LegacyMixerSourceLimits {
                            bytes: LegacyMixerBytes::new(65536),
                            tracks: LegacyTrackCount::new(1),
                            returns: LegacyReturnCount::new(0),
                            sends: LegacySendCount::new(0),
                            return_effects: LegacyReturnEffectCount::new(0),
                        },
                        song: LegacySongSourceLimits {
                            bytes: LegacySongBytes::new(65536),
                            tempo_changes: LegacyTempoChangeCount::new(2),
                            meter_changes: LegacyMeterChangeCount::new(0),
                            sections: LegacySectionCount::new(1),
                        },
                        timeline: timeline_limits,
                        note_pool: pool_limits,
                    },
                )
                .inspect_err(|_| {
                    assert_eq!(owner.snapshot().document().data(), before.document().data());
                    assert_eq!(owner.snapshot().revision(), before.revision());
                })?;
                if mode == CapturedSource::FreshProject {
                    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
                    let (fresh, receipt) = registry.open_legacy_project_with(
                        LegacyProjectImportRequest {
                            project,
                            metadata: request.mixer.metadata,
                            waves: request.mixer.waves,
                            focus: LegacyProjectFocusInterpretation::ExactReference,
                            tempo: request.tempo,
                        },
                        LegacyProjectOpenOptions {
                            // V1 has no seed. This explicit host choice admits
                            // native logical draws; it is not V1 random parity.
                            seed: fresh_seed,
                            excluded_namespaces: &[before.document().data().allocation.namespace()],
                        },
                        join_limits,
                        |report| {
                            let inputs = report
                                .graphs()
                                .iter()
                                .map(|graph| {
                                    let contexts =
                                        module_contexts_from_bindings(graph.bindings().iter());
                                    let instrument_graph =
                                        report.instruments().instruments().iter().any(
                                            |instrument| {
                                                let binding = instrument.binding();
                                                binding.voice() == graph.graph()
                                                    || binding.effects() == graph.graph()
                                            },
                                        );
                                    let mut layout = scaffold.clone();
                                    layout.scope =
                                        synth_project_v2::editor::EditorLayoutScope::Graph {
                                            graph: graph.graph(),
                                        };
                                    LegacyInstrumentGraphContext {
                                        graph: graph.graph(),
                                        effective: dsp.map_or_else(
                                            || effective(&contexts, 1.0, 1),
                                            |source| {
                                                source_effective(
                                                    &contexts,
                                                    source,
                                                    !instrument_graph,
                                                )
                                            },
                                        ),
                                        contexts,
                                        layout,
                                    }
                                })
                                .collect();
                            Ok::<_, std::convert::Infallible>(inputs)
                        },
                        |bytes| {
                            bytes.fill(223);
                            Ok(())
                        },
                        |bytes| {
                            bytes.fill(224);
                            Ok(())
                        },
                    )?;
                    let imported = fresh.snapshot();
                    let data = imported.document().data();
                    assert_eq!(registry.registered_count().get(), 1);
                    assert_eq!(imported.revision().ordinal().as_u64(), 0);
                    assert_ne!(imported.revision().instance(), before.revision().instance());
                    assert_ne!(
                        data.allocation.namespace(),
                        before.document().data().allocation.namespace()
                    );
                    assert_eq!(owner.snapshot().document().data(), before.document().data());
                    assert!(owner.is_current(&before));
                    assert_eq!(receipt.source().cursors().len(), 6);
                    assert_eq!(receipt.allocation(), &data.allocation);
                    check_project_pool(data, receipt.pool().pool(), recipe);
                    assert_eq!(data.instruments.len(), 1);
                    assert_eq!(data.metadata.name, "Imported clock song");
                    assert_eq!(data.transport.sections.len(), 1);
                    assert_eq!(
                        data.transport.default_tempo.as_f64(),
                        if recipe.is_some() { 120.0 } else { 90.0 }
                    );
                    let song = receipt.pool().timeline().song();
                    assert_eq!(
                        song.song().changed_tempo_laws().len(),
                        usize::from(recipe.is_none())
                    );
                    let track = song.mixer().tracks()[0];
                    assert_eq!(data.placements[0].track(), track.track);
                    assert!(data.tracks.iter().any(|t| matches!(t, Track::Instrument(t) if t.id == track.track && t.instrument == Some(track.instrument))));
                    for graph in song.graphs() {
                        let vowel_cv_targets: std::collections::BTreeSet<NodeId> =
                            match graph.topology() {
                                synth_v1_import::authoring::saved_legacy_project::LegacyOpenGraphTopologyReport::Voice(voice) => {
                                    voice
                                        .edges()
                                        .iter()
                                        .filter(|edge| edge.to.port.as_str() == "vowel_cv")
                                        .map(|edge| edge.to.node)
                                        .collect()
                                }
                                synth_v1_import::authoring::saved_legacy_project::LegacyOpenGraphTopologyReport::Effects(_) => {
                                    std::collections::BTreeSet::new()
                                }
                            };
                        for module in graph.modules() {
                            let diffs: Vec<_> = module.dsp_playback_differences().collect();
                            if module.kind() == ModuleType::VoiceSynth {
                                assert_eq!(
                                    diffs.contains(&synth_v1_import::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::VoiceSynthMidQuantumBlockNorm),
                                    vowel_cv_targets.contains(&module.node()),
                                    "VoiceSynth legacy-open receipt must reflect connected vowel_cv"
                                );
                            }
                            if matches!(module.definition(), NodeDefinition::Lfo(_)) {
                                assert!(
                                    !diffs.contains(&synth_v1_import::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::LfoTempoSyncExternalRetrigger),
                                    "voice-scoped LFOs in instrument patches must not claim global transport-origin retrigger difference"
                                );
                            }
                            if module.kind() == ModuleType::Reverb {
                                assert!(
                                    diffs.contains(&synth_v1_import::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::ReverbSampleRateScaledDamping),
                                    "Reverb legacy-open receipt must report sample-rate scaled damping"
                                );
                            }
                        }
                    }
                    return if recipe.is_some() {
                        Ok(imported)
                    } else {
                        finish_captured_source(&imported, &expected)
                    };
                }
                (
                    None,
                    None,
                    None,
                    Some(
                        owner
                            .plan_legacy_project_import(
                                LegacyProjectImportRequest {
                                    project,
                                    metadata: request.mixer.metadata,
                                    waves: request.mixer.waves,
                                    focus: LegacyProjectFocusInterpretation::ExactReference,
                                    tempo: request.tempo,
                                },
                                join_limits,
                            )
                            .inspect_err(|_| {
                                assert_eq!(
                                    owner.snapshot().document().data(),
                                    before.document().data()
                                );
                                assert_eq!(owner.snapshot().revision(), before.revision());
                            })?,
                    ),
                )
            } else {
                (
                    None,
                    None,
                    Some(owner.plan_legacy_note_pool_import(
                        LegacyNotePoolImportRequest {
                            timeline: LegacyTimelineImportRequest {
                                song: request,
                                timeline: timeline.unwrap(),
                            },
                            pool: pool.unwrap(),
                        },
                        join_limits,
                    )?),
                    None,
                )
            }
        } else {
            (
                Some(owner.plan_legacy_timeline_import(
                    LegacyTimelineImportRequest {
                        song: request,
                        timeline: timeline.unwrap(),
                    },
                    import_limits,
                )?),
                None,
                None,
                None,
            )
        }
    } else {
        (
            None,
            Some(
                owner
                    .plan_legacy_song_import(request, import_limits)
                    .unwrap(),
            ),
            None,
            None,
        )
    };
    let song_only = timeline_plan
        .as_ref()
        .map(LegacyTimelineImportPlan::song)
        .or(song_plan.as_ref());
    let mixer_report = project_plan
        .as_ref()
        .map(LegacyProjectImportPlan::mixer)
        .or_else(|| pool_plan.as_ref().map(LegacyNotePoolImportPlan::mixer))
        .or_else(|| song_only.map(|p| p.mixer().report()))
        .unwrap();
    let song_report = project_plan
        .as_ref()
        .map(LegacyProjectImportPlan::song)
        .or_else(|| pool_plan.as_ref().map(LegacyNotePoolImportPlan::song))
        .or_else(|| song_only.map(LegacySongImportPlan::report))
        .unwrap();
    let binding = mixer_report.tracks()[0];
    let graph_plans: Vec<_> = if let Some(p) = &project_plan {
        p.graphs().collect()
    } else if let Some(p) = &pool_plan {
        p.graphs().collect()
    } else {
        song_only.unwrap().graphs().collect()
    };
    let inputs = graph_plans
        .into_iter()
        .map(|p| {
            assert!(p.destination().document().data().instruments.is_empty());
            let contexts = module_contexts(p);
            let mut layout = scaffold.clone();
            // Rebind the typed fixture through its serialized vocabulary so
            // this witness also compiles in isolated pending editor proposals.
            fn rebind(
                value: &mut serde_json::Value,
                old: &serde_json::Value,
                new: &serde_json::Value,
            ) {
                if value == old {
                    *value = new.clone();
                    return;
                }
                match value {
                    serde_json::Value::Object(map) => {
                        for value in map.values_mut() {
                            rebind(value, old, new);
                        }
                    }
                    serde_json::Value::Array(array) => {
                        for value in array {
                            rebind(value, old, new);
                        }
                    }
                    _ => {}
                }
            }
            let mut value = serde_json::to_value(&layout).unwrap();
            rebind(
                &mut value,
                &json!(authored.document().data().instruments[0].patch.graph.id),
                &json!(p.graph()),
            );
            layout = serde_json::from_value(value).unwrap();
            LegacyInstrumentGraphContext {
                graph: p.graph(),
                effective: dsp.map_or_else(
                    || effective(&contexts, 1.0, 1),
                    |source| {
                        source_effective(
                            &contexts,
                            source,
                            p.graph() == before.document().data().master.effects.id,
                        )
                    },
                ),
                contexts,
                layout,
            }
        })
        .collect();
    let prepared = if let Some(plan) = &project_plan {
        assert!(before.document().data().patterns.is_empty());
        assert!(before.document().data().placements.is_empty());
        assert!(before.document().data().note_graphs.is_empty());
        let prepared = plan.prepare(&owner, inputs).inspect_err(|_| {
            assert_eq!(owner.snapshot().document().data(), before.document().data());
            assert_eq!(owner.snapshot().revision(), before.revision());
        })?;
        let (snapshot, receipt) = prepared.into_parts();
        assert_eq!(receipt.source().cursors().len(), 6);
        check_project_pool(snapshot.candidate().data(), receipt.pool().pool(), recipe);
        snapshot
    } else if let Some(plan) = &pool_plan {
        assert!(before.document().data().patterns.is_empty());
        assert!(before.document().data().placements.is_empty());
        assert!(before.document().data().note_graphs.is_empty());
        let prepared = plan.prepare(&owner, inputs)?;
        assert_eq!(prepared.report().graphs().len(), 2);
        assert!(prepared.inactive_scripts().is_empty());
        prepared.into_parts().0
    } else if let Some(plan) = &timeline_plan {
        assert!(before.document().data().patterns.is_empty());
        assert!(before.document().data().placements.is_empty());
        let prepared = plan.prepare(&owner, inputs)?;
        assert_eq!(prepared.report().notes().len(), 1);
        assert_eq!(prepared.report().placements().len(), 1);
        prepared.into_parts().0
    } else {
        song_only.unwrap().prepare(&owner, inputs)?.into_parts().0
    };
    assert_eq!(owner.snapshot().document().data(), before.document().data());
    assert_eq!(
        prepared.candidate().data().transport.default_tempo.as_f64(),
        if recipe.is_some() { 120.0 } else { 90.0 }
    );
    assert_eq!(
        prepared.candidate().data().metadata.name,
        "Imported clock song"
    );
    assert_eq!(prepared.candidate().data().transport.sections.len(), 1);
    assert_eq!(
        song_report.timing(),
        if recipe.is_some() {
            LegacySongTimingDisposition::StepOrTrailingRamp
        } else {
            LegacySongTimingDisposition::AcceptedPeriodLaw
        }
    );
    assert_eq!(
        song_report.changed_tempo_laws().len(),
        usize::from(recipe.is_none())
    );
    let publication = owner.commit(prepared)?;
    let imported = publication.snapshot();
    assert_eq!(imported.document().data().instruments.len(), 1);
    assert_eq!(
        imported.document().data().placements[0].track(),
        binding.track
    );
    assert!(imported.document().data().tracks.iter().any(|track|matches!(track,Track::Instrument(track) if track.id==binding.track && track.instrument==Some(binding.instrument))));
    assert_eq!(
        imported.revision().ordinal().as_u64(),
        before.revision().ordinal().as_u64() + 1
    );
    if recipe.is_some() {
        return Ok(imported.clone());
    }
    finish_captured_source(imported, &expected)
}
fn clock_program(snapshot: &ProjectSnapshot) -> owned_patch::NativeProgram {
    let requests = requests(snapshot)
        .into_iter()
        .map(|request| {
            PlacementSourceRequest::new(
                request.placement(),
                request.placement_pass(),
                request.transport_pass(),
                SongTick::new(4000),
            )
        })
        .collect::<Vec<_>>();
    owned_patch::compile(
        snapshot,
        &requests,
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap()
}
fn check_project_pool(
    data: &ProjectCandidate,
    pool: &synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyNotePoolJoinReport,
    recipe: Option<&note_corpus::Recipe>,
) {
    assert_eq!(pool.graphs().len(), 2);
    let racks = pool.racks();
    assert_eq!(
        racks.len(),
        usize::from(recipe.is_some_and(note_corpus::Recipe::has_rack))
    );
    if let Some(rack) = racks.first() {
        use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredRackDisposition;
        assert_eq!(
            matches!(
                rack.disposition,
                LegacyRetiredRackDisposition::ShadowedByPool { .. }
            ),
            recipe.unwrap().shadowed_rack()
        );
        assert_eq!(
            rack.stages().len(),
            recipe.unwrap().rack_stage_count().get()
        );
        let graph = data
            .note_graphs
            .iter()
            .find(|graph| graph.id == rack.graph)
            .unwrap();
        assert_eq!(graph.nodes.len(), rack.stages().len());
        let expected = graph
            .nodes
            .iter()
            .map(|node| node.id)
            .collect::<std::collections::BTreeSet<_>>();
        let mapped = rack
            .stages()
            .iter()
            .enumerate()
            .map(|(index, stage)| {
                assert_eq!(stage.source_index.get(), index);
                stage.node
            })
            .collect::<std::collections::BTreeSet<_>>();
        assert_eq!(mapped, expected);
        match rack.disposition {
            LegacyRetiredRackDisposition::Active => {
                assert_eq!(data.patterns[0].note_graph, Some(rack.graph))
            }
            LegacyRetiredRackDisposition::ShadowedByPool { graph } => {
                assert_ne!(graph, rack.graph);
                assert_eq!(data.patterns[0].note_graph, Some(graph));
            }
        }
    }
}
fn finish_captured_source(
    imported: &ProjectSnapshot,
    expected: &[f32],
) -> Result<ProjectSnapshot, Box<dyn std::error::Error>> {
    // This named development consumer owns the Core comparison. The V1 /
    // Project application oracle remains independent of the experimental crate.
    let clock = imported
        .document()
        .prepare_project_note_clock(NoteClockSegmentCount::new(64))
        .unwrap();
    let core = synth_engine_v2::tempo::TempoMap::new(
        synth_engine_v2::tempo::Bpm::new(90.0).unwrap(),
        &[
            synth_engine_v2::tempo::TempoChange::ramp(
                synth_engine_v2::tempo::MusicalTick::new(0),
                synth_engine_v2::tempo::Bpm::new(90.0).unwrap(),
            ),
            synth_engine_v2::tempo::TempoChange::step(
                synth_engine_v2::tempo::MusicalTick::new(1920),
                synth_engine_v2::tempo::Bpm::new(180.0).unwrap(),
            ),
        ],
        SampleRate::new(48000.0).unwrap(),
    )
    .unwrap();
    for tick in [1_u64, 17, 511, 959, 960, 1001, 1919, 1920, 4000] {
        let point = synth_project_v2::note_clock::ProjectClockPoint::at_tick(
            synth_project_v2::note_clock::SignedSongTick::new(i128::from(tick)),
        )
        .unwrap();
        let seconds = clock.seconds_at(point).unwrap().as_f64();
        assert_eq!(
            (seconds * 48000.0).round() as u64,
            core.position_of(synth_engine_v2::tempo::MusicalTick::new(tick))
                .unwrap()
                .as_u64(),
            "tick={tick}"
        );
    }
    let actual = render(&clock_program(imported), 44100);
    let expected: Vec<_> = expected.iter().map(|s| s * 0.5).collect();
    assert!(
        actual == expected,
        "first differing sample {:?}",
        actual.iter().zip(&expected).position(|(a, b)| a != b)
    );
    assert!(
        imported.document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .any(|n| matches!(n.definition, NodeDefinition::Sampler(_)))
    );
    Ok(imported.clone())
}
#[test]
fn one_library_two_owned_patch_graphs_import_together_and_render_independent_saved_levels() {
    use synth_v1_import::authoring::copy::legacy_modules::{
        effects::LegacyEffectOrderCount,
        library::{batch::*, *},
    };
    let (data, assets) = fixture();
    let authored = capture(data, assets);
    let expected = render(&compile(&authored, MixPolicy::FloatHeadroom), 256);
    let mut owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_with(
            authored.document().candidate(),
            authored.assets().clone(),
            |b| {
                b.fill(221);
                Ok(())
            },
        )
        .unwrap();
    let before = owner.snapshot();
    let original = before.document().data().instruments[0].id;
    let first_graph = before.document().data().instruments[0].patch.graph.id;
    let copy = owner
        .plan_instrument_copy(before.clone(), original)
        .unwrap();
    let copied = copy
        .copy_instrument(original, &copy.model_bindings().unwrap())
        .unwrap();
    let (instrument, mut copied_layouts) = copied.into_parts();
    let second = instrument.id;
    let second_graph = instrument.patch.graph.id;
    let mut first_layout = before.document().data().editor.layouts[0].clone();
    first_layout.nodes.clear();
    first_layout.groups.clear();
    let mut second_layout = copied_layouts.remove(0);
    second_layout.nodes.clear();
    second_layout.groups.clear();
    let mut data = before.document().candidate();
    data.allocation = copy.candidate_allocation().clone();
    data.instruments.push(instrument);
    data.editor.layouts.clear();
    for i in &mut data.instruments {
        i.patch.graph.nodes.clear();
        i.patch.graph.edges.clear();
        i.patch.graph.output = None;
    }
    let prepared = owner
        .prepare(before.revision().expected(), data, before.assets().clone())
        .unwrap();
    let _fixture_shells = owner.commit(prepared).unwrap();
    let before = owner.snapshot();
    let (metadata, wave) = captured_library(&authored, 1.0, 1);
    let sources = vec![
        saved_voice(second_graph, 1, 0.5).0,
        saved_voice(first_graph, 1, 1.0).0,
    ];
    let plan = owner
        .plan_legacy_library_graph_set(
            sources,
            metadata,
            vec![wave],
            LegacyLibraryLimits {
                entries: LegacyLibraryEntries::new(1),
                bytes: LegacyLibraryBytes::new(131072),
            },
            LegacyGraphSetLimits {
                graphs: LegacyGraphCount::new(2),
                order: LegacyEffectOrderCount::new(0),
            },
        )
        .unwrap();
    let mut layouts = std::collections::BTreeMap::from([
        (first_graph, first_layout),
        (second_graph, second_layout),
    ]);
    let inputs=plan.graphs().map(|p|{
        let contexts=module_contexts(p);let level=if p.graph()==first_graph{1.0}else{0.5};let sampler=format!("{}-01",ModuleType::Sampler.prefix());
        let cables=json!([{"from":[sampler,"out"],"to":["amp-1","in"]},{"from":["env-1","out"],"to":["amp-1","cv"]}]).to_string();
        LegacyGraphInput{graph:p.graph(),effective:effective(&contexts,level,1),contexts,layout:layouts.remove(&p.graph()).unwrap(),topology:LegacyGraphTopologyInput::Voice(SavedLegacyConnections::parse(p.graph(),&cables,LegacyConnectionLimits{bytes:LegacyConnectionBytes::new(4096),connections:LegacyConnectionCount::new(2)}).unwrap())}
    }).collect();
    let prepared = plan.prepare(&owner, inputs).unwrap();
    assert_eq!(owner.snapshot().document().data(), before.document().data());
    let publication = owner.commit(prepared.into_parts().0).unwrap();
    let imported = publication.snapshot();
    assert_eq!(
        render(&compile(imported, MixPolicy::FloatHeadroom), 256),
        expected
    );
    let mut other = imported.document().candidate();
    let Track::Instrument(track) = &mut other.tracks[0] else {
        panic!("track")
    };
    track.instrument = Some(second);
    let other = capture(other, imported.assets().clone());
    assert_eq!(
        render(&compile(&other, MixPolicy::FloatHeadroom), 256),
        expected.iter().map(|s| s * 0.5).collect::<Vec<_>>()
    );
    assert_eq!(
        render(&compile(imported, MixPolicy::FloatHeadroom), 256),
        expected
    );
    let map = |i: &InstrumentInstance| {
        i.patch
            .graph
            .nodes
            .iter()
            .find_map(|n| {
                if let NodeDefinition::Sampler(s) = &n.definition {
                    Some(s.map)
                } else {
                    None
                }
            })
            .unwrap()
    };
    assert_eq!(
        map(&imported.document().data().instruments[0]),
        map(&imported.document().data().instruments[1])
    );
}
#[test]
fn sealed_library_pcm_drives_the_converted_owned_patch_audio_instead_of_the_old_library() {
    let (data, assets) = fixture();
    let authored = capture(data, assets);
    let expected = render(&compile(&authored, MixPolicy::FloatHeadroom), 256);
    let imported = convert_input(&authored, 1.0, Some(1.0));
    assert_eq!(
        render(&compile(&imported, MixPolicy::FloatHeadroom), 256),
        expected
    );
    let half = convert_input(&authored, 1.0, Some(0.5));
    let half_audio = render(&compile(&half, MixPolicy::FloatHeadroom), 256);
    assert_eq!(
        half_audio,
        expected.iter().map(|s| s * 0.5).collect::<Vec<_>>()
    );
    assert!(expected.iter().any(|s| *s != 0.0));
    let half_level = convert_input(&authored, 0.5, Some(1.0));
    assert_eq!(
        render(&compile(&half_level, MixPolicy::FloatHeadroom), 256),
        half_audio
    );
    let source = half
        .document()
        .data()
        .sampling
        .samples()
        .iter()
        .find(|s| s.source().original_bytes().is_some())
        .unwrap();
    assert_ne!(
        source.pcm(),
        authored.document().data().sampling.samples()[0].pcm()
    );
    let bytes = half
        .assets()
        .get(
            source.source().original_bytes().unwrap(),
            synth_project_v2::assets::AssetEncoding::SourceBytesV1,
        )
        .unwrap()
        .bytes();
    let mut reader = hound::WavReader::new(std::io::Cursor::new(bytes)).unwrap();
    assert_eq!(reader.samples::<f32>().next().unwrap().unwrap(), 0.125);
}
#[test]
fn converted_saved_sampler_graph_matches_authored_audio_and_saved_level_controls_the_same_owned_patch()
 {
    let (data, assets) = fixture();
    let authored = capture(data, assets);
    let expected = render(&compile(&authored, MixPolicy::FloatHeadroom), 256);
    assert!(expected.iter().any(|value| *value != 0.0));
    let converted = convert(&authored, 1.0);
    let program = compile(&converted, MixPolicy::FloatHeadroom);
    assert_eq!(render(&program, 256), expected);
    let original: &std::collections::BTreeSet<_> = &authored.document().data().instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .map(|node| node.id)
        .collect();
    let converted_nodes: &std::collections::BTreeSet<_> = &converted.document().data().instruments
        [0]
    .patch
    .graph
    .nodes
    .iter()
    .map(|node| node.id)
    .collect();
    assert!(original.is_disjoint(converted_nodes));
    assert_eq!(
        program
            .authored()
            .keys()
            .copied()
            .collect::<std::collections::BTreeSet<_>>(),
        *converted_nodes
    );
    for (node, address) in program.authored() {
        let actual = program
            .lowered_nodes()
            .iter()
            .find(|n| n.id() == *address)
            .unwrap();
        assert_eq!(actual.logical_identity().unwrap().ordinal(), node.as_u64());
    }
    let half = convert(&authored, 0.5);
    let half_audio = render(&compile(&half, MixPolicy::FloatHeadroom), 256);
    assert_eq!(
        half_audio,
        expected
            .iter()
            .map(|sample| sample * 0.5)
            .collect::<Vec<_>>()
    );
    let mut owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open_with(
            converted.document().candidate(),
            converted.assets().clone(),
            |bytes| {
                bytes.fill(212);
                Ok(())
            },
        )
        .unwrap();
    let source = owner.snapshot();
    let original_instance = source.document().data().instruments[0].id;
    let copy = owner
        .plan_instrument_copy(source.clone(), original_instance)
        .unwrap();
    let duplicated = copy
        .copy_instrument(original_instance, &copy.model_bindings().unwrap())
        .unwrap();
    let (instance, layouts) = duplicated.into_parts();
    let duplicate_id = instance.id;
    let mut candidate = source.document().candidate();
    candidate.allocation = copy.candidate_allocation().clone();
    candidate.instruments.push(instance);
    candidate.editor.layouts.extend(layouts);
    for track in &mut candidate.tracks {
        if let Track::Instrument(track) = track
            && track.instrument == Some(original_instance)
        {
            track.instrument = Some(duplicate_id);
        }
    }
    copy.check_destination(&owner).unwrap();
    let prepared = owner
        .prepare(
            source.revision().expected(),
            candidate,
            source.assets().clone(),
        )
        .unwrap();
    let publication = owner.commit(prepared).unwrap();
    let duplicated_program = compile(publication.snapshot(), MixPolicy::FloatHeadroom);
    assert_eq!(render(&duplicated_program, 256), expected);
    assert!(
        duplicated_program
            .authored()
            .keys()
            .all(|id| !converted_nodes.contains(id))
    );
}
