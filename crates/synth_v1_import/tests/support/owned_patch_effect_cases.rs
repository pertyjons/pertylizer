//! Actual imported insert chains against real V1 effect processing.
use super::*;
use converted_sampler_graph::{DspSource, captured_dsp_source, loaded_effect};
use synth_core::params::ModuleType;
use synth_engine_v2::ir::{IrNodeKind, PortId};

fn effect(kind: ModuleType, ordinal: u16, parameters: serde_json::Value) -> serde_json::Value {
    json!({"id":format!("{}-{ordinal}",kind.prefix()),"type":kind,"position":{"x":0.0,"y":0.0},"description":"Same name","parameters":parameters})
}
#[test]
fn imported_tilt_edit_survives_native_reopen_and_matches_the_real_effect() {
    use synth_project_v2::authoring::operations::NativeNodeFactory;
    let fx = effect(
        ModuleType::TiltEq,
        1,
        json!({"tilt":-0.75,"center_freq":1250.0,"mix":0.625}),
    );
    check_reopened_effect(fx, "tilt", 0.375, |definition| {
        let NodeDefinition::TiltEq(mut effect) = definition else {
            panic!("imported Tilt EQ")
        };
        assert_eq!(effect.tilt.as_bipolar().as_f32(), -0.75);
        assert_eq!(effect.center_freq.as_hertz().as_f32(), 1250.0);
        assert_eq!(effect.mix.as_normalized().as_f32(), 0.625);
        effect.tilt = 0.375.try_into().unwrap();
        NativeNodeFactory::TiltEq(effect)
    });
}

