//! Real V1 values, independently read back from typed canonical configurations.
use serde::{Serialize, de::DeserializeOwned};
use serde_json::json;
use synth_core::{AudioEffect, ModuleDescriptor, ModuleParam, PolyModule, params::*};
use synth_modules::{self as legacy, effects};
use synth_project_v2::{
    authoring::native_parameters::{NativeParameterError, convert_native_parameters},
    graph::NodeDefinition,
    identity::NodeId,
};

const KINDS: [ModuleType; 18] = [
    ModuleType::Amplifier,
    ModuleType::AudioInput,
    ModuleType::Chorus,
    ModuleType::Compressor,
    ModuleType::Delay,
    ModuleType::Distortion,
    ModuleType::Envelope,
    ModuleType::Eq,
    ModuleType::Filter,
    ModuleType::Lfo,
    ModuleType::Limiter,
    ModuleType::Mixer,
    ModuleType::Mseg,
    ModuleType::Noise,
    ModuleType::Oscillator,
    ModuleType::Reverb,
    ModuleType::StereoOutput,
    ModuleType::WavetableOsc,
];
fn owner() -> NodeId {
    NodeId::try_from(9_u64).unwrap()
}
enum Legacy {
    Module(Box<dyn PolyModule>),
    Effect(Box<dyn AudioEffect>),
}
impl Legacy {
    fn new(kind: ModuleType) -> Self {
        match kind {
            ModuleType::Amplifier => Self::Module(Box::new(legacy::Amplifier::new())),
            ModuleType::AudioInput => Self::Module(Box::new(legacy::AudioInput::new())),
            ModuleType::Envelope => Self::Module(Box::new(legacy::Envelope::new())),
            ModuleType::Filter => Self::Module(Box::new(legacy::Filter::new())),
            ModuleType::Lfo => Self::Module(Box::new(legacy::Lfo::new())),
            ModuleType::Mixer => Self::Module(Box::new(legacy::Mixer::new())),
            ModuleType::Mseg => Self::Module(Box::new(legacy::Mseg::new())),
            ModuleType::Noise => Self::Module(Box::new(legacy::NoiseGenerator::new())),
            ModuleType::Oscillator => Self::Module(Box::new(legacy::Oscillator::new())),
            ModuleType::StereoOutput => Self::Module(Box::new(legacy::StereoOutput::new())),
            ModuleType::WavetableOsc => Self::Module(Box::new(legacy::WavetableOsc::new())),
            ModuleType::Chorus => Self::Effect(Box::new(effects::Chorus::new())),
            ModuleType::Compressor => Self::Effect(Box::new(effects::Compressor::new())),
            ModuleType::Delay => Self::Effect(Box::new(effects::Delay::new())),
            ModuleType::Distortion => Self::Effect(Box::new(effects::Distortion::new())),
            ModuleType::Eq => Self::Effect(Box::new(effects::Eq::new())),
            ModuleType::Limiter => Self::Effect(Box::new(effects::Limiter::new())),
            ModuleType::Reverb => Self::Effect(Box::new(effects::Reverb::new())),
            _ => panic!("not a reference-free legacy oracle"),
        }
    }
    fn descriptor(&self) -> ModuleDescriptor {
        match self {
            Self::Module(value) => value.descriptor(),
            Self::Effect(value) => value.descriptor(),
        }
    }
    fn params(&self) -> Vec<Param> {
        match self {
            Self::Module(value) => value.get_params(),
            Self::Effect(value) => value.get_params(),
        }
    }
    fn set(&mut self, parameter: Param) {
        match self {
            Self::Module(value) => value.set_param(parameter),
            Self::Effect(value) => value.set_param(parameter),
        }
    }
    /// Read actual dormant MSEG state without activating or resetting it.
    fn materialize(&mut self, kind: ModuleType) -> Vec<Param> {
        let mut result = self.params();
        if kind == ModuleType::Mseg {
            result.retain(|parameter| {
                !matches!(
                    parameter,
                    Param::Mseg(
                        MsegParam::SegmentTime(..)
                            | MsegParam::SegmentLevel(..)
                            | MsegParam::SegmentCurve(..)
                    )
                )
            });
            let Self::Module(module) = self else {
                unreachable!()
            };
            for slot in 0..16_u8 {
                for template in [
                    Param::Mseg(MsegParam::SegmentTime(slot, synth_core::Seconds::ZERO)),
                    Param::Mseg(MsegParam::SegmentLevel(
                        slot,
                        synth_core::NormalizedValue::MIN,
                    )),
                    Param::Mseg(MsegParam::SegmentCurve(
                        slot,
                        synth_core::BipolarValue::CENTER,
                    )),
                ] {
                    let raw = module.get_param(&template).unwrap();
                    assert!(raw.is_finite());
                    let parameter = template.with_f32(raw);
                    assert_eq!(parameter.as_f32().to_bits(), raw.to_bits());
                    result.push(parameter);
                }
            }
        }
        result
    }
}
/// Refuse any normalization by the reverse reader itself. In particular a
/// normalized V1 wrapper must not hide a mistaken larger canonical value.
fn exact<T: Serialize + DeserializeOwned>(value: impl Serialize) -> T {
    let source = serde_json::to_value(value).unwrap();
    let result: T = serde_json::from_value(source.clone()).unwrap();
    assert_eq!(
        serde_json::to_string(&serde_json::to_value(&result).unwrap()).unwrap(),
        serde_json::to_string(&source).unwrap()
    );
    result
}
/// Independent concrete field reads: no forward table or field inventory.
fn read(configuration: &NodeDefinition) -> Vec<Param> {
    match configuration {
        NodeDefinition::Amplifier(v) => vec![
            Param::Amplifier(AmplifierParam::Level(exact(v.level))),
            Param::Amplifier(AmplifierParam::Pan(exact(v.pan))),
            Param::Amplifier(AmplifierParam::CvBipolar(v.cv_bipolar)),
        ],
        NodeDefinition::AudioInput(v) => {
            vec![Param::Amplifier(AmplifierParam::Level(exact(v.level)))]
        }
        NodeDefinition::Envelope(v) => vec![
            Param::Envelope(EnvelopeParam::Attack(exact(v.attack))),
            Param::Envelope(EnvelopeParam::Decay(exact(v.decay))),
            Param::Envelope(EnvelopeParam::Sustain(exact(v.sustain))),
            Param::Envelope(EnvelopeParam::Release(exact(v.release))),
            Param::Envelope(EnvelopeParam::TimeScale(exact(v.time_scale))),
            Param::Envelope(EnvelopeParam::VelocitySensitivity(exact(
                v.velocity_sensitivity,
            ))),
            Param::Envelope(EnvelopeParam::AttackCurve(exact(v.attack_curve))),
            Param::Envelope(EnvelopeParam::DecayCurve(exact(v.decay_curve))),
            Param::Envelope(EnvelopeParam::ReleaseCurve(exact(v.release_curve))),
        ],
        NodeDefinition::Filter(v) => vec![
            Param::Filter(FilterParam::Mode(v.mode)),
            Param::Filter(FilterParam::Cutoff(exact(v.cutoff))),
            Param::Filter(FilterParam::Resonance(exact(v.resonance))),
            Param::Filter(FilterParam::KeyTracking(exact(v.key_tracking))),
            Param::Filter(FilterParam::Drive(exact(v.drive))),
            Param::Filter(FilterParam::EnvAmount(exact(v.envelope_amount))),
            Param::Filter(FilterParam::CutoffMod(exact(v.cutoff_mod))),
            Param::Filter(FilterParam::Model(v.model)),
            Param::Filter(FilterParam::Morph(exact(v.morph))),
        ],
        NodeDefinition::Lfo(v) => vec![
            Param::Lfo(LfoParam::Waveform(v.waveform)),
            Param::Lfo(LfoParam::Rate(exact(v.rate))),
            Param::Lfo(LfoParam::Depth(exact(v.depth))),
            Param::Lfo(LfoParam::Phase(exact(v.phase))),
            Param::Lfo(LfoParam::TempoSync(v.tempo_sync)),
            Param::Lfo(LfoParam::SyncDivision(exact(v.sync_division))),
            Param::Lfo(LfoParam::Retrigger(v.retrigger)),
        ],
        NodeDefinition::Noise(v) => vec![
            Param::Noise(NoiseParam::Type(v.noise_type)),
            Param::Noise(NoiseParam::Level(exact(v.level))),
        ],
        NodeDefinition::Oscillator(v) => vec![
            Param::Oscillator(OscillatorParam::Waveform(v.waveform)),
            Param::Oscillator(OscillatorParam::Frequency(exact(v.frequency))),
            Param::Oscillator(OscillatorParam::Detune(exact(v.detune))),
            Param::Oscillator(OscillatorParam::Octave(exact(v.octave))),
            Param::Oscillator(OscillatorParam::PulseWidth(exact(v.pulse_width))),
            Param::Oscillator(OscillatorParam::Level(exact(v.level))),
            Param::Oscillator(OscillatorParam::Phase(exact(v.phase))),
            Param::Oscillator(OscillatorParam::FmMode(v.fm_mode)),
            Param::Oscillator(OscillatorParam::FmAmount(exact(v.fm_amount))),
            Param::Oscillator(OscillatorParam::UnisonVoices(exact(v.unison_voices))),
            Param::Oscillator(OscillatorParam::UnisonDetune(exact(v.unison_detune))),
            Param::Oscillator(OscillatorParam::UnisonSpread(exact(v.unison_spread))),
            Param::Oscillator(OscillatorParam::UnisonPhaseRandom(exact(
                v.unison_phase_random,
            ))),
            Param::Oscillator(OscillatorParam::CrossModAmount(exact(v.cross_mod_amount))),
            Param::Oscillator(OscillatorParam::AntiAlias(v.anti_alias)),
            Param::Oscillator(OscillatorParam::GlideTime(exact(v.glide_time))),
        ],
        NodeDefinition::WavetableOscillator(v) => vec![
            Param::WavetableOsc(WavetableParam::Table(v.table)),
            Param::WavetableOsc(WavetableParam::Position(exact(v.position))),
            Param::WavetableOsc(WavetableParam::Detune(exact(v.detune))),
            Param::WavetableOsc(WavetableParam::Octave(v.octave)),
            Param::WavetableOsc(WavetableParam::Level(exact(v.level))),
            Param::WavetableOsc(WavetableParam::GlideTime(exact(v.glide_time))),
        ],
        NodeDefinition::Chorus(v) => vec![
            Param::Chorus(ChorusParam::Rate(exact(v.rate))),
            Param::Chorus(ChorusParam::Depth(exact(v.depth))),
            Param::Chorus(ChorusParam::Mix(exact(v.mix))),
            Param::Chorus(ChorusParam::Voices(exact(v.voices))),
        ],
        NodeDefinition::Compressor(v) => vec![
            Param::Compressor(CompressorParam::Threshold(exact(v.threshold))),
            Param::Compressor(CompressorParam::Ratio(exact(v.ratio))),
            Param::Compressor(CompressorParam::Attack(exact(v.attack))),
            Param::Compressor(CompressorParam::Release(exact(v.release))),
            Param::Compressor(CompressorParam::Makeup(exact(v.makeup))),
            Param::Compressor(CompressorParam::Mix(exact(v.mix))),
            Param::Compressor(CompressorParam::SidechainEnabled(v.sidechain_enabled)),
            Param::Compressor(CompressorParam::SidechainFilter(exact(v.sidechain_filter))),
        ],
        NodeDefinition::Delay(v) => vec![
            Param::Delay(DelayParam::Mode(v.mode)),
            Param::Delay(DelayParam::TimeLeft(exact(v.time_left))),
            Param::Delay(DelayParam::TimeRight(exact(v.time_right))),
            Param::Delay(DelayParam::Feedback(exact(v.feedback))),
            Param::Delay(DelayParam::Mix(exact(v.mix))),
            Param::Delay(DelayParam::Damping(exact(v.high_cut_position))),
            Param::Delay(DelayParam::TempoSync(v.tempo_sync)),
            Param::Delay(DelayParam::SyncDivision(exact(v.sync_division))),
        ],
        NodeDefinition::Distortion(v) => vec![
            Param::Distortion(DistortionParam::Mode(v.mode)),
            Param::Distortion(DistortionParam::Drive(exact(v.drive))),
            Param::Distortion(DistortionParam::Tone(exact(v.tone))),
            Param::Distortion(DistortionParam::Mix(exact(v.mix))),
            Param::Distortion(DistortionParam::BitDepth(exact(v.bit_depth))),
        ],
        NodeDefinition::Eq(v) => vec![
            Param::Eq(EqParam::LowFreq(exact(v.low_frequency))),
            Param::Eq(EqParam::LowGain(exact(v.low_gain))),
            Param::Eq(EqParam::MidFreq(exact(v.mid_frequency))),
            Param::Eq(EqParam::MidGain(exact(v.mid_gain))),
            Param::Eq(EqParam::MidQ(exact(v.mid_q))),
            Param::Eq(EqParam::HighFreq(exact(v.high_frequency))),
            Param::Eq(EqParam::HighGain(exact(v.high_gain))),
            Param::Eq(EqParam::Mix(exact(v.mix))),
        ],
        NodeDefinition::Limiter(v) => vec![
            Param::Limiter(LimiterParam::Ceiling(exact(v.ceiling))),
            Param::Limiter(LimiterParam::LookAhead(exact(v.look_ahead))),
            Param::Limiter(LimiterParam::Release(exact(v.release))),
            Param::Limiter(LimiterParam::Mix(exact(v.mix))),
        ],
        NodeDefinition::Reverb(v) => vec![
            Param::Reverb(ReverbParam::RoomSize(exact(v.room_size))),
            Param::Reverb(ReverbParam::PreDelay(exact(v.pre_delay))),
            Param::Reverb(ReverbParam::Damping(exact(v.damping))),
            Param::Reverb(ReverbParam::Width(exact(v.width))),
            Param::Reverb(ReverbParam::Mix(exact(v.mix))),
            Param::Reverb(ReverbParam::Decay(exact(v.decay))),
            Param::Reverb(ReverbParam::Diffusion(exact(v.diffusion))),
            Param::Reverb(ReverbParam::LowCut(exact(v.low_cut))),
        ],
        NodeDefinition::Mixer(v) => vec![
            Param::Mixer(MixerParam::Master(exact(v.master))),
            Param::Mixer(MixerParam::Mute(v.mute)),
            Param::Mixer(MixerParam::Limit(v.limiter_enabled)),
            Param::Mixer(MixerParam::Input1(exact(v.input_levels[0]))),
            Param::Mixer(MixerParam::Input2(exact(v.input_levels[1]))),
            Param::Mixer(MixerParam::Input3(exact(v.input_levels[2]))),
            Param::Mixer(MixerParam::Input4(exact(v.input_levels[3]))),
            Param::Mixer(MixerParam::Input5(exact(v.input_levels[4]))),
            Param::Mixer(MixerParam::Input6(exact(v.input_levels[5]))),
            Param::Mixer(MixerParam::Input7(exact(v.input_levels[6]))),
            Param::Mixer(MixerParam::Input8(exact(v.input_levels[7]))),
        ],
        NodeDefinition::StereoOutput(v) => vec![
            Param::Mixer(MixerParam::Master(exact(v.level))),
            Param::Mixer(MixerParam::Mute(v.mute)),
            Param::Mixer(MixerParam::Limit(v.limiter_enabled)),
            Param::Mixer(MixerParam::Dither(v.dither)),
            Param::Amplifier(AmplifierParam::Pan(exact(v.pan))),
        ],
        NodeDefinition::Mseg(v) => {
            let mut result = vec![
                Param::Mseg(MsegParam::SegmentCount(v.active_count().as_u8())),
                Param::Mseg(MsegParam::SustainSegment(v.sustain_segment().as_u8())),
                Param::Mseg(MsegParam::LoopStart(v.loop_start().as_u8())),
                Param::Mseg(MsegParam::LoopEnd(v.loop_end().as_u8())),
                Param::Mseg(MsegParam::LoopEnabled(v.loop_enabled())),
                Param::Mseg(MsegParam::TimeScale(exact(v.time_scale()))),
            ];
            for segment in v.segments() {
                result.push(Param::Mseg(MsegParam::SegmentTime(
                    segment.slot.as_u8(),
                    exact(segment.time),
                )));
                result.push(Param::Mseg(MsegParam::SegmentLevel(
                    segment.slot.as_u8(),
                    exact(segment.level),
                )));
                result.push(Param::Mseg(MsegParam::SegmentCurve(
                    segment.slot.as_u8(),
                    exact(segment.curve),
                )));
            }
            result
        }
        _ => panic!("not a reference-free configuration"),
    }
}
fn check(kind: ModuleType, source: &[Param]) -> NodeDefinition {
    let configuration = convert_native_parameters(owner(), kind, source)
        .unwrap_or_else(|error| panic!("{kind:?}: {error}"));
    let restored = read(&configuration);
    assert_eq!(restored.len(), source.len(), "{kind:?}");
    for original in source {
        let matches: Vec<_> = restored
            .iter()
            .filter(|value| value.same_kind(original))
            .collect();
        assert_eq!(matches.len(), 1, "{kind:?}: {original:?}");
        assert_eq!(
            serde_json::to_string(matches[0]).unwrap(),
            serde_json::to_string(&canonical_zero(*original)).unwrap(),
            "{kind:?}: {original:?}"
        );
    }
    configuration
}
/// Existing canonical zero policy, independent of the forward assignment table.
fn canonical_zero(parameter: Param) -> Param {
    match parameter {
        Param::Oscillator(
            OscillatorParam::Detune(_)
            | OscillatorParam::Octave(_)
            | OscillatorParam::UnisonDetune(_),
        )
        | Param::WavetableOsc(WavetableParam::Detune(_)) => parameter,
        _ if parameter.as_f32().to_bits() == (-0.0_f32).to_bits() => parameter.with_f32(0.0),
        _ => parameter,
    }
}
/// Recorded floating leaves represent binary32 source quantities. Normalize
/// their JSON parser's wider intermediate, preserving sign and rejecting
/// non-finite values or nonzero values that disappear during narrowing.
fn recorded_binary32(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Number(number) if number.is_f64() => {
            let raw = number.as_f64().unwrap();
            let narrow: f32 = serde_json::from_value(value.clone()).unwrap();
            assert!(narrow.is_finite() && (raw == 0.0 || narrow != 0.0));
            *value = json!(narrow);
        }
        serde_json::Value::Array(values) => {
            for value in values {
                recorded_binary32(value);
            }
        }
        serde_json::Value::Object(values) => {
            for value in values.values_mut() {
                recorded_binary32(value);
            }
        }
        _ => {}
    }
}
#[test]
fn every_actual_reference_free_constructor_has_complete_exact_canonical_reconstruction() {
    let mut snapshots = Vec::new();
    for kind in KINDS {
        let mut legacy = Legacy::new(kind);
        let descriptor = legacy.descriptor();
        let mut source = legacy.materialize(kind);
        let mut ordered = source.clone();
        ordered.sort_by_cached_key(|parameter| {
            serde_json::to_string(&parameter.with_f32(0.0)).unwrap()
        });
        let differences: std::collections::BTreeMap<_, _> = descriptor.parameters.iter().filter_map(|field| {
            let actual = source.iter().find(|parameter| parameter.same_kind(&field.id))?;
            (actual.as_f32().to_bits() != field.id.as_f32().to_bits() || actual.as_f32().to_bits() != field.range.default.to_bits()).then(|| (field.type_id.clone(), json!({"constructor":actual,"descriptor_id":field.id,"descriptor_range_default":field.range.default})))
        }).collect();
        snapshots.push(json!({"kind":descriptor.type_id.as_str(), "parameters":ordered,"descriptor_default_differences":differences}));
        let original = check(kind, &source);
        source.reverse();
        let reversed = check(kind, &source);
        assert_eq!(
            serde_json::to_string(&original).unwrap(),
            serde_json::to_string(&reversed).unwrap()
        );
    }
    let mut recorded: serde_json::Value = serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/native-parameter-defaults.json"
    ))
    .unwrap();
    assert_eq!(recorded["format_version"], 1);
    assert_eq!(
        recorded
            .as_object()
            .unwrap()
            .keys()
            .map(String::as_str)
            .collect::<std::collections::BTreeSet<_>>(),
        ["format_version", "scope", "source", "modules"]
            .into_iter()
            .collect()
    );
    recorded_binary32(&mut recorded["modules"]);
    assert_eq!(
        serde_json::to_string(&snapshots).unwrap(),
        serde_json::to_string(&recorded["modules"]).unwrap()
    );
}

