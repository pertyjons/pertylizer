//! Checked authored requests, inspected setter fallback and declared defaults.
use synth_core::{Gain, Hertz, ModuleParam, Seconds, params::*};
use synth_project_v2::{format::LegacyProjectVersion, identity::NodeId};
use synth_v1_import::conversion::{catalogue::Catalogue, native_values::*};

fn mapper(kind: ModuleType) -> NativeModuleValues {
    let catalogue = Catalogue::builtin().unwrap();
    NativeModuleValues::new(
        NodeId::try_from(1_u64).unwrap(),
        catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap(),
    )
    .unwrap()
}
fn fields(result: NativeAssignment) -> Vec<SelectedField> {
    let NativeAssignment::Fields { fields, .. } = result else {
        panic!("expected fields")
    };
    fields
}
fn snapshot(mapper: NativeModuleValues) -> serde_json::Value {
    serde_json::to_value(mapper.finish().unwrap()).unwrap()
}

fn kinds() -> [ModuleType; 67] {
    [
        ModuleType::Amplifier,
        ModuleType::AudioInput,
        ModuleType::Chorus,
        ModuleType::Compressor,
        ModuleType::Delay,
        ModuleType::Waveshaper,
        ModuleType::Phaser,
        ModuleType::Univibe,
        ModuleType::Flanger,
        ModuleType::EnsembleChorus,
        ModuleType::TransientShaper,
        ModuleType::CrossoverSplitter,
        ModuleType::FrequencyShifter,
        ModuleType::ModalResonator,
        ModuleType::BbdDelay,
        ModuleType::ReverseGateReverb,
        ModuleType::GranularFx,
        ModuleType::ShimmerReverb,
        ModuleType::Vocoder,
        ModuleType::SubOscillator,
        ModuleType::AdditiveOsc,
        ModuleType::AmFormant,
        ModuleType::MechanicalNoise,
        ModuleType::RingMod,
        ModuleType::LadderFilter,
        ModuleType::FormantFilter,
        ModuleType::BodyResonance,
        ModuleType::EnvelopeFollower,
        ModuleType::DriftGenerator,
        ModuleType::BeatDetector,
        ModuleType::ChaoticOsc,
        ModuleType::Convolver,
        ModuleType::Euclidean,
        ModuleType::Fof,
        ModuleType::Fooglers,
        ModuleType::FractalOsc,
        ModuleType::GranularOsc,
        ModuleType::KeyboardPanner,
        ModuleType::KineticModulator,
        ModuleType::LaSynth,
        ModuleType::MathOscillator,
        ModuleType::PadSynth,
        ModuleType::PhaseVocoder,
        ModuleType::PitchTracker,
        ModuleType::RandomGates,
        ModuleType::SidOscillator,
        ModuleType::SpatialPanner,
        ModuleType::SpectralBlur,
        ModuleType::TuringMachine,
        ModuleType::VectorMixer,
        ModuleType::VocalTract,
        ModuleType::VoiceSynth,
        ModuleType::MidSide,
        ModuleType::TiltEq,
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
    ]
}