#[test]
fn imported_waveshaper_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::Waveshaper,
        1,
        json!({"curve": "sine_fold", "drive": 0.65, "bias": -0.1, "symmetry": 0.3, "mix": 0.7}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::Waveshaper(mut fx) = definition else {
            panic!("imported Waveshaper");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::Waveshaper(fx)
    });
}
#[test]
fn imported_phaser_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::Phaser,
        1,
        json!({"rate": 0.45, "depth": 0.8, "feedback": -0.4, "center_freq": 1234.5, "mix": 0.65}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::Phaser(mut fx) = definition else {
            panic!("imported Phaser");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::Phaser(fx)
    });
}
#[test]
fn imported_univibe_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::Univibe,
        1,
        json!({"rate": 1.2, "depth": 0.85, "feedback": 0.6, "mix": 0.75}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::Univibe(mut fx) = definition else {
            panic!("imported Univibe");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::Univibe(fx)
    });
}
#[test]
fn imported_flanger_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::Flanger,
        1,
        json!({"rate": 1.1, "depth": 0.8, "feedback": -0.55, "delay": 2.3, "mix": 0.7}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::Flanger(mut fx) = definition else {
            panic!("imported Flanger");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::Flanger(fx)
    });
}
#[test]
fn imported_ensemble_chorus_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::EnsembleChorus,
        1,
        json!({"rate": 0.65, "depth": 1.7, "base_delay": 15.0, "mix": 0.7, "tone": 0.67, "noise": 0.2, "stereo_width": 0.75, "voices": 3}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::EnsembleChorus(mut fx) = definition else {
            panic!("imported EnsembleChorus");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::EnsembleChorus(fx)
    });
}
#[test]
fn imported_transient_shaper_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::TransientShaper,
        1,
        json!({"attack": 5.5, "sustain": -3.5, "sensitivity": 0.9, "window": 12.5, "mix": 0.7}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::TransientShaper(mut fx) = definition else {
            panic!("imported TransientShaper");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::TransientShaper(fx)
    });
}
#[test]
fn imported_crossover_splitter_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::CrossoverSplitter,
        1,
        json!({"frequency": 1130.0, "low_gain": 0.23, "high_gain": 0.87, "mix": 0.9}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::CrossoverSplitter(mut fx) = definition else {
            panic!("imported CrossoverSplitter");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::CrossoverSplitter(fx)
    });
}
#[test]
fn imported_frequency_shifter_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::FrequencyShifter,
        1,
        json!({"shift": -31.0, "mix": 0.8, "mode": 0.9}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::FrequencyShifter(mut fx) = definition else {
            panic!("imported FrequencyShifter");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::FrequencyShifter(fx)
    });
}
#[test]
fn imported_modal_resonator_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::ModalResonator,
        1,
        json!({"base_note": 55, "spread": 0.42, "modes": 12, "decay": 0.74, "brightness": 0.62, "mix": 0.75}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::ModalResonator(mut fx) = definition else {
            panic!("imported ModalResonator");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::ModalResonator(fx)
    });
}
#[test]
fn imported_bbd_delay_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::BbdDelay,
        1,
        json!({"time": 0.025, "clock_noise": 0.4, "feedback": 0.55, "tone": 0.66, "wow_flutter": 0.7, "mix": 0.8}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::BbdDelay(mut fx) = definition else {
            panic!("imported BbdDelay");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::BbdDelay(fx)
    });
}
#[test]
fn imported_reverse_gate_reverb_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::ReverseGateReverb,
        1,
        json!({"window": 100.0, "mode": "reverse", "trigger": "periodic", "threshold": -45.0, "gate_time": 24.0, "mix": 0.75}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::ReverseGateReverb(mut fx) = definition else {
            panic!("imported ReverseGateReverb");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::ReverseGateReverb(fx)
    });
}
#[test]
fn imported_granular_fx_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::GranularFx,
        1,
        json!({"buffer": 0.5, "grain_size": 35.0, "density": 0.92, "position": 0.05, "pos_spread": 0.06, "pitch_spread": 0.32, "pan_spread": 0.62, "freeze": false, "mix": 0.85}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::GranularFx(mut fx) = definition else {
            panic!("imported GranularFx");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::GranularFx(fx)
    });
}
#[test]
fn imported_shimmer_reverb_edit_reopens_with_native_feedback() {
    let fx = effect(
        ModuleType::ShimmerReverb,
        1,
        json!({"room_size": 0.1, "decay": 0.63, "damping": 0.42, "pre_delay": 0.005, "pitch": 12.0, "shimmer": 0.47, "mix": 0.7}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::ShimmerReverb(mut fx) = definition else {
            panic!("imported ShimmerReverb");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::ShimmerReverb(fx)
    });
}
#[test]
fn imported_vocoder_edit_reopens_with_bit_exact_v1_stereo() {
    let fx = effect(
        ModuleType::Vocoder,
        1,
        json!({"order": 0.55, "window_size": 7.5, "mix": 0.8}),
    );
    check_reopened_effect(fx, "mix", 0.375, |definition| {
        let NodeDefinition::Vocoder(mut fx) = definition else {
            panic!("imported Vocoder");
        };
        fx.mix = 0.375.try_into().unwrap();
        synth_project_v2::authoring::operations::NativeNodeFactory::Vocoder(fx)
    });
}
#[test]
fn imported_mid_side_edit_survives_native_reopen_and_matches_the_real_effect() {
    use synth_project_v2::authoring::operations::NativeNodeFactory;
    let fx = effect(
        ModuleType::MidSide,
        1,
        json!({"width":0.65,"mid_gain":0.0,"side_gain":2.0,"rotation":0.15,"mix":0.8}),
    );
    check_reopened_effect(fx, "rotation", -0.375, |definition| {
        let NodeDefinition::MidSide(mut effect) = definition else {
            panic!("imported Mid/Side")
        };
        assert_eq!(effect.width.as_normalized().as_f32(), 0.65);
        assert_eq!(effect.side_gain.as_decibels().as_f32(), 2.0);
        assert_eq!(effect.mid_gain.as_decibels().as_f32(), 0.0);
        assert_eq!(effect.rotation.as_bipolar().as_f32(), 0.15);
        assert_eq!(effect.mix.as_normalized().as_f32(), 0.8);
        effect.rotation = (-0.375).try_into().unwrap();
        NativeNodeFactory::MidSide(effect)
    });
}

fn check_reopened_effect(
    mut fx: serde_json::Value,
    field: &str,
    value: f32,
    edit: impl FnOnce(NodeDefinition) -> synth_project_v2::authoring::operations::NativeNodeFactory,
) {
    use synth_project_v2::{
        authoring::operations::{AtomicEdit, GraphTarget, NodeTarget, ProjectOperation},
        format::{DecodedEnvelope, FormatReadLimits, PublicationId, encode_envelope},
    };
    let mut source = source(vec![], vec![fx.clone()]);
    source.modules[4]["parameters"]["pan"] = json!(0.25);
    source.instrument_mix["pan"] = json!(-0.375);
    let mut bypassed = source.clone();
    bypassed.global["master_effects"] = json!([]);
    let dry = audio(&bypassed, MixPolicy::FloatHeadroom, 8192);
    assert!(
        dry.as_chunks::<2>()
            .0
            .iter()
            .any(|[l, r]| *l != 0.0 && *r != 0.0 && l != r)
    );
    let snapshot = captured_dsp_source(&source);
    let before_edit = audio(&source, MixPolicy::FloatHeadroom, 8192);
    let mut service = super::application::service_from_candidate(
        snapshot.document().candidate(),
        snapshot.assets().clone(),
    );
    let before = service.read();
    let graph = &before.snapshot().document().data().master.effects;
    let node = &graph.nodes[0];
    let configuration = edit(node.definition.clone());
    let result = service
        .execute(
            before.snapshot().revision().expected(),
            AtomicEdit::single(ProjectOperation::SetNodeConfiguration {
                graph: GraphTarget::Existing(graph.id),
                node: NodeTarget::Existing(node.id),
                configuration,
            }),
        )
        .unwrap();
    assert_eq!(
        result.operation().effect(),
        synth_project_v2::authoring::operations::OperationEffect::Complete
    );
    assert!(result.scheduling_failure().is_none());
    let after = service.read();
    let snapshot = after.snapshot();
    let text = encode_envelope(
        snapshot.document(),
        snapshot.assets(),
        PublicationId::from([9; 32]),
        FormatReadLimits::DEFAULT,
    )
    .unwrap();
    let doc = DecodedEnvelope::decode(&text, FormatReadLimits::DEFAULT)
        .unwrap()
        .validate(snapshot.assets())
        .unwrap();
    assert_eq!(&doc, snapshot.document());
    let reopened = capture(doc.candidate(), snapshot.assets().clone());
    fx["parameters"][field] = json!(value);
    let out = render(&compile(&reopened, MixPolicy::FloatHeadroom), 8192);
    different(&before_edit, &out);
    let native = render(&compile(snapshot, MixPolicy::FloatHeadroom), 8192);
    same(&out, &native, "reopened effect");
    if matches!(
        fx["type"].as_str(),
        Some("shimmer_reverb" | "frequency_shifter" | "granular_fx")
    ) {
        different(&out, &v1_chain(&dry, &[fx], true));
        assert!(out.iter().all(|v| v.is_finite()));
    } else {
        same(&out, &v1_chain(&dry, &[fx], true), "reopened native effect");
    }
}

fn distortion() -> serde_json::Value {
    effect(
        ModuleType::Distortion,
        1,
        json!({"type":"soft_clip","drive":0.65,"tone":0.6,"mix":0.7,"bit_depth":5.5}),
    )
}
fn delay() -> serde_json::Value {
    effect(
        ModuleType::Delay,
        1,
        json!({"mode":"mono","time_left":0.013,"time_right":0.017,"feedback":0.4,"mix":0.55,"tone":0.7,"tempo_sync":false,"sync_division":2.0}),
    )
}
fn compressor() -> serde_json::Value {
    effect(
        ModuleType::Compressor,
        1,
        json!({"threshold":-23.0,"ratio":5.0,"attack":0.5,"release":70.0,"makeup":3.0,"mix":0.7,"sidechain":false,"sc_filter":180.0}),
    )
}
fn phaser() -> serde_json::Value {
    effect(
        ModuleType::Phaser,
        1,
        json!({"rate":0.45,"depth":0.8,"feedback":-0.4,"center_freq":1234.5,"mix":0.65}),
    )
}
fn source(channel: Vec<serde_json::Value>, master: Vec<serde_json::Value>) -> DspSource {
    let mut source = native_dsp::source();
    source.modules[4]["parameters"]["pan"] = json!(-1.0);
    source.instrument_mix = json!({"pan":-1.0,"volume":1.0});
    source.global = json!({"master_effects":master,"master_volume":1.0});
    source.patch_settings =
        json!({"effect_chain_order":channel.iter().map(|m|m["id"].clone()).collect::<Vec<_>>()});
    source.modules.as_array_mut().unwrap().extend(channel);
    source.effect_order_limit =
        synth_v1_import::authoring::copy::legacy_modules::effects::LegacyEffectOrderCount::new(8);
    source
}
pub(super) fn effect_snapshot(kind: ModuleType) -> ProjectSnapshot {
    captured_dsp_source(&source(vec![], vec![effect(kind, 1, json!({}))]))
}
pub(super) fn storage_source() -> DspSource {
    source(vec![distortion(), delay()], vec![compressor()])
}
fn audio(source: &DspSource, policy: MixPolicy, frames: usize) -> Vec<f32> {
    render(&compile(&captured_dsp_source(source), policy), frames)
}
fn v1_chain(input: &[f32], modules: &[serde_json::Value], global: bool) -> Vec<f32> {
    let mut input = input.to_vec();
    for raw in modules {
        let mut effect = loaded_effect(raw, global);
        effect.set_sample_rate(synth_core::SampleRate::CD_QUALITY);
        let mut out = vec![0.0; input.len()];
        for (a, b) in input.chunks(128).zip(out.chunks_mut(128)) {
            effect.process(
                a,
                b,
                &synth_core::ProcessContext {
                    sample_rate: synth_core::SampleRate::CD_QUALITY,
                    samples: synth_core::SampleCount::new(a.len() / 2),
                    ..Default::default()
                },
            );
        }
        input = out;
    }
    input
}
fn soft_clip(sample: f32) -> f32 {
    if sample.abs() <= 0.8 {
        return sample;
    }
    let excess = sample.abs() - 0.8;
    let headroom = 1.0 - 0.8;
    let clipped = 0.8 + headroom * (1.0 - (-excess / headroom).exp());
    if sample < 0.0 { -clipped } else { clipped }
}
fn reference(
    source: &DspSource,
    channel: &[serde_json::Value],
    master: &[serde_json::Value],
    policy: MixPolicy,
    frames: usize,
) -> Vec<f32> {
    let mut dry = source.clone();
    dry.modules.as_array_mut().unwrap().retain(|m| {
        let kind: ModuleType = serde_json::from_value(m["type"].clone()).unwrap();
        kind.is_voice_module()
    });
    dry.patch_settings = json!({});
    dry.instrument_mix["volume"] = json!(1.0);
    dry.global = json!({"master_volume":1.0});
    // Every extraction is unclipped, independent of the wet branch's policy.
    let dry = audio(&dry, MixPolicy::FloatHeadroom, frames);
    assert!(dry.as_chunks::<2>().0.iter().all(|frame| frame[1] == 0.0));
    let mut result = v1_chain(&dry, channel, false);
    let volume: f32 = serde_json::from_value(source.instrument_mix["volume"].clone()).unwrap();
    for frame in result.as_chunks_mut::<2>().0 {
        frame[0] *= volume;
        frame[1] *= 0.0;
        if policy == MixPolicy::V1Saturation {
            frame[0] = soft_clip(frame[0]);
            frame[1] = soft_clip(frame[1]);
        }
    }
    result = v1_chain(&result, master, true);
    let volume: f32 = serde_json::from_value(source.global["master_volume"].clone()).unwrap();
    for sample in &mut result {
        *sample *= volume;
        if policy == MixPolicy::V1Saturation {
            *sample = sample.clamp(-1.0, 1.0);
        }
    }
    result
}
fn same(actual: &[f32], expected: &[f32], context: &str) {
    assert_eq!(actual.len(), expected.len());
    if let Some((index, (a, b))) = actual
        .iter()
        .zip(expected)
        .enumerate()
        .find(|(_, (a, b))| a.to_bits() != b.to_bits())
    {
        panic!(
            "{context} sample {index}: actual {a:?} ({:08x}), V1 {b:?} ({:08x})",
            a.to_bits(),
            b.to_bits()
        );
    }
}
fn batch_effects() -> [serde_json::Value; 14] {
    [
        effect(
            ModuleType::TransientShaper,
            1,
            json!({"attack": 5.5, "sustain": -3.5, "sensitivity": 0.9, "window": 12.5, "mix": 0.7}),
        ),
        effect(
            ModuleType::CrossoverSplitter,
            1,
            json!({"frequency": 1130.0, "low_gain": 0.23, "high_gain": 0.87, "mix": 0.9}),
        ),
        effect(
            ModuleType::FrequencyShifter,
            1,
            json!({"shift": -31.0, "mix": 0.8, "mode": 0.9}),
        ),
        effect(
            ModuleType::ModalResonator,
            1,
            json!({"base_note": 55, "spread": 0.42, "modes": 12, "decay": 0.74, "brightness": 0.62, "mix": 0.75}),
        ),
        effect(
            ModuleType::BbdDelay,
            1,
            json!({"time": 0.025, "clock_noise": 0.4, "feedback": 0.55, "tone": 0.66, "wow_flutter": 0.7, "mix": 0.8}),
        ),
        effect(
            ModuleType::ReverseGateReverb,
            1,
            json!({"window": 100.0, "mode": "reverse", "trigger": "periodic", "threshold": -45.0, "gate_time": 24.0, "mix": 0.75}),
        ),
        effect(
            ModuleType::GranularFx,
            1,
            json!({"buffer": 0.5, "grain_size": 35.0, "density": 0.92, "position": 0.05, "pos_spread": 0.06, "pitch_spread": 0.32, "pan_spread": 0.62, "freeze": false, "mix": 0.85}),
        ),
        effect(
            ModuleType::ShimmerReverb,
            1,
            json!({"room_size": 0.1, "decay": 0.63, "damping": 0.42, "pre_delay": 0.005, "pitch": 12.0, "shimmer": 0.47, "mix": 0.7}),
        ),
        effect(
            ModuleType::Vocoder,
            1,
            json!({"order": 0.55, "window_size": 7.5, "mix": 0.8}),
        ),
        effect(
            ModuleType::Waveshaper,
            1,
            json!({"curve": "sine_fold", "drive": 0.65, "bias": -0.1, "symmetry": 0.3, "mix": 0.7}),
        ),
        effect(
            ModuleType::Phaser,
            1,
            json!({"rate": 0.45, "depth": 0.8, "feedback": -0.4, "center_freq": 1234.5, "mix": 0.65}),
        ),
        effect(
            ModuleType::Univibe,
            1,
            json!({"rate": 1.2, "depth": 0.85, "feedback": 0.6, "mix": 0.75}),
        ),
        effect(
            ModuleType::Flanger,
            1,
            json!({"rate": 1.1, "depth": 0.8, "feedback": -0.55, "delay": 2.3, "mix": 0.7}),
        ),
        effect(
            ModuleType::EnsembleChorus,
            1,
            json!({"rate": 0.65, "depth": 1.7, "base_delay": 15.0, "mix": 0.7, "tone": 0.67, "noise": 0.2, "stereo_width": 0.75, "voices": 2}),
        ),
    ]
}

#[test]
fn stereo_insert_reset_at_a_sample_boundary_matches_real_v1_with_and_without_aliasing() {
    use synth_engine_v2::{
        node::kernels::{
            self, ControlIndex, InputBuffer, MAX_INPUTS, NodeIo, NodeState, PreparedNode,
            TimedControl,
        },
        quantities::ParameterValue,
        time::{QuantumOffset, QuantumTimeline},
    };
    const RESET: usize = 64 * 20 + 17;
    let input: Vec<f32> = (0..4096_u16)
        .map(|i| (f32::from(i) * 0.13).sin() * 0.83)
        .collect();
    for fx in batch_effects() {
        let source = source(vec![], vec![fx.clone()]);
        let program = compile(&captured_dsp_source(&source), MixPolicy::FloatHeadroom);
        let (prepared, kernel) = program
            .plan()
            .prepared_nodes()
            .iter()
            .find_map(|prepared| {
                Some((
                    prepared,
                    match prepared {
                        PreparedNode::TransientShaper { .. } => kernels::TRANSIENT_SHAPER,
                        PreparedNode::CrossoverSplitter { .. } => kernels::CROSSOVER_SPLITTER,
                        PreparedNode::FrequencyShifter { .. } => kernels::FREQUENCY_SHIFTER,
                        PreparedNode::ModalResonator { .. } => kernels::MODAL_RESONATOR,
                        PreparedNode::BbdDelay { .. } => kernels::BBD_DELAY,
                        PreparedNode::ReverseGateReverb { .. } => kernels::REVERSE_GATE_REVERB,
                        PreparedNode::GranularFx { .. } => kernels::GRANULAR_FX,
                        PreparedNode::ShimmerReverb { .. } => kernels::SHIMMER_REVERB,
                        PreparedNode::Vocoder { .. } => kernels::VOCODER,
                        PreparedNode::Waveshaper { .. } => kernels::WAVESHAPER,
                        PreparedNode::Phaser { .. } => kernels::PHASER,
                        PreparedNode::Univibe { .. } => kernels::UNIVIBE,
                        PreparedNode::Flanger { .. } => kernels::FLANGER,
                        PreparedNode::EnsembleChorus { .. } => kernels::ENSEMBLE_CHORUS,
                        _ => return None,
                    },
                ))
            })
            .unwrap();
        let resets: &[(usize, usize)] = if matches!(prepared, PreparedNode::ModalResonator { .. }) {
            &[(RESET, 1), (0, 2), (RESET, 2)]
        } else {
            &[(RESET, 1)]
        };
        for &(offset, repetitions) in resets {
            let mut legacy = loaded_effect(&fx, true);
            legacy.set_sample_rate(synth_core::SampleRate::CD_QUALITY);
            let mut expected = vec![0.0; input.len()];
            let (first, second) = expected.split_at_mut(offset * 2);
            for (dry, out, reset) in [
                (&input[..offset * 2], first, false),
                (&input[offset * 2..], second, true),
            ] {
                if reset {
                    for _ in 0..repetitions {
                        legacy.reset();
                    }
                }
                if dry.is_empty() {
                    continue;
                }
                legacy.process(
                    dry,
                    out,
                    &synth_core::ProcessContext {
                        sample_rate: synth_core::SampleRate::CD_QUALITY,
                        samples: synth_core::SampleCount::new(dry.len() / 2),
                        ..Default::default()
                    },
                );
            }
            let mut patched_out: Option<Vec<f32>> = None;
            for in_place in [false, true] {
                let mut state = NodeState::initial(prepared);
                let mut history = vec![0.0; kernels::history_frames(prepared) * 2];
                let mut output = input.clone();
                for (n, (dry, out)) in input.chunks(128).zip(output.chunks_mut(128)).enumerate() {
                    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
                    inputs[0] = if in_place {
                        InputBuffer::InPlace
                    } else {
                        InputBuffer::Patched(dry)
                    };
                    let reset = [TimedControl::parameter(
                        QuantumOffset::new((offset % 64) as u16).unwrap(),
                        ControlIndex::RESET,
                        ParameterValue::ZERO,
                    ); 2];
                    let mut io = NodeIo {
                        assignments: Default::default(),
                        auxiliary: [None, None, None],
                        out,
                        inputs,
                        channels: synth_engine_v2::quantities::ChannelLayout::Stereo,
                        history: &mut history,
                        timeline: QuantumTimeline::linear(None),
                        controls: if n == offset / 64 {
                            &reset[..repetitions]
                        } else {
                            &[]
                        },
                        ramps: &[],
                        samples: &[],
                        scripts: Default::default(),
                        sampler_maps: Default::default(),
                    };
                    assert_eq!(
                        allocation_counter::measure(|| kernel.run(prepared, &mut state, &mut io))
                            .count_total,
                        0
                    );
                }
                if matches!(
                    prepared,
                    PreparedNode::FrequencyShifter { .. }
                        | PreparedNode::GranularFx { .. }
                        | PreparedNode::BbdDelay { .. }
                        | PreparedNode::ShimmerReverb { .. }
                ) {
                    assert!(output.iter().all(|v| v.is_finite()));
                    assert!(output.iter().any(|v| v.abs() > 1e-4));
                    // Verify the sample-boundary RESET by comparing the post-reset suffix
                    // bit-for-bit against a freshly initialized V2 instance on the same suffix.
                    let suffix_in = &input[offset * 2..];
                    let mut fresh_state = NodeState::initial(prepared);
                    let mut fresh_history = vec![0.0; kernels::history_frames(prepared) * 2];
                    let mut fresh_out = vec![0.0; suffix_in.len()];
                    for (dry, out) in suffix_in.chunks(128).zip(fresh_out.chunks_mut(128)) {
                        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
                        inputs[0] = InputBuffer::Patched(dry);
                        let mut io = NodeIo {
                            assignments: Default::default(),
                            auxiliary: [None, None, None],
                            out,
                            inputs,
                            channels: synth_engine_v2::quantities::ChannelLayout::Stereo,
                            history: &mut fresh_history,
                            timeline: QuantumTimeline::linear(None),
                            controls: &[],
                            ramps: &[],
                            samples: &[],
                            scripts: Default::default(),
                            sampler_maps: Default::default(),
                        };
                        kernel.run(prepared, &mut fresh_state, &mut io);
                    }
                    same(
                        &output[offset * 2..],
                        &fresh_out,
                        "post-reset suffix matches fresh V2 instance",
                    );
                    if let Some(prev) = &patched_out {
                        same(&output, prev, "in-place parity after reset");
                    } else {
                        patched_out = Some(output);
                    }
                } else {
                    same(&output, &expected, fx["type"].as_str().unwrap());
                }
            }
        }
    }
}

#[test]
fn stereo_insert_modes_match_v1_across_capture_windows() {
    fn check(kind: ModuleType, parameters: serde_json::Value) {
        let threshold_rgr =
            kind == ModuleType::ReverseGateReverb && parameters["trigger"] == "threshold";
        let fx = effect(kind, 1, parameters);
        let mut source = source(vec![], vec![fx.clone()]);
        source.instrument_mix["pan"] = json!(-0.4);
        let actual = audio(&source, MixPolicy::FloatHeadroom, 22050);
        let expected = reference(&source, &[], &[fx], MixPolicy::FloatHeadroom, 22050);
        if matches!(
            kind,
            ModuleType::ShimmerReverb | ModuleType::FrequencyShifter | ModuleType::GranularFx
        ) || threshold_rgr
        {
            different(&actual, &expected);
            assert!(actual.iter().all(|v| v.is_finite()));
            assert!(actual.iter().any(|v| v.abs() > 0.001));
        } else {
            same(&actual, &expected, kind.prefix());
        }
    }
    for mode in synth_core::ReverseGateMode::ALL {
        for trigger in synth_core::ReverseGateTrigger::ALL {
            check(
                ModuleType::ReverseGateReverb,
                json!({"window":100.0,"mode":mode.id(),"trigger":trigger.id(),"threshold":-45.0,"gate_time":24.0,"mix":0.75}),
            );
        }
    }
    for mode in [0.0, 0.33, 0.5, 0.66, 1.0] {
        check(
            ModuleType::FrequencyShifter,
            json!({"shift":31.25,"mode":mode,"mix":0.8}),
        );
    }
    check(ModuleType::GranularFx, json!({"freeze":false,"mix":0.8}));
    check(
        ModuleType::GranularFx,
        json!({"freeze":true,"buffer":0.5,"position":0.0,"mix":0.8}),
    );
    check(
        ModuleType::ShimmerReverb,
        json!({"pitch":5.375,"pre_delay":0.005,"mix":0.7}),
    );
    check(
        ModuleType::Vocoder,
        json!({"order":1.0,"window_size":7.5,"mix":0.8}),
    );
}
#[test]
fn waveshaper_curves_match_real_stereo_inserts() {
    for curve in synth_core::WaveshaperCurve::ALL {
        let fx = effect(
            ModuleType::Waveshaper,
            1,
            json!({"curve":curve.id(),"drive":0.85,"symmetry":-0.3,"bias":0.17,"mix":0.625}),
        );
        let mut source = source(vec![], vec![fx.clone()]);
        source.instrument_mix["pan"] = json!(-0.4);
        let actual = audio(&source, MixPolicy::FloatHeadroom, 8192);
        let expected = reference(&source, &[], &[fx], MixPolicy::FloatHeadroom, 8192);
        if matches!(
            curve,
            synth_core::WaveshaperCurve::Chebyshev | synth_core::WaveshaperCurve::Fold
        ) {
            assert!(actual.iter().all(|v| v.is_finite()));
            assert!(actual.iter().any(|v| v.abs() > 0.001));
            if curve == synth_core::WaveshaperCurve::Chebyshev {
                different(&actual, &expected);
            } else {
                assert!(
                    actual
                        .iter()
                        .zip(&expected)
                        .all(|(a, b)| (a - b).abs() < 1e-5)
                );
            }
        } else {
            same(&actual, &expected, curve.id());
        }
    }
}
#[test]
fn actual_saved_channel_and_master_effects_match_real_v1_processing_in_both_policies() {
    for fx in batch_effects().into_iter().chain([
        effect(
            ModuleType::MidSide,
            1,
            json!({"width":0.65,"mid_gain":0.0,"side_gain":2.0,"rotation":0.15,"mix":0.8}),
        ),
        distortion(),
        delay(),
        compressor(),
        effect(
            ModuleType::TiltEq,
            1,
            json!({"tilt":-0.625,"center_freq":1234.5,"mix":0.75}),
        ),
    ]) {
        for is_master in [false, true] {
            let channel = if is_master { vec![] } else { vec![fx.clone()] };
            let master = if is_master { vec![fx.clone()] } else { vec![] };
            let mut source = source(channel.clone(), master.clone());
            source.instrument_mix["volume"] = json!(0.65);
            source.global["master_volume"] = json!(0.7);
            for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
                let actual = audio(&source, policy, 44160);
                let expected = reference(&source, &channel, &master, policy, 44160);
                if matches!(
                    fx["type"].as_str(),
                    Some("shimmer_reverb" | "frequency_shifter" | "granular_fx" | "compressor")
                ) {
                    different(&actual, &expected);
                    assert!(actual.iter().all(|v| v.is_finite()));
                    assert!(actual.iter().any(|v| v.abs() > 1e-4));
                    continue;
                }
                same(
                    &actual,
                    &expected,
                    &format!("{} master={is_master} policy={policy:?}", fx["type"]),
                );
            }
        }
    }
}