#[test]
fn live_oracle_catalogue_covers_every_retained_reference_free_kind() {
    let inventory: serde_json::Value = serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/module-parameter-fields.json"
    ))
    .unwrap();
    let expected: std::collections::BTreeSet<_> = inventory["modules"]
        .as_object()
        .unwrap()
        .iter()
        .filter(|(kind, value)| {
            value["disposition"] == "retained"
                && !["script", "audio_script", "sampler", "mod_matrix"].contains(&kind.as_str())
        })
        .map(|(kind, _)| kind.clone())
        .collect();
    let actual: std::collections::BTreeSet<_> = KINDS
        .into_iter()
        .map(|kind| Legacy::new(kind).descriptor().type_id.as_str().to_owned())
        .collect();
    assert_eq!(actual, expected);
}
#[test]
fn every_descriptor_choice_boolean_boundary_and_interior_value_reconstructs_its_actual_effective_state()
 {
    let mut observed = 0;
    let mut field_count = 0;
    let mut choice_count = 0;
    for kind in KINDS {
        let descriptor = Legacy::new(kind).descriptor();
        for field in descriptor.parameters {
            field_count += 1;
            let mut values = field.choices.as_ref().map_or_else(
                || {
                    vec![
                        field.range.min,
                        field.range.max,
                        field.range.min + (field.range.max - field.range.min) * 0.375,
                    ]
                },
                |choices| {
                    (0..choices.len())
                        .map(|index| f32::from(u16::try_from(index).unwrap()))
                        .collect()
                },
            );
            choice_count += field.choices.as_ref().map_or(0, Vec::len);
            if field.choices.is_none() && field.range.min <= 0.0 && field.range.max >= 0.0 {
                values.push(-0.0);
            }
            for raw in values {
                let mut source = Legacy::new(kind);
                source.set(field.id.with_f32(raw));
                let materialized = source.materialize(kind);
                if field.choices.is_some() {
                    let actual = materialized
                        .iter()
                        .find(|value| value.same_kind(&field.id))
                        .unwrap();
                    let requested = field.choice_for_value(raw).unwrap();
                    assert_eq!(
                        field.choice_for_value(actual.as_f32()).unwrap().id,
                        requested.id
                    );
                }
                check(kind, &materialized);
                observed += 1;
            }
        }
    }
    assert!(
        observed > 500,
        "unexpectedly small descriptor corpus: {observed}"
    );
    println!(
        "native_value_corpus kinds={} descriptor_fields={field_count} choice_requests={choice_count} total_requests={observed}",
        KINDS.len()
    );
}