#[test]
fn every_frozen_constructor_is_a_valid_native_seed() {
    let catalogue = Catalogue::builtin().unwrap();
    let mut count = 0;
    for kind in kinds() {
        let module = catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap();
        let original = mapper(module.kind());
        let expected = snapshot(original);
        let mut replay = mapper(module.kind());
        for parameter in module.constructor() {
            for field in fields(replay.apply(*parameter).unwrap()) {
                assert_eq!(field.origin(), ValueOrigin::AuthoredRequest);
                assert!(field.refusals().is_empty());
                assert!(!field.canonicalized(), "{:?}", field.typed_target_request());
            }
        }
        assert_eq!(snapshot(replay), expected, "{:?}", module.kind());
        count += 1;
    }
    let kind = ModuleType::BbdDelay;
    let mut replay = mapper(kind);
    for seconds in [0.01, 0.3] {
        let parameter = synth_core::Param::BbdDelay(synth_core::BbdDelayParam::Time(
            synth_core::Seconds::new(seconds),
        ));
        for field in fields(replay.apply(parameter).unwrap()) {
            assert_eq!(field.origin(), ValueOrigin::AuthoredRequest);
            assert!(field.refusals().is_empty());
            assert!(!field.canonicalized(), "{seconds}");
        }
    }
    let mut drift = mapper(ModuleType::DriftGenerator);
    for field in fields(
        drift
            .apply(synth_core::Param::DriftGenerator(
                synth_core::DriftGeneratorParam::Rate(synth_core::Hertz::new(0.01)),
            ))
            .unwrap(),
    ) {
        assert_eq!(field.origin(), ValueOrigin::AuthoredRequest);
        assert!(field.refusals().is_empty());
        assert!(!field.canonicalized());
    }
    assert_eq!(
        snapshot(drift)["drift_generator"]["rate"],
        serde_json::json!(0.01)
    );
    assert_eq!(count, 67);
}

#[test]
fn native_representable_requests_survive_source_setter_clamps() {
    let mut amplifier = mapper(ModuleType::Amplifier);
    let selected = fields(
        amplifier
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(12.0))))
            .unwrap(),
    );
    assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
    assert_eq!(selected[0].native_json(), "12.0");
    let effective = amplifier
        .source_effective_values()
        .iter()
        .find(|p| matches!(p, Param::Amplifier(AmplifierParam::Level(_))))
        .unwrap();
    assert_ne!(effective.as_f32().to_bits(), 12.0_f32.to_bits());
    assert_eq!(snapshot(amplifier)["amplifier"]["level"], 12.0);
    let mut oscillator = mapper(ModuleType::Oscillator);
    let selected = fields(
        oscillator
            .apply(Param::Oscillator(OscillatorParam::Frequency(Hertz::new(
                1_000_000.0,
            ))))
            .unwrap(),
    );
    assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
    assert_eq!(snapshot(oscillator)["oscillator"]["frequency"], 1_000_000.0);
}

#[test]
fn invalid_leaves_use_setter_then_declared_constructor_default() {
    let mut amplifier = mapper(ModuleType::Amplifier);
    let selected = fields(
        amplifier
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(-2.0))))
            .unwrap(),
    );
    assert_eq!(selected[0].origin(), ValueOrigin::SourceSetter);
    assert_eq!(selected[0].native_json(), "0.0");
    assert_eq!(selected[0].refusals().len(), 1);
    assert!(!selected[0].refusals()[0].diagnostic().is_empty());

    let mut changed = mapper(ModuleType::Amplifier);
    let previous = fields(
        changed
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(2.0))))
            .unwrap(),
    );
    assert_eq!(previous[0].native_json(), "2.0");
    let selected = fields(
        changed
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(f32::NAN))))
            .unwrap(),
    );
    assert_eq!(selected[0].origin(), ValueOrigin::NativeDefault);
    assert_eq!(selected[0].refusals().len(), 1);
    let actual = snapshot(changed);
    assert_eq!(actual["amplifier"]["level"], 1.0);
    assert_eq!(actual["amplifier"]["pan"], 0.0);
    assert_eq!(
        NATIVE_DEFAULT_POLICY,
        "frozen_constructor_native_defaults_v1"
    );
}