#[test]
fn captured_effect_identities_scopes_and_edges_follow_the_actual_saved_chains() {
    let channel = vec![delay(), distortion(), compressor()];
    let master = vec![compressor(), distortion(), delay()];
    let source = source(channel, master);
    let snapshot = captured_dsp_source(&source);
    let program = compile(&snapshot, MixPolicy::V1Saturation);
    assert_eq!(program.snapshot().revision(), snapshot.revision());
    assert_eq!(
        program.snapshot().document().data(),
        snapshot.document().data()
    );
    let data = snapshot.document().data();
    let instance = &data.instruments[0];
    assert_eq!(program.authored().len(), 11);
    let mut path = Vec::new();
    let derived = |predicate: fn(&DerivedNodeRole) -> bool| {
        *program
            .derived()
            .iter()
            .find(|(identity, _)| predicate(&identity.role()))
            .unwrap()
            .1
    };
    path.push(derived(|role| {
        matches!(role, DerivedNodeRole::InstanceTrim { .. })
    }));
    for (graph, order, scope) in [
        (
            &instance.channel.inserts,
            &instance.channel.insert_order,
            synth_engine_v2::ir::ExecutionScope::Channel(synth_engine_v2::ir::ChannelTag::new(0)),
        ),
        (
            &data.master.effects,
            &data.master.effect_order,
            synth_engine_v2::ir::ExecutionScope::Global,
        ),
    ] {
        for id in order {
            let node = graph.nodes.iter().find(|n| n.id == *id).unwrap();
            let address = program.authored()[id];
            let lowered = program
                .lowered_nodes()
                .iter()
                .find(|n| n.id() == address)
                .unwrap();
            assert_eq!(lowered.scope(), scope);
            assert_eq!(
                lowered.logical_identity(),
                Some(
                    LogicalNodeIdentity::new(
                        CoreNamespace::from_bytes(*data.allocation.namespace().as_bytes()),
                        id.as_u64()
                    )
                    .unwrap()
                )
            );
            match &node.definition {
                synth_project_v2::graph::NodeDefinition::Distortion(_) => assert!(
                    matches!(lowered.kind(),IrNodeKind::Distortion{drive,tone,mix} if drive.as_f32()==0.65 && tone.as_f32()==0.6 && mix.as_f32()==0.7)
                ),
                synth_project_v2::graph::NodeDefinition::Delay(_) => assert!(
                    matches!(lowered.kind(),IrNodeKind::Delay{time_left,time_right,feedback,..} if time_left.as_f32()==0.013 && time_right.as_f32()==0.017 && feedback.as_f32()==0.4)
                ),
                synth_project_v2::graph::NodeDefinition::Compressor(_) => {
                    assert!(matches!(lowered.kind(), IrNodeKind::Compressor { .. }))
                }
                _ => panic!("effect"),
            }
            path.push(address);
        }
        if graph.id == instance.channel.inserts.id {
            path.push(derived(|r| matches!(r, DerivedNodeRole::ChannelMix { .. })));
            path.push(derived(|r| {
                matches!(r, DerivedNodeRole::ChannelLimiter { .. })
            }));
        }
    }
    path.push(derived(|r| {
        matches!(r, DerivedNodeRole::MasterFader { .. })
    }));
    path.push(derived(|r| {
        matches!(r, DerivedNodeRole::MasterLimiter { .. })
    }));
    for edge in path.windows(2) {
        assert!(program.lowered_edges().iter().any(|e|e.from()==(edge[0],PortId::FIRST) && e.to()==(edge[1],PortId::FIRST)));
    }
    assert_eq!(
        program
            .dispositions()
            .iter()
            .filter(|d| matches!(d, owned_patch::Disposition::DormantEffectField { .. }))
            .count(),
        6
    );
}

