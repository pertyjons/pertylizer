//! Original source scalars must reach native domains before V1 type clamping.
use synth_core::{ModuleParam, params::*};
use synth_project_v2::{format::LegacyProjectVersion, identity::NodeId};
use synth_v1_import::{
    authoring::saved_parameters::LegacyParameterLookup,
    conversion::{catalogue::Catalogue, native_values::*, parameters::InterpretedParameter},
};
fn source(kind: ModuleType, key: &str, text: &str) -> InterpretedParameter {
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap();
    InterpretedParameter::decode(
        module.parameter(key, LegacyParameterLookup::Patch).unwrap(),
        text,
    )
    .unwrap()
}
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
        panic!("fields")
    };
    fields
}
fn apply(candidate: &mut NativeModuleValues, input: &InterpretedParameter) -> Vec<SelectedField> {
    let result = candidate.apply_interpreted(input).unwrap();
    assert_eq!(result.request().source_json(), Some(input.source()));
    assert_eq!(result.request().provenance(), Some(input.provenance()));
    assert_eq!(
        result.request().typed().as_f32().to_bits(),
        input.requested().as_f32().to_bits()
    );
    let scalar = result.request().source_scalar().unwrap();
    let diagnostic = serde_json::to_value(scalar).unwrap();
    let value = input.scalar().unwrap();
    if value.is_finite() || value.is_nan() {
        assert_eq!(diagnostic["bits"], value.to_bits());
    } else {
        assert_eq!(
            diagnostic["kind"],
            if value.is_sign_negative() {
                "negative_infinity"
            } else {
                "positive_infinity"
            }
        );
    }
    fields(result)
}
fn finish(candidate: NativeModuleValues, selected: &[SelectedField]) -> serde_json::Value {
    let encoded = serde_json::to_string(&candidate.finish().unwrap()).unwrap();
    let json: serde_json::Value = serde_json::from_str(&encoded).unwrap();
    for field in selected {
        assert_eq!(
            *json.pointer(field.field().as_str()).unwrap(),
            serde_json::from_str::<serde_json::Value>(field.native_json()).unwrap()
        );
    }
    json
}

