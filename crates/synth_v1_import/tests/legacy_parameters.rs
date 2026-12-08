//! Normal-dependency witnesses: no V1 module/factory can supply these outcomes.
use synth_core::{
    ModuleParam, Seconds,
    params::{ModuleType, MsegParam, Param},
};
use synth_project_v2::format::LegacyProjectVersion;
use synth_v1_import::{
    authoring::saved_parameters::LegacyParameterLookup,
    conversion::{
        catalogue::Catalogue,
        parameters::{InterpretedParameter, ModuleValues, ParameterDisposition, ParameterError},
    },
};
#[test]
fn source_numeric_stages_preserve_declared_meanings_under_json_feature_unions() {
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Delay)
        .unwrap();
    let time = module
        .parameter("time", LegacyParameterLookup::Patch)
        .unwrap();
    for (source, expected, changed) in [
        ("0", 0.0, false),
        ("-0", -0.0, false),
        ("-0.0", -0.0, false),
        ("0.5", 0.5, false),
        ("5e-1", 0.5, false),
        ("0.1", 0.1, true),
        ("16777217", 16777216.0, true),
        ("9007199254740993", 9007199254740992.0, true),
        ("18446744073709551615", 18446744073709551616.0, true),
        ("1e-100", 0.0, true),
        ("-1e-100", -0.0, true),
        ("1e100", f32::INFINITY, true),
        ("-1e100", f32::NEG_INFINITY, true),
    ] {
        let value = InterpretedParameter::decode(time, source).unwrap();
        assert_eq!(value.source(), source);
        assert_eq!(
            value.scalar().unwrap().to_bits(),
            expected.to_bits(),
            "{source}"
        );
        assert_eq!(value.source_numeric_changed_value(), changed, "{source}");
    }
    for source in [
        "{\"$serde_json::private::Number\":\"0.5\"}",
        "null",
        "[]",
        "1e1000",
    ] {
        assert!(
            InterpretedParameter::decode(time, source).is_err(),
            "{source}"
        );
    }
}
#[test]
fn effective_state_keeps_atomicity_fanout_and_lossless_ignored_identities() {
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Delay)
        .unwrap();
    let time = module
        .parameter("time", LegacyParameterLookup::Patch)
        .unwrap();
    let mut values = ModuleValues::new(module);
    let overflow = InterpretedParameter::decode(time, "1e100").unwrap();
    let applied = values.apply(*overflow.requested()).unwrap();
    assert_eq!(applied.effective().unwrap().as_f32(), 2.0);
    assert_eq!(applied.changes().len(), 2);
    assert_eq!(applied.changes()[0].before().as_f32(), 0.375);
    assert_eq!(applied.changes()[1].before().as_f32(), 0.5);
    assert!(applied.setter_changed_value());
    let before = serde_json::to_string(values.values()).unwrap();
    let foreign =
        InterpretedParameter::decode(time, "{\"sample_id\":18446744073709551615}").unwrap();
    assert_eq!(foreign.requested(), &Param::sample_select(u64::MAX));
    assert!(foreign.scalar().is_none());
    let ignored = values.apply(*foreign.requested()).unwrap();
    assert_eq!(
        ignored.disposition(),
        ParameterDisposition::IgnoredForeignSampleIdentity
    );
    assert!(ignored.effective().is_none() && ignored.changes().is_empty());
    assert_eq!(serde_json::to_string(values.values()).unwrap(), before);
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Envelope)
        .unwrap();
    let mut state = ModuleValues::new(module);
    let before = serde_json::to_string(state.values()).unwrap();
    let parameter = module
        .parameter("attack", LegacyParameterLookup::Patch)
        .unwrap();
    let request = InterpretedParameter::decode(parameter, "1e100").unwrap();
    assert!(matches!(
        state.apply(*request.requested()),
        Err(ParameterError::Nonfinite)
    ));
    assert_eq!(serde_json::to_string(state.values()).unwrap(), before);
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Mseg)
        .unwrap();
    let mut state = ModuleValues::new(module);
    let result = state
        .apply(Param::Mseg(MsegParam::SegmentTime(255, Seconds::new(-1.0))))
        .unwrap();
    assert!(matches!(
        result.effective(),
        Some(Param::Mseg(MsegParam::SegmentTime(15, _)))
    ));
    assert!(result.setter_changed_value());
    assert!(
        state
            .values()
            .iter()
            .all(|value| value.as_f32().is_finite())
    );
}