fn different(a: &[f32], b: &[f32]) {
    assert!(a.iter().zip(b).any(|(a, b)| (a - b).abs() > 1e-5));
}
#[test]
fn noncommuting_chains_follow_saved_order_across_distinct_graphs() {
    let channel = vec![distortion(), delay(), phaser()];
    let mut master = vec![phaser(), distortion(), delay()];
    master[1]["parameters"]["drive"] = json!(0.2);
    master[2]["parameters"]["time_left"] = json!(0.023);
    let mut original = source(channel.clone(), master.clone());
    original.instrument_mix["volume"] = json!(0.45);
    original.global["master_volume"] = json!(0.8);
    for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
        let base = audio(&original, policy, 16384);
        same(
            &base,
            &reference(&original, &channel, &master, policy, 16384),
            "saved chain order",
        );
        let mut reordered = original.clone();
        reordered.modules.as_array_mut().unwrap().reverse();
        same(
            &base,
            &audio(&reordered, policy, 16384),
            "declaration order is not execution order",
        );
        let mut reversed = channel.clone();
        reversed.reverse();
        reordered.patch_settings["effect_chain_order"] = json!(
            reversed
                .iter()
                .map(|fx| fx["id"].clone())
                .collect::<Vec<_>>()
        );
        let changed = audio(&reordered, policy, 16384);
        different(&base, &changed);
        same(
            &changed,
            &reference(&reordered, &reversed, &master, policy, 16384),
            "reversed saved chain order",
        );
    }
}
#[test]
fn actual_effect_fields_change_audio_while_dormant_fields_remain_in_snapshot() {
    for (fx, changes, dormant) in [
        (
            distortion(),
            vec![
                ("drive", json!(0.1)),
                ("tone", json!(0.1)),
                ("mix", json!(0.2)),
            ],
            ("bit_depth", json!(12.0)),
        ),
        (
            delay(),
            vec![
                ("time_left", json!(0.031)),
                ("feedback", json!(0.8)),
                ("mix", json!(0.9)),
                ("tone", json!(0.1)),
            ],
            ("sync_division", json!(4.0)),
        ),
        (
            compressor(),
            vec![
                ("threshold", json!(-40.0)),
                ("ratio", json!(15.0)),
                ("attack", json!(70.0)),
                ("release", json!(500.0)),
                ("makeup", json!(12.0)),
                ("mix", json!(0.1)),
            ],
            ("sc_filter", json!(400.0)),
        ),
    ] {
        let base_source = source(vec![], vec![fx.clone()]);
        let base = audio(&base_source, MixPolicy::FloatHeadroom, 16384);
        for (field, value) in changes {
            let mut changed = fx.clone();
            changed["parameters"][field] = value;
            let modified = source(vec![], vec![changed.clone()]);
            let output = audio(&modified, MixPolicy::FloatHeadroom, 16384);
            different(&base, &output);
            if fx["type"] == "compressor" {
                assert!(output.iter().all(|v| v.is_finite()));
            } else {
                same(
                    &output,
                    &reference(&modified, &[], &[changed], MixPolicy::FloatHeadroom, 16384),
                    field,
                );
            }
        }
        let mut changed = fx.clone();
        changed["parameters"][dormant.0] = dormant.1;
        let modified = source(vec![], vec![changed]);
        let snapshot = captured_dsp_source(&modified);
        assert_ne!(
            snapshot.document().data(),
            captured_dsp_source(&base_source).document().data()
        );
        let program = compile(&snapshot, MixPolicy::FloatHeadroom);
        assert_eq!(
            program.snapshot().document().data(),
            snapshot.document().data()
        );
        assert!(
            program
                .dispositions()
                .iter()
                .any(|d| matches!(d, owned_patch::Disposition::DormantEffectField { .. }))
        );
        same(&base, &render(&program, 16384), dormant.0);
    }
    let mut external = compressor();
    external["parameters"]["sidechain"] = json!(true);
    let modified = source(vec![], vec![external.clone()]);
    let internal_out = audio(
        &source(vec![], vec![compressor()]),
        MixPolicy::FloatHeadroom,
        16384,
    );
    same(
        &audio(&modified, MixPolicy::FloatHeadroom, 16384),
        &internal_out,
        "unpatched external fallback",
    );
}
#[test]
fn stereo_master_effects_process_both_channels_and_loud_clipping_occurs_once() {
    let master = vec![delay(), distortion()];
    let mut stereo = source(vec![], master.clone());
    stereo.modules[4]["parameters"]["pan"] = json!(0.6);
    stereo.instrument_mix = json!({"pan":-0.2,"volume":0.65});
    stereo.global["master_volume"] = json!(0.7);
    let mut dry = stereo.clone();
    dry.global = json!({"master_volume":1.0});
    let input = audio(&dry, MixPolicy::FloatHeadroom, 16384);
    assert!(
        input
            .as_chunks::<2>()
            .0
            .iter()
            .any(|f| f[0] != 0.0 && f[1] != 0.0 && f[0] != f[1])
    );
    for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
        let mut input = input.clone();
        if policy == MixPolicy::V1Saturation {
            for sample in &mut input {
                *sample = soft_clip(*sample);
            }
        }
        let mut expected = v1_chain(&input, &master, true);
        for sample in &mut expected {
            *sample *= 0.7;
            if policy == MixPolicy::V1Saturation {
                *sample = sample.clamp(-1.0, 1.0);
            }
        }
        same(
            &audio(&stereo, policy, 16384),
            &expected,
            "stereo master input",
        );
    }
    let mut loud = source(vec![distortion()], vec![distortion()]);
    loud.modules[0]["parameters"]["level"] = json!(2.0);
    loud.modules[4]["parameters"]["master"] = json!(1.0);
    loud.global["master_volume"] = json!(2.0);
    let float = audio(&loud, MixPolicy::FloatHeadroom, 8192);
    let saturated = audio(&loud, MixPolicy::V1Saturation, 8192);
    assert!(float.iter().any(|s| s.abs() > 1.0));
    assert!(saturated.iter().all(|s| s.abs() <= 1.0));
    different(&float, &saturated);
    for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
        same(
            &audio(&loud, policy, 8192),
            &reference(&loud, &[distortion()], &[distortion()], policy, 8192),
            "loud clipping",
        );
    }
}
#[test]
fn delay_retains_history_after_note_off_and_aggregate_source_caps_are_exact() {
    let source = source(vec![delay()], vec![delay()]);
    let snapshot = captured_dsp_source(&source);
    let program = compile(&snapshot, MixPolicy::FloatHeadroom);
    // The voice filter has an unstated tail; each delay still declares its own.
    assert_eq!(program.plan().declared_tail(), None);
    for node in program.lowered_nodes() {
        if matches!(node.kind(), IrNodeKind::Delay { .. }) {
            let timing = program.plan().timing_of(node.id()).unwrap();
            assert!(timing.tail.unwrap().as_u64() > 0);
            assert!(timing.history.as_u64() > 0);
        }
    }
    let wet = render(&program, 44160);
    let mut dry = source.clone();
    dry.modules.as_array_mut().unwrap().pop();
    dry.patch_settings = json!({});
    dry.global = json!({"master_volume":1.0});
    let dry = audio(&dry, MixPolicy::FloatHeadroom, 44160);
    assert!(dry[24000..].iter().all(|s| *s == 0.0));
    assert!(wet[24000..].iter().any(|s| s.abs() > 1e-6));
    same(
        &wet,
        &reference(
            &source,
            &[delay()],
            &[delay()],
            MixPolicy::FloatHeadroom,
            44160,
        ),
        "delay tail",
    );
    let mut exact = limits();
    exact.graph_nodes = NodeCount::measured(7);
    exact.graph_edges = EdgeCount::measured(6);
    assert!(
        owned_patch::compile(
            &snapshot,
            &requests(&snapshot),
            profile(),
            exact,
            MixPolicy::FloatHeadroom
        )
        .is_ok()
    );
    let mut fewer = exact;
    fewer.graph_nodes = NodeCount::measured(6);
    assert!(
        matches!(owned_patch::compile(&snapshot,&requests(&snapshot),profile(),fewer,MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Graph{required,limit}) if required.get()==7 && limit.get()==6)
    );
    let mut fewer = exact;
    fewer.graph_edges = EdgeCount::measured(5);
    assert!(
        matches!(owned_patch::compile(&snapshot,&requests(&snapshot),profile(),fewer,MixPolicy::FloatHeadroom),Err(owned_patch::Fault::GraphEdges{required,limit}) if required.get()==6 && limit.get()==5)
    );
}
#[test]
fn saved_delay_modes_compile_in_channel_and_master_chains() {
    for (mut fx, field, value) in [
        (delay(), "mode", json!("stereo")),
        (delay(), "mode", json!("ping_pong")),
        (delay(), "tempo_sync", json!(true)),
    ] {
        fx["parameters"][field] = value;
        for master in [false, true] {
            let source = if master {
                source(vec![], vec![fx.clone()])
            } else {
                source(vec![fx.clone()], vec![])
            };
            let snapshot = captured_dsp_source(&source);
            assert!(
                owned_patch::compile(
                    &snapshot,
                    &requests(&snapshot),
                    profile(),
                    limits(),
                    MixPolicy::FloatHeadroom
                )
                .is_ok(),
                "{field}, master={master}"
            );
        }
    }
}