#[test]
fn native_domains_keep_source_scalars_before_v1_type_clamps() {
    for (kind, key, raw, expected) in [
        (ModuleType::Envelope, "time_scale", "20", "20.0"),
        (ModuleType::Mseg, "time_scale", "20", "20.0"),
        (ModuleType::BbdDelay, "time", "0.01", "0.01"),
        (ModuleType::BbdDelay, "time", "0.3", "0.3"),
        (ModuleType::Chorus, "voices", "200", "200"),
        (ModuleType::Oscillator, "phase", "1", "1.0"),
        (ModuleType::Oscillator, "pulse_width", "0", "0.0"),
    ] {
        let input = source(kind, key, raw);
        let mut candidate = mapper(kind);
        let selected = apply(&mut candidate, &input);
        assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
        assert_eq!(selected[0].native_json(), expected);
        let SelectedValue::SourceScalar(number) = selected[0].selected_value() else {
            panic!("source scalar")
        };
        assert_eq!(
            serde_json::to_value(number).unwrap()["bits"],
            input.scalar().unwrap().to_bits()
        );
        assert!(selected[0].refusals().is_empty());
        assert!(!selected[0].canonicalized());
        let json = serde_json::to_string(&candidate.finish().unwrap()).unwrap();
        let json: serde_json::Value = serde_json::from_str(&json).unwrap();
        assert_eq!(
            *json.pointer(selected[0].field().as_str()).unwrap(),
            serde_json::from_str::<serde_json::Value>(expected).unwrap()
        );
    }
    let input = source(ModuleType::Envelope, "time_scale", "20");
    assert_eq!(input.scalar(), Some(20.0));
    assert_eq!(input.requested().as_f32(), 10.0);
    assert!(input.parameter_type_changed_value());
}
#[test]
fn unrepresentable_raw_values_use_the_complete_v1_law() {
    for (kind, key, raw, expected, origin) in [
        (
            ModuleType::BbdDelay,
            "time",
            "0.009999999",
            "0.01",
            ValueOrigin::SourceSetter,
        ),
        (
            ModuleType::Delay,
            "feedback",
            "2",
            "0.95",
            ValueOrigin::SourceSetter,
        ),
        (
            ModuleType::Envelope,
            "sustain",
            "2",
            "1.0",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Lfo,
            "phase",
            "1",
            "0.0",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Chorus,
            "voices",
            "2.4",
            "2",
            ValueOrigin::SourceType,
        ),
    ] {
        let input = source(kind, key, raw);
        let mut candidate = mapper(kind);
        let selected = apply(&mut candidate, &input);
        assert_eq!(selected[0].origin(), origin);
        assert_eq!(selected[0].native_json(), expected);
        assert_eq!(
            selected[0].refusals()[0].reason(),
            ValueRefusalReason::NativeDomain
        );
        let actual = finish(candidate, &selected);
        assert!(actual.is_object());
    }
}
#[test]
fn source_representations_and_unknown_choices_are_explicit() {
    for (kind, key, raw, expected, origin) in [
        (
            ModuleType::Amplifier,
            "cv_bipolar",
            "true",
            "true",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::Amplifier,
            "cv_bipolar",
            "0.7",
            "true",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Amplifier,
            "level",
            "true",
            "1.0",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Delay,
            "mode",
            "\"stereo\"",
            "\"Stereo\"",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::Delay,
            "mode",
            "1",
            "\"Stereo\"",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Delay,
            "mode",
            "\"unknown\"",
            "\"Mono\"",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Amplifier,
            "level",
            "\"x\"",
            "0.0",
            ValueOrigin::SourceType,
        ),
    ] {
        let input = source(kind, key, raw);
        let mut candidate = mapper(kind);
        let selected = apply(&mut candidate, &input);
        assert_eq!(selected[0].origin(), origin, "{key} {raw}");
        assert_eq!(selected[0].native_json(), expected, "{key} {raw}");
        if origin == ValueOrigin::AuthoredRequest {
            assert!(selected[0].refusals().is_empty());
        }
        if origin == ValueOrigin::SourceType {
            assert_eq!(
                selected[0].refusals()[0].reason(),
                if raw == "\"unknown\"" || raw == "\"x\"" {
                    ValueRefusalReason::UnknownChoice
                } else {
                    ValueRefusalReason::SourceRepresentation
                }
            );
        }
        let actual = finish(candidate, &selected);
        assert!(actual.is_object());
    }
}
#[test]
fn source_overflow_and_negative_zero_retain_their_evidence() {
    let mut amplifier = mapper(ModuleType::Amplifier);
    let overflow = source(ModuleType::Amplifier, "level", "1e40");
    assert!(overflow.scalar().unwrap().is_infinite());
    let selected = apply(&mut amplifier, &overflow);
    assert_eq!(selected[0].origin(), ValueOrigin::SourceSetter);
    assert_eq!(
        selected[0].refusals()[0].reason(),
        ValueRefusalReason::Nonfinite
    );
    assert_eq!(selected[0].native_json(), "2.0");
    let actual = finish(amplifier, &selected);
    assert_eq!(actual["amplifier"]["level"], 2.0);
    let mut amplifier = mapper(ModuleType::Amplifier);
    let zero = source(ModuleType::Amplifier, "level", "-0.0");
    let selected = apply(&mut amplifier, &zero);
    assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
    assert!(selected[0].canonicalized());
    assert_eq!(selected[0].native_json(), "0.0");
    let actual = finish(amplifier, &selected);
    assert_eq!(actual["amplifier"]["level"], 0.0);
}
#[test]
fn integer_source_values_are_checked_before_v1_rounding() {
    for (raw, expected, origin) in [
        ("200.0", "200", ValueOrigin::AuthoredRequest),
        ("200.4", "4", ValueOrigin::SourceSetter),
        ("0", "1", ValueOrigin::SourceType),
        ("-1", "1", ValueOrigin::SourceType),
        ("4294967040", "4294967040", ValueOrigin::AuthoredRequest),
        ("4294967296", "4", ValueOrigin::SourceSetter),
        ("1e30", "4", ValueOrigin::SourceSetter),
    ] {
        let input = source(ModuleType::Chorus, "voices", raw);
        let mut candidate = mapper(ModuleType::Chorus);
        let selected = apply(&mut candidate, &input);
        assert_eq!(selected[0].origin(), origin, "{raw}");
        assert_eq!(selected[0].native_json(), expected, "{raw}");
        let actual = finish(candidate, &selected);
        assert!(actual.is_object());
    }
}

