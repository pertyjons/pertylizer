//! Entire saved Distortion catalogue, with independent real V1 effects.
use super::*;
use synth_core::DistortionMode;
use synth_engine_v2::{
    ir::{ParameterId, parameters},
    node::{
        NodeKindId,
        kernels::{self, InputBuffer, MAX_INPUTS, NodeIo, NodeState, PreparedNode, TimedControl},
        kind_id,
    },
    quantities::{BitDepth, NormalizedValue, ParameterValue},
    time::{QuantumOffset, QuantumTimeline},
};
fn fx(mode: DistortionMode) -> serde_json::Value {
    let mut raw = distortion();
    raw["parameters"]["type"] = json!(mode.id());
    raw
}
fn expected_kind(mode: DistortionMode) -> NodeKindId {
    match mode {
        DistortionMode::SoftClip => NodeKindId::Distortion,
        DistortionMode::HardClip => NodeKindId::HardClipDistortion,
        DistortionMode::Tube => NodeKindId::TubeDistortion,
        DistortionMode::Foldback => NodeKindId::FoldbackDistortion,
        DistortionMode::Bitcrush => NodeKindId::BitcrushDistortion,
        DistortionMode::VariableClip => NodeKindId::VariableDistortion,
    }
}
#[test]
fn every_saved_distortion_law_matches_real_v1_in_each_scope_and_policy() {
    for mode in DistortionMode::ALL {
        let raw = fx(mode);
        for is_master in [false, true] {
            let channel = if is_master { vec![] } else { vec![raw.clone()] };
            let master = if is_master { vec![raw.clone()] } else { vec![] };
            let mut source = source(channel.clone(), master.clone());
            source.instrument_mix["volume"] = json!(0.65);
            source.global["master_volume"] = json!(1.2);
            for policy in [MixPolicy::FloatHeadroom, MixPolicy::V1Saturation] {
                let snapshot = captured_dsp_source(&source);
                let program = compile(&snapshot, policy);
                let rendered = render(&program, 16384);
                let expected = reference(&source, &channel, &master, policy, 16384);
                if mode == DistortionMode::Foldback {
                    // V2 uses analytical O(1) folding (A3.14); matches V1 within float rounding
                    // for ordinary levels and continues folding without hard-clipping at high drive.
                    assert_eq!(rendered.len(), expected.len());
                    assert!(
                        rendered
                            .iter()
                            .zip(&expected)
                            .all(|(a, b)| (a - b).abs() < 1e-4),
                        "Foldback master={is_master} {policy:?} diverged from V1 on ordinary levels"
                    );
                } else {
                    same(
                        &rendered,
                        &expected,
                        &format!("{mode:?} master={is_master} {policy:?}"),
                    );
                }
                let graph = if is_master {
                    &snapshot.document().data().master.effects
                } else {
                    &snapshot.document().data().instruments[0].channel.inserts
                };
                let id = program.authored()[&graph.nodes[0].id];
                let node = program
                    .lowered_nodes()
                    .iter()
                    .find(|n| n.id() == id)
                    .unwrap();
                assert_eq!(kind_id(node.kind()), Some(expected_kind(mode)));
                assert_eq!(
                    node.logical_identity().unwrap().ordinal(),
                    graph.nodes[0].id.as_u64()
                );
                for parameter in [
                    parameters::DISTORTION_DRIVE,
                    parameters::DISTORTION_TONE,
                    parameters::DISTORTION_MIX,
                ] {
                    assert!(program.plan().resolve_parameter(id, parameter).is_some());
                }
                // Bit depth is authored and requires a new plan; no dynamic slot is advertised.
                assert!(
                    program
                        .plan()
                        .resolve_parameter(id, ParameterId::new(3))
                        .is_none()
                );
                let timing = program.plan().timing_of(id).unwrap();
                assert!(timing.tail.unwrap().as_u64() > 0);
                assert_eq!(timing.history.as_u64(), 0);
                let dormant=program.dispositions().iter().any(|d|matches!(d,owned_patch::Disposition::DormantEffectField{node,field:"bit_depth"} if *node==graph.nodes[0].id));
                assert_eq!(dormant, mode != DistortionMode::Bitcrush);
            }
        }
    }
}
#[test]
fn distortion_controls_and_fractional_bit_depth_are_audible_and_ordered() {
    for mode in DistortionMode::ALL {
        let original = fx(mode);
        let source_base = source(vec![], vec![original.clone()]);
        let base = audio(&source_base, MixPolicy::FloatHeadroom, 8192);
        for (key, value) in [
            ("drive", json!(0.1)),
            ("tone", json!(0.1)),
            ("mix", json!(0.1)),
            ("bit_depth", json!(2.25)),
        ] {
            let mut changed = original.clone();
            changed["parameters"][key] = value;
            let source = source(vec![], vec![changed.clone()]);
            let out = audio(&source, MixPolicy::FloatHeadroom, 8192);
            if mode == DistortionMode::Foldback {
                let expected = reference(&source, &[], &[changed], MixPolicy::FloatHeadroom, 8192);
                assert!(
                    out.iter().zip(&expected).all(|(a, b)| (a - b).abs() < 1e-4),
                    "Foldback parameter {key} diverged from V1 on ordinary levels"
                );
            } else {
                same(
                    &out,
                    &reference(&source, &[], &[changed], MixPolicy::FloatHeadroom, 8192),
                    key,
                );
            }
            if key == "bit_depth" && mode != DistortionMode::Bitcrush {
                same(&base, &out, "dormant depth");
            } else {
                different(&base, &out);
            }
        }
    }
    let mut bit = fx(DistortionMode::Bitcrush);
    bit["parameters"]["bit_depth"] = json!(2.25);
    let mut hard = fx(DistortionMode::HardClip);
    hard["id"] = json!("dst-2");
    hard["parameters"]["mix"] = json!(0.5);
    let mut wave = fx(DistortionMode::Foldback);
    wave["id"] = json!("dst-3");
    wave["parameters"]["drive"] = json!(0.15);
    let chain = vec![bit, hard, wave];
    let original = source(chain.clone(), vec![]);
    let base = audio(&original, MixPolicy::FloatHeadroom, 16384);
    assert!(base.iter().all(|v| v.is_finite()) && base.iter().any(|v| v.abs() > 1e-4));
    let mut reversed = chain;
    reversed.reverse();
    let changed = source(reversed.clone(), vec![]);
    let out = audio(&changed, MixPolicy::FloatHeadroom, 16384);
    different(&base, &out);
    assert!(out.iter().all(|v| v.is_finite()) && out.iter().any(|v| v.abs() > 1e-4));
}
fn prepared(mode: DistortionMode) -> PreparedNode {
    let drive = NormalizedValue::new(0.65).unwrap();
    let tone = NormalizedValue::new(0.6).unwrap();
    let mix = NormalizedValue::new(0.7).unwrap();
    let rate = 44_100.0;
    match mode {
        DistortionMode::SoftClip => PreparedNode::Distortion {
            drive,
            tone,
            mix,
            rate,
        },
        DistortionMode::HardClip => PreparedNode::HardClipDistortion {
            drive,
            tone,
            mix,
            rate,
        },
        DistortionMode::Tube => PreparedNode::TubeDistortion {
            drive,
            tone,
            mix,
            rate,
        },
        DistortionMode::Foldback => PreparedNode::FoldbackDistortion {
            drive,
            tone,
            mix,
            rate,
        },
        DistortionMode::Bitcrush => PreparedNode::BitcrushDistortion {
            drive,
            tone,
            mix,
            rate,
            bit_depth: BitDepth::new(5.5).unwrap(),
            levels: 2.0_f32.powf(5.5),
        },
        DistortionMode::VariableClip => PreparedNode::VariableDistortion {
            drive,
            tone,
            mix,
            rate,
        },
    }
}
type Kernel = fn(&PreparedNode, &mut NodeState, &mut NodeIo<'_>);
fn kernel(mode: DistortionMode) -> Kernel {
    match mode {
        DistortionMode::SoftClip => kernels::distortion,
        DistortionMode::HardClip => kernels::hard_clip_distortion,
        DistortionMode::Tube => kernels::tube_distortion,
        DistortionMode::Foldback => kernels::foldback_distortion,
        DistortionMode::Bitcrush => kernels::bitcrush_distortion,
        DistortionMode::VariableClip => kernels::variable_clip_distortion,
    }
}
#[derive(Clone, Copy)]
enum InputMode {
    Patched,
    InPlace,
    Unpatched,
}
fn direct(
    mode: DistortionMode,
    state: &mut NodeState,
    input: &[f32],
    binding: InputMode,
    controls: &[TimedControl],
) -> Vec<f32> {
    direct_prepared(mode, &prepared(mode), state, input, binding, controls)
}
fn direct_prepared(
    mode: DistortionMode,
    prepared: &PreparedNode,
    state: &mut NodeState,
    input: &[f32],
    binding: InputMode,
    controls: &[TimedControl],
) -> Vec<f32> {
    let mut output = if matches!(binding, InputMode::InPlace) {
        input.to_vec()
    } else {
        vec![0.0; input.len()]
    };
    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
    inputs[0] = match binding {
        InputMode::Patched => InputBuffer::Patched(input),
        InputMode::InPlace => InputBuffer::InPlace,
        InputMode::Unpatched => InputBuffer::Unpatched,
    };
    let mut io = NodeIo {
        assignments: Default::default(),
        auxiliary: [None, None, None],
        out: &mut output,
        channels: ChannelLayout::Stereo,
        inputs,
        timeline: QuantumTimeline::linear(None),
        controls,
        ramps: &[],
        samples: &[],
        scripts: Default::default(),
        sampler_maps: Default::default(),
        history: &mut [],
    };
    let measured = allocation_counter::measure(|| kernel(mode)(prepared, state, &mut io));
    assert_eq!(measured.count_total, 0);
    output
}
#[test]
fn every_distortion_kernel_matches_v1_for_inplace_sign_and_extreme_input() {
    let ordinary: Vec<_> = (0_u16..128)
        .map(|i| (f32::from(i) * 0.21).sin() * 3.0)
        .collect();
    for mode in DistortionMode::ALL {
        for sample in [
            None,
            Some(0.0),
            Some(-0.0),
            Some(1e-30),
            Some(-1e-30),
            Some(1e10),
            Some(-1e10),
            Some(f32::MAX),
            Some(f32::MIN),
            Some(f32::INFINITY),
            Some(f32::NEG_INFINITY),
            Some(f32::NAN),
        ] {
            let input = sample.map_or_else(|| ordinary.clone(), |v| vec![v; 128]);
            let expected = v1_chain(&input, &[fx(mode)], true);
            let mut patched_out = None;
            for binding in [InputMode::Patched, InputMode::InPlace] {
                let mut state = NodeState::initial(&prepared(mode));
                let actual = direct(mode, &mut state, &input, binding, &[]);
                if sample.is_some_and(|v| !v.is_finite()) {
                    assert!(
                        actual.iter().all(|v| v.is_finite()),
                        "{mode:?} must produce finite audio on non-finite input {sample:?}"
                    );
                    let recovered = direct(mode, &mut state, &ordinary, binding, &[]);
                    assert!(
                        recovered.iter().all(|v| v.is_finite())
                            && recovered.iter().any(|v| v.abs() > 1e-4),
                        "{mode:?} must recover cleanly after non-finite input {sample:?}"
                    );
                } else if mode == DistortionMode::Foldback {
                    // V2 analytical folding avoids V1's 16-iteration hard-clipping cap (A3.14).
                    assert!(actual.iter().all(|v| v.is_finite()));
                    if let Some(prev) = &patched_out {
                        assert_eq!(&actual, prev, "Foldback in-place must match patched");
                    } else {
                        patched_out = Some(actual);
                    }
                } else {
                    for (index, (a, b)) in actual.iter().zip(&expected).enumerate() {
                        assert!(
                            a.to_bits() == b.to_bits() || (a.is_nan() && b.is_nan()),
                            "{mode:?} sample{index}: {a:?}/{b:?} for{sample:?}"
                        );
                    }
                }
            }
        }
        let mut state = NodeState::initial(&prepared(mode));
        let output = direct(mode, &mut state, &ordinary, InputMode::Unpatched, &[]);
        assert!(output.iter().all(|v| *v == 0.0));
    }
}
#[test]
fn distortion_state_persists_across_quanta_and_sample_reset_matches_v1() {
    let input: Vec<_> = (0_u16..128).map(|i| (f32::from(i) * 0.37).cos()).collect();
    for mode in DistortionMode::ALL {
        let mut state = NodeState::initial(&prepared(mode));
        let first = direct(mode, &mut state, &input, InputMode::Patched, &[]);
        let second = direct(mode, &mut state, &input, InputMode::Patched, &[]);
        let mut joined = input.clone();
        joined.extend_from_slice(&input);
        let expected = v1_chain(&joined, &[fx(mode)], false);
        if mode == DistortionMode::Foldback {
            assert!(
                first
                    .iter()
                    .zip(&expected[..128])
                    .all(|(a, b)| (a - b).abs() < 1e-5)
            );
            assert!(
                second
                    .iter()
                    .zip(&expected[128..])
                    .all(|(a, b)| (a - b).abs() < 1e-5)
            );
        } else {
            same(&first, &expected[..128], "first state quantum");
            same(&second, &expected[128..], "retained state quantum");
        }
        let reset = [TimedControl::parameter(
            QuantumOffset::new(17).unwrap(),
            kernels::ControlIndex::RESET,
            ParameterValue::ZERO,
        )];
        let third = direct(mode, &mut state, &input, InputMode::Patched, &reset);
        let mut effect = loaded_effect(&fx(mode), false);
        let mut pre = vec![0.0; 128];
        let context = synth_core::ProcessContext {
            sample_rate: synth_core::SampleRate::CD_QUALITY,
            samples: synth_core::SampleCount::new(64),
            ..Default::default()
        };
        effect.process(&input, &mut pre, &context);
        effect.process(&input, &mut pre, &context);
        let mut wanted = vec![0.0; 128];
        effect.process(&input[..34], &mut wanted[..34], &context);
        effect.reset();
        effect.process(&input[34..], &mut wanted[34..], &context);
        if mode == DistortionMode::Foldback {
            assert!(third.iter().zip(&wanted).all(|(a, b)| (a - b).abs() < 1e-5));
        } else {
            same(&third, &wanted, "sample-positioned reset");
        }
    }
}

#[test]
fn fixed_distortion_kernels_refuse_prepared_records_for_other_laws() {
    let input = [0.5; 128];
    for mode in DistortionMode::ALL {
        let mut state = NodeState::initial(&prepared(mode));
        assert!(
            direct(mode, &mut state, &input, InputMode::Patched, &[])
                .iter()
                .any(|v| *v != 0.0)
        );
        for foreign in DistortionMode::ALL {
            if foreign == mode {
                continue;
            }
            let parameters = prepared(foreign);
            let mut state = NodeState::initial(&parameters);
            assert!(
                direct_prepared(
                    mode,
                    &parameters,
                    &mut state,
                    &input,
                    InputMode::Patched,
                    &[]
                )
                .iter()
                .all(|v| *v == 0.0),
                "{mode:?} accepted {foreign:?}"
            );
        }
    }
}