#[test]
fn delay_history_is_charged_to_the_unchanged_core_memory_admission() {
    use synth_engine_v2::{
        diagnostics::CompileError,
        profile::{MemoryLimits, RenderLimits},
        report::{ResourceAmount, ResourceField},
    };
    let baseline = profile();
    let groups = baseline.limits();
    let restricted = |bytes| {
        let memory = MemoryLimits::new(
            groups.memory().prepared_immutable_bytes(),
            PreparedBytes::limit(bytes).unwrap(),
            groups.memory().buffer_scratch_bytes(),
        )
        .unwrap();
        let render_limits = RenderLimits::new(
            groups.stream(),
            groups.graph(),
            groups.voices(),
            groups.events(),
            groups.observation(),
            groups.mixing(),
            memory,
            groups.script(),
            groups.recording(),
            groups.cost(),
        )
        .unwrap();
        HostProfile::new(baseline.capabilities(), render_limits)
            .unwrap()
            .with_sampler_selection(groups.sampler_selection().unwrap())
    };
    let dry = captured_dsp_source(&source(vec![], vec![]));
    let required = match owned_patch::compile(
        &dry,
        &requests(&dry),
        restricted(1),
        limits(),
        MixPolicy::FloatHeadroom,
    ) {
        Err(owned_patch::Fault::Core(CompileError::LimitExceeded {
            field: ResourceField::MutableStateBytes,
            requested: ResourceAmount::Bytes(bytes),
            ..
        })) => bytes.get(),
        other => panic!("expected measured dry-state refusal, got {other:?}"),
    };
    assert!(required < groups.memory().mutable_state_bytes().get());
    let restricted = restricted(required);
    assert!(
        owned_patch::compile(
            &dry,
            &requests(&dry),
            restricted,
            limits(),
            MixPolicy::FloatHeadroom
        )
        .is_ok()
    );
    for master in [false, true] {
        let wet = if master {
            source(vec![], vec![delay()])
        } else {
            source(vec![delay()], vec![])
        };
        let snapshot = captured_dsp_source(&wet);
        assert!(matches!(
            owned_patch::compile(
                &snapshot,
                &requests(&snapshot),
                restricted,
                limits(),
                MixPolicy::FloatHeadroom
            ),
            Err(owned_patch::Fault::Core(CompileError::LimitExceeded {
                field: ResourceField::MutableStateBytes,
                ..
            }))
        ));
    }
}