#[test]
fn interpreted_alias_slots_and_default_read_back_from_native_fields() {
    let mut delay = mapper(ModuleType::Delay);
    let input = source(ModuleType::Delay, "time", "1e40");
    let output = delay.apply_interpreted(&input).unwrap();
    assert_eq!(output.request().source_json(), Some("1e40"));
    let NativeAssignment::Fields {
        fields: selected,
        address_rule,
        ..
    } = output
    else {
        panic!("fields")
    };
    assert_eq!(address_rule, AddressRule::DelayTimeBothChannels);
    assert_eq!(selected.len(), 2);
    for field in &selected {
        assert_eq!(field.origin(), ValueOrigin::SourceSetter);
        assert_eq!(field.native_json(), "2.0");
    }
    let actual = finish(delay, &selected);
    assert_eq!(actual["delay"]["time_left"], 2.0);
    assert_eq!(actual["delay"]["time_right"], 2.0);
    let mut mseg = mapper(ModuleType::Mseg);
    let input = source(ModuleType::Mseg, "sustain_seg", "200");
    let selected = apply(&mut mseg, &input);
    assert_eq!(selected[0].origin(), ValueOrigin::SourceType);
    assert_eq!(selected[0].native_json(), "15");
    let actual = finish(mseg, &selected);
    assert_eq!(actual["mseg"]["sustain_segment"], 15);
    let mut mseg = mapper(ModuleType::Mseg);
    let fixed_slot = source(ModuleType::Mseg, "seg15_time", "3.5");
    let output = mseg.apply_interpreted(&fixed_slot).unwrap();
    assert_eq!(output.request().source_json(), Some("3.5"));
    let NativeAssignment::Fields {
        fields: selected,
        address_rule,
        ..
    } = output
    else {
        panic!("fields")
    };
    assert_eq!(address_rule, AddressRule::Direct);
    assert_eq!(selected[0].field().as_str(), "/mseg/segments/15/time");
    assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
    assert_eq!(selected[0].native_json(), "3.5");
    let actual = finish(mseg, &selected);
    assert_eq!(actual["mseg"]["segments"][15]["time"], 3.5);
    let mut lfo = mapper(ModuleType::Lfo);
    let prior = source(ModuleType::Lfo, "phase", "0.2");
    let previous = apply(&mut lfo, &prior);
    assert_eq!(previous[0].native_json(), "0.2");
    let invalid = source(ModuleType::Lfo, "phase", "1e40");
    let output = lfo.apply_interpreted(&invalid).unwrap();
    assert_eq!(output.request().source_json(), Some("1e40"));
    let NativeAssignment::Fields {
        fields: selected,
        source_state_unrepresentable,
        ..
    } = output
    else {
        panic!("fields")
    };
    assert!(source_state_unrepresentable);
    assert_eq!(selected[0].origin(), ValueOrigin::NativeDefault);
    assert!(matches!(
        selected[0].selected_value(),
        SelectedValue::NativeDefault
    ));
    let actual = finish(lfo, &selected);
    assert_eq!(actual["lfo"]["phase"], 0.0);
}
#[test]
fn integer_negative_zero_is_explicit_canonicalization() {
    for raw in ["-0", "-0.0"] {
        let input = source(ModuleType::Mseg, "loop_start", raw);
        assert_eq!(input.scalar().unwrap().to_bits(), (-0.0_f32).to_bits());
        let mut candidate = mapper(ModuleType::Mseg);
        let selected = apply(&mut candidate, &input);
        assert_eq!(selected[0].origin(), ValueOrigin::AuthoredRequest);
        assert!(selected[0].canonicalized());
        assert!(selected[0].refusals().is_empty());
        assert_eq!(selected[0].selected_json(), "-0.0");
        let actual = finish(candidate, &selected);
        assert_eq!(actual["mseg"]["loop_start"], 0);
    }
}
#[test]
fn source_provenance_poisoning_and_ignored_identity_keep_original_data() {
    let input = source(ModuleType::Amplifier, "level", "0.7");
    let mut wrong_module = mapper(ModuleType::AudioInput);
    assert!(matches!(
        wrong_module.apply_interpreted(&input),
        Err(NativeValueError::SourceContext)
    ));
    assert!(matches!(
        wrong_module.finish(),
        Err(NativeValueError::Failed)
    ));
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_0, ModuleType::Amplifier)
        .unwrap();
    let old = InterpretedParameter::decode(
        module
            .parameter("level", LegacyParameterLookup::Patch)
            .unwrap(),
        "0.7",
    )
    .unwrap();
    let mut wrong_version = mapper(ModuleType::Amplifier);
    assert!(matches!(
        wrong_version.apply_interpreted(&old),
        Err(NativeValueError::SourceContext)
    ));
    assert!(matches!(
        wrong_version.apply_interpreted(&input),
        Err(NativeValueError::Failed)
    ));
    assert!(matches!(
        wrong_version.finish(),
        Err(NativeValueError::Failed)
    ));
    let mut matching_version =
        NativeModuleValues::new(NodeId::try_from(1_u64).unwrap(), module).unwrap();
    let selected = apply(&mut matching_version, &old);
    assert_eq!(selected[0].native_json(), "0.7");
    assert_eq!(selected[0].selected_json(), "0.7");
    let actual = finish(matching_version, &selected);
    assert!(actual["amplifier"].is_object());
    let raw = r#"{"sample_id":18446744073709551615,"additive":"retained"}"#;
    let ignored = source(ModuleType::Amplifier, "level", raw);
    let mut candidate = mapper(ModuleType::Amplifier);
    let output = candidate.apply_interpreted(&ignored).unwrap();
    assert_eq!(output.request().source_json(), Some(raw));
    assert!(output.request().source_scalar().is_none());
    assert!(
        matches!(output.request().typed(), Param::Sampler(SamplerParam::SampleSelect(id)) if id.as_u64() == u64::MAX)
    );
    assert!(matches!(
        output,
        NativeAssignment::IgnoredForeignSampleIdentity(_)
    ));
    let actual = finish(candidate, &[]);
    assert_eq!(actual["amplifier"]["level"], 1.0);
}