#[test]
fn delay_alias_and_mseg_fixed_slot_addresses_keep_every_target() {
    let mut delay = mapper(ModuleType::Delay);
    let NativeAssignment::Fields {
        request,
        fields: selected,
        address_rule,
        ..
    } = delay
        .apply(Param::Delay(DelayParam::Time(Seconds::new(4.0))))
        .unwrap()
    else {
        panic!("fields")
    };
    assert_eq!(address_rule, AddressRule::DelayTimeBothChannels);
    assert_eq!(selected.len(), 2);
    assert_eq!(selected[0].field().as_str(), "/delay/time_left");
    assert_eq!(selected[1].field().as_str(), "/delay/time_right");
    assert_eq!(
        *request.typed(),
        Param::Delay(DelayParam::Time(Seconds::new(4.0)))
    );
    for field in selected {
        assert_eq!(field.origin(), ValueOrigin::AuthoredRequest);
        assert_eq!(field.native_json(), "4.0");
    }
    let invalid = delay
        .apply(Param::Delay(DelayParam::Time(Seconds::new(f32::NAN))))
        .unwrap();
    assert!(
        matches!(invalid.request().typed(), Param::Delay(DelayParam::Time(value)) if value.as_f32().is_nan())
    );
    let invalid = fields(invalid);
    assert_eq!(invalid.len(), 2);
    assert_eq!(invalid[0].native_json(), "0.375");
    assert_eq!(invalid[1].native_json(), "0.5");
    for field in invalid {
        assert_eq!(field.origin(), ValueOrigin::NativeDefault);
        assert_eq!(field.refusals()[0].reason(), ValueRefusalReason::Nonfinite);
    }
    let actual = snapshot(delay);
    assert_eq!(actual["delay"]["time_left"], 0.375);
    assert_eq!(actual["delay"]["time_right"], 0.5);
    let mut mseg = mapper(ModuleType::Mseg);
    let NativeAssignment::Fields {
        request,
        fields,
        address_rule,
        ..
    } = mseg
        .apply(Param::Mseg(MsegParam::SegmentTime(255, Seconds::new(3.5))))
        .unwrap()
    else {
        panic!("fields")
    };
    assert_eq!(address_rule, AddressRule::MsegFixedSlotClamp);
    assert_eq!(fields[0].field().as_str(), "/mseg/segments/15/time");
    assert!(matches!(
        request.typed(),
        Param::Mseg(MsegParam::SegmentTime(255, _))
    ));
    assert!(matches!(
        fields[0].typed_target_request(),
        Param::Mseg(MsegParam::SegmentTime(15, _))
    ));
    let NativeAssignment::Fields { address_rule, .. } = mseg
        .apply(Param::Mseg(MsegParam::SegmentTime(2, Seconds::new(0.2))))
        .unwrap()
    else {
        panic!("fields")
    };
    assert_eq!(address_rule, AddressRule::Direct);
    let actual = snapshot(mseg);
    assert_eq!(actual["mseg"]["segments"][15]["time"], 3.5);
    assert_eq!(actual["mseg"]["segments"][15]["slot"], 15);
    assert_eq!(
        actual["mseg"]["segments"][2]["time"],
        serde_json::to_value(0.2_f32).unwrap()
    );
}

#[test]
fn nonfinite_values_and_native_zero_canonicalization_are_explicit() {
    let mut amplifier = mapper(ModuleType::Amplifier);
    let decimal = fields(
        amplifier
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(0.1))))
            .unwrap(),
    );
    assert_eq!(decimal[0].native_json(), "0.1");
    assert!(!decimal[0].canonicalized());
    let selected = fields(
        amplifier
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(-0.0))))
            .unwrap(),
    );
    assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
    assert!(selected[0].canonicalized());
    assert_eq!(selected[0].native_json(), "0.0");
    let NativeAssignment::Fields {
        fields: selected_fields,
        source_state_unrepresentable,
        ..
    } = amplifier
        .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(f32::NAN))))
        .unwrap()
    else {
        panic!("fields")
    };
    assert!(source_state_unrepresentable);
    assert_eq!(selected_fields[0].origin(), ValueOrigin::NativeDefault);
    assert_eq!(selected_fields[0].native_json(), "1.0");
    let selected = fields(
        amplifier
            .apply(Param::Amplifier(AmplifierParam::Level(Gain::new(
                f32::INFINITY,
            ))))
            .unwrap(),
    );
    assert_eq!(selected[0].origin(), ValueOrigin::SourceSetter);
    assert!(
        serde_json::from_str::<f32>(selected[0].native_json())
            .unwrap()
            .is_finite()
    );
}