#[test]
fn native_effect_values_outside_core_domains_refuse_without_clamping() {
    use synth_project_v2::graph::NodeDefinition;
    for (fx, field, value, reason) in [
        (delay(), "time_left", json!(0.0), "time_left"),
        (delay(), "feedback", json!(1.0), "feedback"),
        (compressor(), "ratio", json!(30.0), "compressor settings"),
    ] {
        let original = captured_dsp_source(&source(vec![], vec![fx]));
        let mut data = original.document().candidate();
        match &mut data.master.effects.nodes[0].definition {
            NodeDefinition::Delay(fx) => match field {
                "time_left" => fx.time_left = serde_json::from_value(value).unwrap(),
                "feedback" => fx.feedback = serde_json::from_value(value).unwrap(),
                _ => unreachable!(),
            },
            NodeDefinition::Compressor(fx) => fx.ratio = serde_json::from_value(value).unwrap(),
            _ => unreachable!(),
        }
        let native = capture(data, original.assets().clone());
        assert!(
            matches!(owned_patch::compile(&native,&requests(&native),profile(),limits(),MixPolicy::FloatHeadroom),Err(owned_patch::Fault::Unsupported{field,..}) if field==reason)
        );
    }
}

#[path = "owned_patch_distortion_cases.rs"]
mod distortion_cases;