#[test]
fn observation_requests_defaults_and_nonfinite_source_state_remain_explicit() {
    for (kind, key, raw, expected, origin) in [
        (
            ModuleType::Oscilloscope,
            "time",
            "0",
            "0.0",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::Oscilloscope,
            "gain",
            "25",
            "25.0",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::Oscilloscope,
            "trig",
            "2.5",
            "1.0",
            ValueOrigin::SourceType,
        ),
        (
            ModuleType::Oscilloscope,
            "freeze",
            "true",
            "true",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::SignalMonitor,
            "time",
            "0",
            "0.0",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::SignalMonitor,
            "gain",
            "-1",
            "1.0",
            ValueOrigin::NativeDefault,
        ),
        (
            ModuleType::LevelMeter,
            "hold",
            "0",
            "0.0",
            ValueOrigin::AuthoredRequest,
        ),
        (
            ModuleType::SpectrumAnalyzer,
            "gain",
            "25",
            "25.0",
            ValueOrigin::AuthoredRequest,
        ),
    ] {
        let mut candidate = mapper(kind);
        let selected = apply(&mut candidate, &source(kind, key, raw));
        assert_eq!(selected.len(), 1);
        assert_eq!(selected[0].origin(), origin, "{kind:?} {key}");
        assert_eq!(selected[0].native_json(), expected, "{kind:?} {key}");
        let _snapshot = finish(candidate, &selected);
    }
    let mut candidate = mapper(ModuleType::SpectrumAnalyzer);
    let input = source(ModuleType::SpectrumAnalyzer, "gain", "1e39");
    let NativeAssignment::Fields {
        request,
        fields: selected,
        source_state_unrepresentable,
        ..
    } = candidate.apply_interpreted(&input).unwrap()
    else {
        panic!("expected fields")
    };
    assert!(source_state_unrepresentable);
    assert!(request.typed().as_f32().is_infinite());
    assert_eq!(request.source_json(), Some("1e39"));
    assert_eq!(selected[0].origin(), ValueOrigin::NativeDefault);
    assert_eq!(selected[0].native_json(), "1.0");
    let _snapshot = finish(candidate, &selected);
}