#[test]
fn zero_policies_and_fixed_role_bounds_are_explicit() {
    let mut source = Legacy::new(ModuleType::Oscillator).materialize(ModuleType::Oscillator);
    let pitch = source
        .iter_mut()
        .find(|value| matches!(value, Param::Oscillator(OscillatorParam::Detune(_))))
        .unwrap();
    *pitch = Param::Oscillator(OscillatorParam::Detune(synth_core::Cents::new(-0.0)));
    assert_eq!(pitch.as_f32().to_bits(), (-0.0_f32).to_bits());
    let NodeDefinition::Oscillator(value) = check(ModuleType::Oscillator, &source) else {
        unreachable!()
    };
    assert_eq!(
        value.detune.as_cents().as_f32().to_bits(),
        (-0.0_f32).to_bits()
    );
    let mut source = Legacy::new(ModuleType::Amplifier).materialize(ModuleType::Amplifier);
    let pan = source
        .iter_mut()
        .find(|value| matches!(value, Param::Amplifier(AmplifierParam::Pan(_))))
        .unwrap();
    *pan = Param::Amplifier(AmplifierParam::Pan(synth_core::BipolarValue::new(-0.0)));
    let NodeDefinition::Amplifier(value) = check(ModuleType::Amplifier, &source) else {
        unreachable!()
    };
    assert_eq!(value.pan.as_f32().to_bits(), 0.0_f32.to_bits());
    let mut source = Legacy::new(ModuleType::Mseg).materialize(ModuleType::Mseg);
    source.push(Param::Mseg(MsegParam::SegmentTime(
        16,
        synth_core::Seconds::new(1.0),
    )));
    assert!(matches!(
        convert_native_parameters(owner(), ModuleType::Mseg, &source),
        Err(NativeParameterError::Value { .. })
    ));
}
#[test]
fn incomplete_mseg_snapshots_refuse_and_the_explicit_materializer_preserves_dormant_edits() {
    let mut source = Legacy::new(ModuleType::Mseg);
    assert!(matches!(
        convert_native_parameters(owner(), ModuleType::Mseg, &source.params()),
        Err(NativeParameterError::Missing { .. })
    ));
    source.set(Param::Mseg(MsegParam::SegmentTime(
        15,
        synth_core::Seconds::new(3.25),
    )));
    source.set(Param::Mseg(MsegParam::SegmentLevel(
        15,
        synth_core::NormalizedValue::new(0.375),
    )));
    source.set(Param::Mseg(MsegParam::SegmentCurve(
        15,
        synth_core::BipolarValue::new(-0.625),
    )));
    let before = source.params();
    let configuration = check(ModuleType::Mseg, &source.materialize(ModuleType::Mseg));
    assert_eq!(
        source.params(),
        before,
        "materialization changed active state"
    );
    let NodeDefinition::Mseg(value) = configuration else {
        unreachable!()
    };
    assert_eq!(value.segments()[15].time.as_seconds().as_f32(), 3.25);
    assert_eq!(value.segments()[15].level.as_normalized().as_f32(), 0.375);
}
#[test]
fn incomplete_duplicate_foreign_alias_and_reference_bearing_inputs_refuse_atomically() {
    for kind in KINDS {
        let mut source = Legacy::new(kind).materialize(kind);
        let original = source.clone();
        source.pop().unwrap();
        assert!(matches!(
            convert_native_parameters(owner(), kind, &source),
            Err(NativeParameterError::Missing { .. })
        ));
        source = original.clone();
        source.push(source[0]);
        assert!(matches!(
            convert_native_parameters(owner(), kind, &source),
            Err(NativeParameterError::Duplicate { .. })
        ));
        source = original.clone();
        source.push(Param::sample_select(u64::MAX));
        assert!(matches!(
            convert_native_parameters(owner(), kind, &source),
            Err(NativeParameterError::Parameter { .. })
        ));
        check(kind, &original);
    }
    for kind in [
        ModuleType::Sampler,
        ModuleType::ModMatrix,
        ModuleType::Script,
        ModuleType::AudioScript,
        ModuleType::AdditiveOsc,
    ] {
        assert!(matches!(
            convert_native_parameters(owner(), kind, &[]),
            Err(NativeParameterError::Module { .. })
        ));
    }
    let mut source = Legacy::new(ModuleType::Delay).materialize(ModuleType::Delay);
    source.push(Param::Delay(DelayParam::Time(synth_core::Seconds::new(
        0.25,
    ))));
    assert!(matches!(
        convert_native_parameters(owner(), ModuleType::Delay, &source),
        Err(NativeParameterError::Parameter { .. })
    ));
}
#[test]
fn reverse_reader_never_hides_legacy_clamping_and_nonfinite_values_never_become_defaults() {
    let mut source = Legacy::new(ModuleType::Eq).materialize(ModuleType::Eq);
    let canonical = check(ModuleType::Eq, &source);
    let NodeDefinition::Eq(mut changed) = canonical else {
        unreachable!()
    };
    changed.mid_q = serde_json::from_value(json!(9.0)).unwrap();
    assert!(std::panic::catch_unwind(|| read(&NodeDefinition::Eq(changed))).is_err());
    source = Legacy::new(ModuleType::Oscillator).materialize(ModuleType::Oscillator);
    let frequency = source
        .iter_mut()
        .find(|parameter| matches!(parameter, Param::Oscillator(OscillatorParam::Frequency(_))))
        .unwrap();
    *frequency = Param::Oscillator(OscillatorParam::Frequency(synth_core::Hertz::new(f32::NAN)));
    assert!(convert_native_parameters(owner(), ModuleType::Oscillator, &source).is_err());
}