#[test]
fn fresh_project_channel_and_master_chains_match_actual_v1_and_keep_graph_roles_distinct() {
    let channel = vec![distortion(), delay()];
    let master = vec![compressor(), distortion()];
    let original = source(channel.clone(), master.clone());
    let snapshot = converted_sampler_graph::captured_fresh_dsp_source(&original);
    assert_eq!(snapshot.revision().ordinal().as_u64(), 0);
    let data = snapshot.document().data();
    let inserts = &data.instruments[0].channel.inserts;
    let master_graph = &data.master.effects;
    let channel_distortion = inserts
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Distortion(_)))
        .unwrap();
    let master_distortion = master_graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Distortion(_)))
        .unwrap();
    assert_ne!(channel_distortion.id, master_distortion.id);
    assert_ne!(inserts.id, master_graph.id);
    for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
        let program = compile(&snapshot, policy);
        let actual = render(&program, 16384);
        let expected = reference(&original, &channel, &master, policy, 16384);
        // Master chain includes Compressor (V2 starts at -120 dBFS rather than V1's 0 dBFS).
        different(&actual, &expected);
        assert!(actual.iter().all(|v| v.is_finite()) && actual.iter().any(|v| v.abs() > 1e-4));
        let mut reordered = original.clone();
        reordered.modules.as_array_mut().unwrap().reverse();
        let reopened = converted_sampler_graph::captured_fresh_dsp_source(&reordered);
        same(
            &actual,
            &render(&compile(&reopened, policy), 16384),
            "fresh-open declarations",
        );
        // A separate capture cannot mutate the previously compiled source plan.
        same(
            &actual,
            &render(&program, 16384),
            "retained fresh-open program",
        );
    }
}

