//! Actual saved channel/master chains using the existing qualified Core effect laws.
use super::*;
use synth_engine_v2::{
    dynamics::{CompressorDetector, CompressorSettings},
    ir::GraphIrBuilder,
    quantities::{CutoffFrequency, DelayFeedback, DelayTime},
};

fn parameter<T, E>(
    node: NodeId,
    field: &'static str,
    value: std::result::Result<T, E>,
) -> Result<T> {
    value.map_err(|_| unsupported(node, field))
}
fn map_waveshaper_curve(
    value: synth_project_v2::choices::WaveshaperCurve,
) -> synth_engine_v2::inserts::WaveshaperCurve {
    match value {
        synth_project_v2::choices::WaveshaperCurve::SoftClip => {
            synth_engine_v2::inserts::WaveshaperCurve::SoftClip
        }
        synth_project_v2::choices::WaveshaperCurve::Asymmetric => {
            synth_engine_v2::inserts::WaveshaperCurve::Asymmetric
        }
        synth_project_v2::choices::WaveshaperCurve::Fold => {
            synth_engine_v2::inserts::WaveshaperCurve::Fold
        }
        synth_project_v2::choices::WaveshaperCurve::Chebyshev => {
            synth_engine_v2::inserts::WaveshaperCurve::Chebyshev
        }
        synth_project_v2::choices::WaveshaperCurve::SineFold => {
            synth_engine_v2::inserts::WaveshaperCurve::SineFold
        }
        synth_project_v2::choices::WaveshaperCurve::Quantize => {
            synth_engine_v2::inserts::WaveshaperCurve::Quantize
        }
    }
}
fn map_reverse_gate_mode(
    value: synth_project_v2::choices::ReverseGateMode,
) -> synth_engine_v2::inserts::ReverseGateMode {
    match value {
        synth_project_v2::choices::ReverseGateMode::Reverse => {
            synth_engine_v2::inserts::ReverseGateMode::Reverse
        }
        synth_project_v2::choices::ReverseGateMode::Gate => {
            synth_engine_v2::inserts::ReverseGateMode::Gate
        }
        synth_project_v2::choices::ReverseGateMode::Stutter => {
            synth_engine_v2::inserts::ReverseGateMode::Stutter
        }
    }
}
fn map_reverse_gate_trigger(
    value: synth_project_v2::choices::ReverseGateTrigger,
) -> synth_engine_v2::inserts::ReverseGateTrigger {
    match value {
        synth_project_v2::choices::ReverseGateTrigger::Periodic => {
            synth_engine_v2::inserts::ReverseGateTrigger::Periodic
        }
        synth_project_v2::choices::ReverseGateTrigger::Threshold => {
            synth_engine_v2::inserts::ReverseGateTrigger::Threshold
        }
    }
}
fn map_impulse_response(
    value: synth_project_v2::choices::ImpulseResponse,
) -> synth_engine_v2::inserts::ImpulseResponse {
    match value {
        synth_project_v2::choices::ImpulseResponse::Plate => {
            synth_engine_v2::inserts::ImpulseResponse::Plate
        }
        synth_project_v2::choices::ImpulseResponse::Room => {
            synth_engine_v2::inserts::ImpulseResponse::Room
        }
        synth_project_v2::choices::ImpulseResponse::Spring => {
            synth_engine_v2::inserts::ImpulseResponse::Spring
        }
        synth_project_v2::choices::ImpulseResponse::Hall => {
            synth_engine_v2::inserts::ImpulseResponse::Hall
        }
    }
}
fn map_fft_size(
    value: synth_project_v2::choices::FftSizeOption,
) -> synth_engine_v2::inserts::FftSizeOption {
    match value {
        synth_project_v2::choices::FftSizeOption::Fft512 => {
            synth_engine_v2::inserts::FftSizeOption::Fft512
        }
        synth_project_v2::choices::FftSizeOption::Fft1024 => {
            synth_engine_v2::inserts::FftSizeOption::Fft1024
        }
        synth_project_v2::choices::FftSizeOption::Fft2048 => {
            synth_engine_v2::inserts::FftSizeOption::Fft2048
        }
        synth_project_v2::choices::FftSizeOption::Fft4096 => {
            synth_engine_v2::inserts::FftSizeOption::Fft4096
        }
    }
}
pub(super) fn kind(
    node: &synth_project_v2::graph::GraphNode,
) -> Result<(IrNodeKind, Option<&'static str>)> {
    Ok(match &node.definition {
        NodeDefinition::Waveshaper(fx) => (
            IrNodeKind::Waveshaper {
                settings: synth_engine_v2::inserts::WaveshaperSettings {
                    curve: map_waveshaper_curve(fx.curve),
                    drive: unit(fx.drive.as_normalized().as_f32())?,
                    bias: parameter(
                        node.id,
                        "bias",
                        synth_engine_v2::controller::BipolarValue::new(
                            fx.bias.as_bipolar().as_f32(),
                        ),
                    )?,
                    symmetry: parameter(
                        node.id,
                        "symmetry",
                        synth_engine_v2::controller::BipolarValue::new(
                            fx.symmetry.as_bipolar().as_f32(),
                        ),
                    )?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                },
            },
            None,
        ),
        NodeDefinition::Phaser(fx) => (
            IrNodeKind::Phaser {
                settings: synth_engine_v2::inserts::PhaserSettings {
                    rate: hz(fx.rate.as_hertz())?,
                    depth: unit(fx.depth.as_normalized().as_f32())?,
                    feedback: parameter(
                        node.id,
                        "feedback",
                        synth_engine_v2::controller::BipolarValue::new(
                            fx.feedback.as_bipolar().as_f32(),
                        ),
                    )?,
                    center_freq: hz(fx.center_freq.as_hertz())?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                },
            },
            None,
        ),
        NodeDefinition::Univibe(fx) => (
            IrNodeKind::Univibe {
                settings: synth_engine_v2::inserts::UnivibeSettings {
                    rate: hz(fx.rate.as_hertz())?,
                    depth: unit(fx.depth.as_normalized().as_f32())?,
                    feedback: unit(fx.feedback.as_normalized().as_f32())?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                },
            },
            None,
        ),
        NodeDefinition::Flanger(fx) => (
            IrNodeKind::Flanger {
                settings: synth_engine_v2::inserts::FlangerSettings {
                    rate: hz(fx.rate.as_hertz())?,
                    depth: unit(fx.depth.as_normalized().as_f32())?,
                    feedback: parameter(
                        node.id,
                        "feedback",
                        synth_engine_v2::controller::BipolarValue::new(
                            fx.feedback.as_bipolar().as_f32(),
                        ),
                    )?,
                    delay: ms(fx.delay.as_milliseconds())?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                },
            },
            None,
        ),
        NodeDefinition::EnsembleChorus(fx) => (
            IrNodeKind::EnsembleChorus {
                settings: synth_engine_v2::inserts::EnsembleChorusSettings {
                    rate: hz(fx.rate.as_hertz())?,
                    depth: ms(fx.depth.as_milliseconds())?,
                    base_delay: ms(fx.base_delay.as_milliseconds())?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                    tone: unit(fx.tone.as_normalized().as_f32())?,
                    noise: unit(fx.noise.as_normalized().as_f32())?,
                    stereo_width: unit(fx.stereo_width.as_normalized().as_f32())?,
                    voices: synth_engine_v2::inserts::NodeVoiceCount::new(fx.voices.as_u8()),
                },
            },
            None,
        ),
        NodeDefinition::TransientShaper(fx) => (
            IrNodeKind::TransientShaper {
                settings: synth_engine_v2::inserts::TransientShaperSettings {
                    attack: db(fx.attack.as_decibels())?,
                    sustain: db(fx.sustain.as_decibels())?,
                    sensitivity: norm(fx.sensitivity.as_normalized())?,
                    window: ms(fx.window.as_milliseconds())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::CrossoverSplitter(fx) => (
            IrNodeKind::CrossoverSplitter {
                settings: synth_engine_v2::inserts::CrossoverSplitterSettings {
                    frequency: hz(fx.frequency.as_hertz())?,
                    low_gain: norm(fx.low_gain.as_normalized())?,
                    high_gain: norm(fx.high_gain.as_normalized())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::FrequencyShifter(fx) => (
            IrNodeKind::FrequencyShifter {
                settings: synth_engine_v2::inserts::FrequencyShifterSettings {
                    shift: hz(fx.shift.as_hertz())?,
                    mix: norm(fx.mix.as_normalized())?,
                    mode: norm(fx.mode.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::ModalResonator(fx) => (
            IrNodeKind::ModalResonator {
                settings: synth_engine_v2::inserts::ModalResonatorSettings {
                    base_note: midi_note(fx.base_note.as_u8())?,
                    spread: norm(fx.spread.as_normalized())?,
                    modes: synth_engine_v2::inserts::NodeVoiceCount::new(fx.modes.as_u8()),
                    decay: norm(fx.decay.as_normalized())?,
                    brightness: norm(fx.brightness.as_normalized())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::BbdDelay(fx) => (
            IrNodeKind::BbdDelay {
                settings: synth_engine_v2::inserts::BbdDelaySettings {
                    time: sec(fx.time.as_seconds())?,
                    feedback: norm(fx.feedback.as_normalized())?,
                    tone: norm(fx.tone.as_normalized())?,
                    wow_flutter: norm(fx.wow_flutter.as_normalized())?,
                    clock_noise: norm(fx.clock_noise.as_normalized())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::Reverb(fx) => (
            IrNodeKind::Reverb {
                settings: synth_engine_v2::inserts::ReverbSettings {
                    room_size: norm(fx.room_size.as_normalized())?,
                    pre_delay: sec(fx.pre_delay.as_seconds())?,
                    damping: norm(fx.damping.as_normalized())?,
                    width: norm(fx.width.as_normalized())?,
                    mix: norm(fx.mix.as_normalized())?,
                    decay: norm(fx.decay.as_normalized())?,
                    diffusion: norm(fx.diffusion.as_normalized())?,
                    low_cut: hz(fx.low_cut.as_hertz())?,
                },
            },
            None,
        ),
        NodeDefinition::Chorus(fx) => (
            IrNodeKind::Chorus {
                settings: synth_engine_v2::inserts::ChorusSettings {
                    rate: hz(fx.rate.as_hertz())?,
                    depth: norm(fx.depth.as_normalized())?,
                    mix: norm(fx.mix.as_normalized())?,
                    voices: synth_engine_v2::inserts::NodeVoiceCount::new(parameter(
                        node.id,
                        "voices",
                        u8::try_from(fx.voices.as_u32()),
                    )?),
                },
            },
            None,
        ),
        NodeDefinition::Eq(fx) => (
            IrNodeKind::Eq {
                settings: synth_engine_v2::inserts::EqSettings {
                    low_frequency: hz(fx.low_frequency.as_hertz())?,
                    low_gain: db(fx.low_gain.as_decibels())?,
                    mid_frequency: hz(fx.mid_frequency.as_hertz())?,
                    mid_gain: db(fx.mid_gain.as_decibels())?,
                    mid_q: parameter(
                        node.id,
                        "mid_q",
                        synth_engine_v2::quantities::Resonance::new(fx.mid_q.as_f32()),
                    )?,
                    high_frequency: hz(fx.high_frequency.as_hertz())?,
                    high_gain: db(fx.high_gain.as_decibels())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::Limiter(fx) => (
            IrNodeKind::Limiter {
                settings: synth_engine_v2::inserts::LimiterSettings {
                    ceiling: db(fx.ceiling.as_decibels())?,
                    look_ahead: ms(fx.look_ahead.as_milliseconds())?,
                    release: ms(fx.release.as_milliseconds())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::ReverseGateReverb(fx) => (
            IrNodeKind::ReverseGateReverb {
                settings: synth_engine_v2::inserts::ReverseGateReverbSettings {
                    window: ms(fx.window.as_milliseconds())?,
                    mode: map_reverse_gate_mode(fx.mode),
                    trigger: map_reverse_gate_trigger(fx.trigger),
                    threshold: db(fx.threshold.as_decibels())?,
                    gate_time: ms(fx.gate_time.as_milliseconds())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::GranularFx(fx) => (
            IrNodeKind::GranularFx {
                settings: synth_engine_v2::inserts::GranularFxSettings {
                    buffer: sec(fx.buffer.as_seconds())?,
                    grain_size: ms(fx.grain_size.as_milliseconds())?,
                    density: norm(fx.density.as_normalized())?,
                    position: norm(fx.position.as_normalized())?,
                    pos_spread: norm(fx.pos_spread.as_normalized())?,
                    pitch_spread: norm(fx.pitch_spread.as_normalized())?,
                    pan_spread: norm(fx.pan_spread.as_normalized())?,
                    freeze: fx.freeze,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::ShimmerReverb(fx) => (
            IrNodeKind::ShimmerReverb {
                settings: synth_engine_v2::inserts::ShimmerReverbSettings {
                    room_size: norm(fx.room_size.as_normalized())?,
                    decay: norm(fx.decay.as_normalized())?,
                    damping: norm(fx.damping.as_normalized())?,
                    pre_delay: sec(fx.pre_delay.as_seconds())?,
                    pitch: semi(fx.pitch.as_semitones())?,
                    shimmer: norm(fx.shimmer.as_normalized())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::Convolver(fx) => (
            IrNodeKind::Convolver {
                settings: synth_engine_v2::inserts::ConvolverSettings {
                    ir_type: map_impulse_response(fx.ir_type),
                    mix: norm(fx.mix.as_normalized())?,
                    pre_delay: ms(fx.pre_delay.as_milliseconds())?,
                    decay: parameter(
                        node.id,
                        "decay",
                        synth_engine_v2::inserts::ConvolverDecay::new(fx.decay.as_f32()),
                    )?,
                    brightness: norm(fx.brightness.as_normalized())?,
                    dynamic: norm(fx.dynamic.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::PhaseVocoder(fx) => (
            IrNodeKind::PhaseVocoder {
                settings: synth_engine_v2::inserts::PhaseVocoderSettings {
                    fft_size: map_fft_size(fx.fft_size),
                    mix: norm(fx.mix.as_normalized())?,
                    freeze: fx.freeze,
                    pitch_shift: semi(fx.pitch_shift.as_semitones())?,
                },
            },
            None,
        ),
        NodeDefinition::SpectralBlur(fx) => (
            IrNodeKind::SpectralBlur {
                settings: synth_engine_v2::inserts::SpectralBlurSettings {
                    fft_size: map_fft_size(fx.fft_size),
                    mix: norm(fx.mix.as_normalized())?,
                    freeze: fx.freeze,
                    blur_time: norm(fx.blur_time.as_normalized())?,
                    blur_freq: norm(fx.blur_freq.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::Vocoder(fx) => (
            IrNodeKind::Vocoder {
                settings: synth_engine_v2::inserts::VocoderSettings {
                    order: norm(fx.order.as_normalized())?,
                    window_size: ms(fx.window_size.as_milliseconds())?,
                    mix: norm(fx.mix.as_normalized())?,
                },
            },
            None,
        ),
        NodeDefinition::MidSide(fx) => (
            IrNodeKind::MidSide {
                width: unit(fx.width.as_normalized().as_f32())?,
                mid_gain: parameter(
                    node.id,
                    "mid_gain",
                    synth_engine_v2::quantities::Gain::new(
                        10.0_f32.powf(fx.mid_gain.as_decibels().as_f32() / 20.0),
                    ),
                )?,
                side_gain: parameter(
                    node.id,
                    "side_gain",
                    synth_engine_v2::quantities::Gain::new(
                        10.0_f32.powf(fx.side_gain.as_decibels().as_f32() / 20.0),
                    ),
                )?,
                rotation: parameter(
                    node.id,
                    "rotation",
                    synth_engine_v2::controller::BipolarValue::new(
                        fx.rotation.as_bipolar().as_f32(),
                    ),
                )?,
                mix: unit(fx.mix.as_normalized().as_f32())?,
            },
            None,
        ),
        NodeDefinition::TiltEq(fx) => (
            IrNodeKind::TiltEq {
                tilt: parameter(
                    node.id,
                    "tilt",
                    synth_engine_v2::controller::BipolarValue::new(fx.tilt.as_bipolar().as_f32()),
                )?,
                center: parameter(
                    node.id,
                    "center_freq",
                    CutoffFrequency::new(fx.center_freq.as_hertz().as_f32()),
                )?,
                mix: unit(fx.mix.as_normalized().as_f32())?,
            },
            None,
        ),
        NodeDefinition::Distortion(fx) => {
            let drive = unit(fx.drive.as_normalized().as_f32())?;
            let tone = unit(fx.tone.as_normalized().as_f32())?;
            let mix = unit(fx.mix.as_normalized().as_f32())?;
            use synth_project_v2::choices::DistortionMode;
            let kind = match fx.mode {
                DistortionMode::SoftClip => IrNodeKind::Distortion { drive, tone, mix },
                DistortionMode::HardClip => IrNodeKind::HardClipDistortion { drive, tone, mix },
                DistortionMode::Tube => IrNodeKind::TubeDistortion { drive, tone, mix },
                DistortionMode::Foldback => IrNodeKind::FoldbackDistortion { drive, tone, mix },
                DistortionMode::VariableClip => IrNodeKind::VariableDistortion { drive, tone, mix },
                DistortionMode::Bitcrush => IrNodeKind::BitcrushDistortion {
                    drive,
                    tone,
                    mix,
                    bit_depth: parameter(
                        node.id,
                        "bit_depth",
                        synth_engine_v2::quantities::BitDepth::new(fx.bit_depth.as_f32()),
                    )?,
                },
            };
            let dormant = if fx.mode == DistortionMode::Bitcrush {
                None
            } else {
                Some("bit_depth")
            };
            (kind, dormant)
        }
        NodeDefinition::Delay(fx) => {
            let mode = match fx.mode {
                synth_project_v2::choices::DelayMode::Mono => {
                    synth_engine_v2::inserts::DelayMode::Mono
                }
                synth_project_v2::choices::DelayMode::Stereo => {
                    synth_engine_v2::inserts::DelayMode::Stereo
                }
                synth_project_v2::choices::DelayMode::PingPong => {
                    synth_engine_v2::inserts::DelayMode::PingPong
                }
            };
            (
                IrNodeKind::Delay {
                    mode,
                    sync_division: fx
                        .tempo_sync
                        .then(|| {
                            parameter(
                                node.id,
                                "sync_division",
                                synth_engine_v2::quantities::BeatDivision::new(
                                    fx.sync_division.as_f32(),
                                ),
                            )
                        })
                        .transpose()?,
                    time_left: parameter(
                        node.id,
                        "time_left",
                        DelayTime::new(fx.time_left.as_seconds().as_f32()),
                    )?,
                    time_right: parameter(
                        node.id,
                        "time_right",
                        DelayTime::new(fx.time_right.as_seconds().as_f32()),
                    )?,
                    feedback: parameter(
                        node.id,
                        "feedback",
                        DelayFeedback::new(fx.feedback.as_normalized().as_f32()),
                    )?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                    tone: unit(fx.high_cut_position.as_normalized().as_f32())?,
                },
                (!fx.tempo_sync).then_some("sync_division"),
            )
        }
        NodeDefinition::Compressor(fx) => {
            let cutoff = fx.sidechain_filter.as_hertz().as_f32();
            let (detector, dormant) = if fx.sidechain_enabled {
                (
                    CompressorDetector::External {
                        cutoff: parameter(
                            node.id,
                            "sidechain_filter",
                            CutoffFrequency::new(cutoff),
                        )?,
                    },
                    None,
                )
            } else {
                (CompressorDetector::Internal, Some("sidechain_filter"))
            };
            let settings = parameter(
                node.id,
                "compressor settings",
                CompressorSettings::new(
                    db(fx.threshold.as_decibels())?,
                    ratio(fx.ratio.as_ratio())?,
                    ms(fx.attack.as_milliseconds())?,
                    ms(fx.release.as_milliseconds())?,
                    db(fx.makeup.as_decibels())?,
                    unit(fx.mix.as_normalized().as_f32())?,
                    detector,
                ),
            )?;
            (IrNodeKind::Compressor { settings }, dormant)
        }
        NodeDefinition::Oscilloscope(_)
        | NodeDefinition::SpectrumAnalyzer(_)
        | NodeDefinition::LevelMeter(_) => (IrNodeKind::StereoMonitor, None),
        _ => return Err(unsupported(node.id, "effect node kind")),
    })
}
fn count(values: &[usize]) -> Result<u32> {
    let total = values
        .iter()
        .try_fold(0_usize, |n, v| n.checked_add(*v))
        .ok_or(Fault::Overflow("effect source count"))?;
    u32::try_from(total).map_err(|_| Fault::Overflow("effect source count"))
}
fn external_compressors(instance: &InstrumentInstance) -> impl Iterator<Item = NodeId> + '_ {
    instance.channel.inserts.nodes.iter().filter_map(|node| {
        matches!(&node.definition, NodeDefinition::Compressor(settings) if settings.sidechain_enabled)
            .then_some(node.id)
    })
}

pub(super) fn detector_edge_count(instance: &InstrumentInstance) -> usize {
    if instance.performance.sidechain.is_some() {
        external_compressors(instance).count()
    } else {
        0
    }
}

pub(super) fn connect_detectors(
    mut builder: GraphIrBuilder,
    snapshot: &ProjectSnapshot,
    instance: &InstrumentInstance,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
) -> Result<GraphIrBuilder> {
    use synth_project_v2::document::{AudioTapOwner, TapPosition};
    let Some(tap) = &instance.performance.sidechain else {
        return Ok(builder);
    };
    if external_compressors(instance).next().is_none() {
        return Ok(builder);
    }
    let ns = namespace(snapshot);
    let output = match tap.owner {
        AudioTapOwner::Channel(channel) => {
            let source = snapshot
                .document()
                .data()
                .instruments
                .iter()
                .find(|other| other.channel.id == channel)
                .ok_or_else(|| unsupported(channel, "sidechain channel source"))?;
            let at_role = |role| -> Result<CoreNode> {
                derived
                    .get(&checked(DerivedNodeIdentity::new(role))?)
                    .copied()
                    .ok_or_else(|| {
                        unsupported(channel, "sidechain channel outside the compiled graph")
                    })
            };
            let pre_effects = || -> Result<CoreNode> {
                at_role(DerivedNodeRole::InstanceTrim {
                    owner: checked(LogicalInstrumentIdentity::new(ns, source.id.as_u64()))?,
                })
            };
            match tap.position {
                TapPosition::PreEffects => pre_effects()?,
                TapPosition::PostEffects | TapPosition::PreFader => {
                    if let Some(last) = source.channel.insert_order.last() {
                        *authored
                            .get(last)
                            .ok_or_else(|| unsupported(*last, "sidechain terminal insert"))?
                    } else {
                        pre_effects()?
                    }
                }
                TapPosition::PostFader => at_role(DerivedNodeRole::ChannelMix {
                    owner: checked(LogicalChannelIdentity::new(ns, channel.as_u64()))?,
                })?,
            }
        }
        AudioTapOwner::Bus(bus) if bus == snapshot.document().data().master.id => {
            return Err(unsupported(
                bus,
                "master sidechain would feed an instrument output back into its own detector",
            ));
        }
        AudioTapOwner::Bus(bus_id) => {
            let bus = snapshot
                .document()
                .data()
                .returns
                .iter()
                .find(|other| other.id == bus_id)
                .ok_or_else(|| unsupported(bus_id, "sidechain return bus source"))?;
            let owner = checked(LogicalBusIdentity::new(ns, bus.id.as_u64()))?;
            let at_role = |role| -> Result<CoreNode> {
                derived
                    .get(&checked(DerivedNodeIdentity::new(role))?)
                    .copied()
                    .ok_or_else(|| {
                        unsupported(bus_id, "sidechain return bus outside the compiled graph")
                    })
            };
            let pre_effects =
                || -> Result<CoreNode> { at_role(DerivedNodeRole::ReturnInputSum { owner }) };
            match tap.position {
                TapPosition::PreEffects => pre_effects()?,
                TapPosition::PostEffects | TapPosition::PreFader => {
                    if let Some(last) = bus.effect_order.last() {
                        *authored
                            .get(last)
                            .ok_or_else(|| unsupported(*last, "sidechain return terminal effect"))?
                    } else {
                        pre_effects()?
                    }
                }
                TapPosition::PostFader => at_role(DerivedNodeRole::ReturnMix { owner })?,
            }
        }
    };
    for compressor in external_compressors(instance) {
        let target = authored
            .get(&compressor)
            .ok_or_else(|| unsupported(compressor, "sidechain detector"))?;
        builder = builder.connect(
            (output, PortId::FIRST),
            (*target, PortId::new(1)),
            SignalDomain::Audio,
        );
    }
    Ok(builder)
}

pub(super) fn source_budget(
    snapshot: &ProjectSnapshot,
    instance: &InstrumentInstance,
    limits: &NativeLimits,
) -> Result<EdgeCount> {
    let voice = &instance.patch.graph;
    let channel = &instance.channel.inserts;
    let master = &snapshot.document().data().master.effects;
    let required = NodeCount::measured(count(&[
        voice.nodes.len(),
        channel.nodes.len(),
        master.nodes.len(),
    ])?);
    if required > limits.graph_nodes {
        return Err(Fault::Graph {
            required,
            limit: limits.graph_nodes,
        });
    }
    // Each ordered effect introduces one input edge in addition to the original
    // derived chain. Authored effect cables also count, even though unqualified.
    let extra = EdgeCount::measured(count(&[
        channel.edges.len(),
        detector_edge_count(instance),
        master.edges.len(),
        channel.nodes.len(),
        master.nodes.len(),
    ])?);
    let required = EdgeCount::measured(count(&[
        voice.edges.len(),
        usize::try_from(extra.get()).map_err(|_| Fault::Overflow("effect edges"))?,
    ])?);
    if required > limits.graph_edges {
        return Err(Fault::GraphEdges {
            required,
            limit: limits.graph_edges,
        });
    }
    Ok(extra)
}
#[derive(Debug)]
struct ReadyEffect {
    source: NodeId,
    identity: LogicalNodeIdentity,
    kind: IrNodeKind,
}
#[derive(Debug)]
#[must_use]
pub(super) struct PreparedChain {
    effects: Vec<ReadyEffect>,
    scope: ExecutionScope,
    dormant: Vec<Disposition>,
}
impl PreparedChain {
    pub(super) fn prepare(
        graph: &GraphDefinition,
        order: &[NodeId],
        scope: ExecutionScope,
        ns: CoreNamespace,
    ) -> Result<Self> {
        if !graph.edges.is_empty() || graph.output.is_some() {
            return Err(unsupported(graph.id, "effect graph topology"));
        }
        if order
            .iter()
            .enumerate()
            .any(|(i, id)| order.iter().take(i).any(|old| old == id))
            || order
                .iter()
                .any(|id| !graph.nodes.iter().any(|node| node.id == *id))
            || graph.nodes.iter().any(|node| !order.contains(&node.id))
        {
            return Err(unsupported(graph.id, "effect order"));
        }
        let quote = EffectStorageQuote::for_entries(SourceStorageEntries::new(order.len()))?;
        let mut effects = source_storage::reserve(quote.entries, "prepared effects")?;
        let mut dormant = source_storage::reserve(quote.entries, "dormant effect fields")?;
        for id in order {
            let node = graph
                .nodes
                .iter()
                .rev()
                .find(|node| node.id == *id)
                .ok_or_else(|| unsupported(*id, "effect binding"))?;
            let (kind, fields) = kind(node)?;
            if let Some(field) = fields {
                source_storage::push(
                    &mut dormant,
                    Disposition::DormantEffectField { node: *id, field },
                    "dormant effect fields",
                )?;
            }
            source_storage::push(
                &mut effects,
                ReadyEffect {
                    source: *id,
                    identity: checked(LogicalNodeIdentity::new(ns, id.as_u64()))?,
                    kind,
                },
                "prepared effects",
            )?;
        }
        Ok(Self {
            effects,
            scope,
            dormant,
        })
    }
    #[cfg(test)]
    pub(super) fn storage_backing_bytes(
        &self,
    ) -> Result<synth_project_v2::authoring::recording::RuntimeBytes> {
        source_storage::add(
            source_storage::bytes::<ReadyEffect>(
                SourceStorageEntries::new(self.effects.capacity()),
                "prepared effects",
            )?,
            source_storage::bytes::<Disposition>(
                SourceStorageEntries::new(self.dormant.capacity()),
                "dormant effect fields",
            )?,
        )
    }
    pub(super) fn dispositions(&self) -> &[Disposition] {
        &self.dormant
    }
    pub(super) fn emit(
        &self,
        mut builder: GraphIrBuilder,
        mut previous: CoreNode,
        next: &mut u32,
        authored: &mut NativeBindings<NodeId, CoreNode>,
    ) -> Result<(GraphIrBuilder, CoreNode)> {
        for effect in &self.effects {
            let id = CoreNode::new(*next);
            *next = next
                .checked_add(1)
                .ok_or(Fault::Overflow("effect node address"))?;
            if authored.insert(effect.source, id)?.is_some() {
                return Err(unsupported(effect.source, "duplicate executable identity"));
            }
            builder = builder
                .logical_node(id, effect.identity, effect.kind, self.scope)
                .connect(
                    (previous, PortId::FIRST),
                    (id, PortId::FIRST),
                    SignalDomain::Audio,
                );
            previous = id;
        }
        Ok((builder, previous))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(super) struct EffectStorageQuote {
    pub(super) entries: SourceStorageEntries,
    pub(super) backing: synth_project_v2::authoring::recording::RuntimeBytes,
}
impl EffectStorageQuote {
    pub(super) fn for_entries(entries: SourceStorageEntries) -> Result<Self> {
        Ok(Self {
            entries,
            backing: source_storage::add(
                source_storage::bytes::<ReadyEffect>(entries, "prepared effects")?,
                source_storage::bytes::<Disposition>(entries, "dormant effect fields")?,
            )?,
        })
    }
}
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_effects_original.rs"]
mod original;
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_effect_storage_tests.rs"]
mod storage_tests;