#[test]
fn canonical_domain_failure_reports_the_actual_owner_and_field() {
    let mut source = Legacy::new(ModuleType::Eq).materialize(ModuleType::Eq);
    let q = source
        .iter_mut()
        .find(|value| matches!(value, Param::Eq(EqParam::MidQ(_))))
        .unwrap();
    *q = Param::Eq(EqParam::MidQ(synth_core::NormalizedValue::MIN));
    let error = convert_native_parameters(owner(), ModuleType::Eq, &source).unwrap_err();
    assert!(
        matches!(error, NativeParameterError::Canonical { owner: found, ref field, .. } if found == owner() && field.contains("mid_q")),
        "{error}"
    );
}

#[test]
fn recorded_binary32_width_preserves_integer_roles_and_signed_zero_but_refuses_disappearing_values()
{
    let mut value = json!({"float":-0.0,"integer":u64::MAX});
    recorded_binary32(&mut value);
    assert_eq!(serde_json::to_string(&value["float"]).unwrap(), "-0.0");
    assert_eq!(value["integer"].as_u64(), Some(u64::MAX));
    assert!(std::panic::catch_unwind(|| recorded_binary32(&mut json!(1e-100))).is_err());
    assert!(std::panic::catch_unwind(|| recorded_binary32(&mut json!(1e100))).is_err());
}