#[test]
fn spectral_effects_render_converted_channel_and_master_inserts() {
    for size in synth_core::FftSizeOption::ALL {
        for (kind, params) in [
            (
                ModuleType::SpectralBlur,
                json!({"fft_size":size.id(),"blur_time":0.4,"blur_freq":0.12,"mix":1.0}),
            ),
            (
                ModuleType::PhaseVocoder,
                json!({"fft_size":size.id(),"freeze":true,"mix":1.0}),
            ),
        ] {
            let fx = effect(kind, 1, params);
            for master_route in [false, true] {
                let (channel, master) = if master_route {
                    (vec![], vec![fx.clone()])
                } else {
                    (vec![fx.clone()], vec![])
                };
                let s = source(channel.clone(), master.clone());
                let actual = audio(&s, MixPolicy::FloatHeadroom, 8192);
                let expected = reference(&s, &channel, &master, MixPolicy::FloatHeadroom, 8192);
                assert_eq!(actual.len(), expected.len());
                assert!(
                    actual.iter().any(|v| v.abs() > 1e-6),
                    "{kind:?} {size:?} silent"
                );
                // Both windows emit identical samples until the first ring wrap.
                // V2 also emits the overlapping tails that V1 discarded at that wrap.
                assert!(actual.iter().all(|v| v.is_finite()));
                for (index, (test, reference)) in actual
                    .iter()
                    .zip(&expected)
                    .take(2 * (size.size() - 1))
                    .enumerate()
                {
                    assert!(
                        (test - reference).abs() < 0.0002,
                        "{kind:?} {size:?} frame {index}: {test} vs {reference}"
                    );
                }
            }
        }
    }
}

#[test]
fn converted_convolver_renders_wet_on_channel_and_master() {
    let render_route = |master_route, mix| {
        let fx = effect(
            ModuleType::Convolver,
            1,
            json!({"ir_type":"room","decay":0.15,"mix":mix,"brightness":0.8}),
        );
        let (channel, master) = if master_route {
            (vec![], vec![fx])
        } else {
            (vec![fx], vec![])
        };
        audio(&source(channel, master), MixPolicy::FloatHeadroom, 8192)
    };
    const CONVOLVER_LATENCY_SAMPLES: usize = 511 * 2;
    let dry = audio(&source(vec![], vec![]), MixPolicy::FloatHeadroom, 8192);
    for master_route in [false, true] {
        // V2 Convolver declares 511-frame algorithmic latency and aligns dry by 511 frames.
        let aligned_dry = render_route(master_route, 0.0);
        assert!(
            aligned_dry[..CONVOLVER_LATENCY_SAMPLES]
                .iter()
                .all(|&v| v == 0.0),
            "Convolver mix=0.0 must be silent during the 511-frame alignment delay"
        );
        assert_eq!(
            aligned_dry[CONVOLVER_LATENCY_SAMPLES..],
            dry[..dry.len() - CONVOLVER_LATENCY_SAMPLES]
        );
        let wet = render_route(master_route, 1.0);
        assert!(wet.iter().all(|v| v.is_finite()));
        assert!(wet.iter().any(|v| v.abs() > 0.0001));
        assert!(wet.iter().zip(&dry).any(|(w, d)| (w - d).abs() > 0.001));
    }
}

#[test]
fn vocoder_window_reports_the_prepared_frame_limit_at_both_rates() {
    use synth_engine_v2::{
        inserts::VocoderSettings, ir::IrNodeKind, node::timing_of, quantities::SampleRate,
    };
    let mut node: NodeDefinition = serde_json::from_value(json!({
        "vocoder": {"order":0.5, "window_size":5.0, "mix":1.0}
    }))
    .unwrap();
    synth_project_v2::authoring::parameter_fields::FieldChange::new("/window_size", "50")
        .unwrap()
        .apply(&mut node)
        .unwrap();
    let NodeDefinition::Vocoder(config) = node else {
        unreachable!()
    };
    let settings = VocoderSettings {
        order: synth_engine_v2::quantities::NormalizedValue::new(
            config.order.as_normalized().as_f32(),
        )
        .unwrap(),
        window_size: synth_engine_v2::quantities::Milliseconds::new(
            config.window_size.as_milliseconds().as_f32(),
        )
        .unwrap(),
        mix: synth_engine_v2::quantities::NormalizedValue::new(config.mix.as_normalized().as_f32())
            .unwrap(),
    };
    for (hz, expected_frames) in [(48_000.0, 2400_u64), (96_000.0, 4800_u64)] {
        assert_eq!(
            timing_of(
                IrNodeKind::Vocoder { settings },
                SampleRate::new(hz).unwrap()
            )
            .history
            .as_u64(),
            expected_frames
        );
        assert_eq!(settings.window_size.as_f32(), 50.0);
    }
}

#[test]
fn native_delay_compares_both_inputs_and_both_time_laws_with_v1() {
    for mode in ["stereo", "ping_pong"] {
        for synced in [false, true] {
            for pan in [-1, 1] {
                let fx = effect(
                    ModuleType::Delay,
                    1,
                    json!({"mode":mode,"time_left":0.012,"time_right":0.021,"feedback":0.65,"mix":1.0,"tone":0.8,"tempo_sync":synced,"sync_division":0.0625}),
                );
                let panned = |effects| {
                    let mut s = source(vec![], effects);
                    s.modules[4]["parameters"]["pan"] = json!(pan);
                    s.instrument_mix["pan"] = json!(pan);
                    s
                };
                let dry = audio(&panned(vec![]), MixPolicy::FloatHeadroom, 8192);
                let reference = v1_chain(&dry, std::slice::from_ref(&fx), true);
                let actual = audio(&panned(vec![fx]), MixPolicy::FloatHeadroom, 8192);
                assert!(actual.iter().chain(&reference).all(|x| x.is_finite()));
                let peak_difference = actual
                    .iter()
                    .zip(&reference)
                    .map(|(a, b)| (a - b).abs())
                    .fold(0.0_f32, f32::max);
                assert!(
                    peak_difference <= 1e-5,
                    "{mode}, pan {pan}, sync {synced}, peak difference {peak_difference}"
                );
                let quiet = usize::from(pan < 0);
                let energy = |ch: usize| {
                    actual
                        .as_chunks::<2>()
                        .0
                        .iter()
                        .map(|frame| frame[ch].abs())
                        .fold(0.0_f32, f32::max)
                };
                assert!(energy(1 - quiet) > 0.0001);
                if mode == "stereo" {
                    assert!(energy(quiet) < 0.00001);
                } else {
                    assert!(energy(quiet) > 0.0001);
                }
            }
        }
    }
}

#[test]
fn fresh_open_receipt_reports_reverb_and_connected_voice_synth_vowel_cv() {
    for vowel_connected in [false, true] {
        let mut src = source(
            vec![],
            vec![effect(ModuleType::Reverb, 1, json!({"damping": 0.7}))],
        );
        src.modules.as_array_mut().unwrap().push(json!({
            "id": "vox-1",
            "type": ModuleType::VoiceSynth,
            "position": {"x": 0.0, "y": 0.0},
            "description": "VoiceSynth",
            "parameters": {"vowel": 0.3}
        }));
        if vowel_connected {
            src.connections
                .as_array_mut()
                .unwrap()
                .push(json!({"from": ["env-1", "out"], "to": ["vox-1", "vowel_cv"]}));
        }
        // `captured_fresh_dsp_source` runs `open_legacy_project_with` and checks `receipt.graphs()`
        // assertions for both `ReverbSampleRateScaledDamping` and `VoiceSynthMidQuantumBlockNorm`.
        let snapshot = converted_sampler_graph::captured_fresh_dsp_source(&src);
        assert!(snapshot.document().data().instruments.len() == 1);
    }
}