#[test]
fn foreign_sample_identity_is_ignored_and_wrong_kind_poisons_completion() {
    let mut amplifier = mapper(ModuleType::Amplifier);
    let sample = synth_core::SampleId::new(u64::MAX);
    assert!(matches!(
        amplifier
            .apply(Param::Sampler(SamplerParam::SampleSelect(sample)))
            .unwrap(),
        NativeAssignment::IgnoredForeignSampleIdentity(_)
    ));
    assert_eq!(snapshot(amplifier), snapshot(mapper(ModuleType::Amplifier)));
    let mut amplifier = mapper(ModuleType::Amplifier);
    assert!(matches!(
        amplifier.apply(Param::Noise(NoiseParam::Level(Gain::UNITY))),
        Err(NativeValueError::Parameter)
    ));
    assert!(matches!(amplifier.finish(), Err(NativeValueError::Failed)));
}

#[test]
fn every_constructor_address_handles_extreme_typed_requests() {
    let catalogue = Catalogue::builtin().unwrap();
    let owner = NodeId::try_from(1_u64).unwrap();
    let mut observed = 0;
    for kind in kinds() {
        let module = catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap();
        let baseline = serde_json::to_string(
            &NativeModuleValues::new(owner, module)
                .unwrap()
                .finish()
                .unwrap(),
        )
        .unwrap();
        for parameter in module.constructor() {
            for value in [
                -1e30,
                -1.0,
                -0.0,
                0.0,
                0.1,
                1.0,
                1e30,
                f32::NAN,
                f32::INFINITY,
                f32::NEG_INFINITY,
            ] {
                // This corpus includes V1 type construction, which can clamp or
                // wrap before native selection. It does not establish raw-source
                // preservation before that construction step.
                let request = parameter.with_f32(value);
                let mut raw_snapshot = module.constructor().to_vec();
                let target = raw_snapshot
                    .iter_mut()
                    .find(|p| p.same_kind(parameter))
                    .unwrap();
                *target = request;
                let raw_is_native_valid =
                    synth_v1_import::authoring::native_parameters::convert_native_parameters(
                        owner,
                        kind,
                        &raw_snapshot,
                    )
                    .is_ok();
                let mut candidate = NativeModuleValues::new(owner, module).unwrap();
                let selections = fields(
                    candidate
                        .apply(request)
                        .unwrap_or_else(|error| panic!("{kind:?} {request:?}: {error}")),
                );
                assert_eq!(selections.len(), 1);
                let selected = &selections[0];
                assert_eq!(
                    selected.origin() == ValueOrigin::AuthoredRequest,
                    raw_is_native_valid,
                    "{kind:?} {request:?}"
                );
                assert_eq!(selected.refusals().is_empty(), raw_is_native_valid);
                let native = candidate.finish().unwrap();
                let encoded = serde_json::to_string(&native).unwrap();
                let actual: serde_json::Value = serde_json::from_str(&encoded).unwrap();
                let selected_value: serde_json::Value =
                    serde_json::from_str(selected.native_json()).unwrap();
                assert_eq!(
                    actual.pointer(selected.field().as_str()).unwrap(),
                    &selected_value
                );
                let mut expected: serde_json::Value = serde_json::from_str(&baseline).unwrap();
                *expected.pointer_mut(selected.field().as_str()).unwrap() = selected_value;
                assert_eq!(
                    actual, expected,
                    "unrelated native field changed for {kind:?} {request:?}"
                );
                let restored: synth_project_v2::graph::NodeDefinition =
                    serde_json::from_str(&encoded).unwrap();
                assert_eq!(serde_json::to_string(&restored).unwrap(), encoded);
                observed += 1;
            }
        }
    }
    assert_eq!(observed, 4750);
}
