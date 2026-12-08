//! Private converter contracts using the actual V1 constructor oracle.
use super::*;
use synth_core::{Describable, PolyModule};
fn owner() -> NodeId {
    serde_json::from_str("\"1\"").unwrap()
}
fn bindings() -> Arc<MatrixBindings> {
    Arc::new(MatrixBindings(BTreeMap::from([
        (
            "lfo-1".parse().unwrap(),
            (
                serde_json::from_str("\"2\"").unwrap(),
                synth_modules::Lfo::new().descriptor(),
            ),
        ),
        (
            "flt-1".parse().unwrap(),
            (
                serde_json::from_str("\"3\"").unwrap(),
                synth_modules::Filter::new().descriptor(),
            ),
        ),
    ])))
}
fn saved(text: &str) -> SavedNativeParameters {
    SavedNativeParameters::parse(
        owner(),
        text,
        SavedParameterLimits {
            bytes: SavedParameterBytes::new(4096),
            entries: SavedParameterCount::new(65),
        },
    )
    .unwrap()
}
#[test]
fn matrix_requires_complete_unique_typed_snapshot_roles() {
    let module = synth_modules::ModMatrix::new();
    let good = module.get_params();
    let bindings = bindings();
    assert!(snapshot(owner(), &good, &bindings).is_ok());
    assert!(snapshot(owner(), &good[..64], &bindings).is_err());
    let mut duplicate = good.clone();
    duplicate.push(good[0]);
    assert!(snapshot(owner(), &duplicate, &bindings).is_err());
    let mut foreign = good.clone();
    foreign[0] = synth_core::Param::Oscillator(synth_core::OscillatorParam::Frequency(
        synth_core::Hertz::A4,
    ));
    assert!(snapshot(owner(), &foreign, &bindings).is_err());
    let mut outside = good.clone();
    outside[64] = Param::ModMatrix(ModMatrixParam::SlotEnabled(16, true));
    assert!(snapshot(owner(), &outside, &bindings).is_err());
}
#[test]
fn matrix_saved_invalid_values_references_and_aliases_never_saturate_or_default() {
    let module = synth_modules::ModMatrix::new();
    for raw in [
        r#"{"slot_1_amount":1.1}"#,
        r#"{"slot_1_amount":1.00000001}"#,
        r#"{"slot_1_amount":-1.00000001}"#,
        r#"{"slot_1_dest":"flt-1.nope","slot_1_enabled":false}"#,
        r#"{"slot_1_amount":-1.1}"#,
        r#"{"slot_1_amount":1e999}"#,
        r#"{"slot_1_source":"unknown"}"#,
        r#"{"slot_1_source":"lfo-999.out"}"#,
        r#"{"slot_1_dest":"flt-999.cutoff"}"#,
        r#"{"slot_1_source":"lfo-1.rate"}"#,
        r#"{"slot_1_source":"lfo-1.nope"}"#,
        r#"{"slot_1_source":0}"#,
        r#"{"grid_size":4}"#,
        r#"{"grid_size":0.5}"#,
        r#"{"grid_size":"wrong"}"#,
        r#"{"unknown":0}"#,
        r#"{"slot_1_amount":0.25,"Slot 1 Amount":0.5}"#,
    ] {
        assert!(
            prepare(
                owner(),
                &module.get_params(),
                &module.descriptor(),
                &saved(raw),
                bindings()
            )
            .is_err(),
            "{raw}"
        );
    }
}
#[test]
fn matrix_admission_compares_captured_effective_references_values_and_all_hidden_roles() {
    let constructor = synth_modules::ModMatrix::new();
    let descriptor = constructor.descriptor();
    let parameters = constructor.get_params();
    let raw = saved(
        r#"{"grid_size":"1x1","slot_16_source":"lfo-1.out","slot_16_dest":"flt-1.cutoff","slot_16_amount":0.25,"slot_16_enabled":0.75}"#,
    );
    let draft = || prepare(owner(), &parameters, &descriptor, &raw, bindings()).unwrap();
    let prepared = draft();
    assert_eq!(prepared.resolutions().len(), 5);
    assert_eq!(prepared.defaulted_fields().len(), 60);
    assert!(
        prepared
            .resolutions()
            .iter()
            .any(|r| r.key() == "slot_16_enabled"
                && r.raw() == "0.75"
                && r.paths() == ["/slots/15/enabled"]
                && r.encoding() == SavedValueEncoding::LegacyNumericBoolean)
    );
    let mut effective = synth_modules::ModMatrix::new();
    for parameter in [
        ModMatrixParam::GridSize(synth_core::params::ModMatrixGridSize::Grid1x1),
        ModMatrixParam::SlotSource(15, synth_core::SrcAddr::parse("lfo-1.out")),
        ModMatrixParam::SlotDestination(15, synth_core::DestAddr::parse("flt-1.cutoff")),
        ModMatrixParam::SlotAmount(15, synth_core::BipolarValue::new(0.25)),
        ModMatrixParam::SlotEnabled(15, true),
    ] {
        effective.set_param(Param::ModMatrix(parameter));
    }
    assert!(draft().admit(&effective.get_params()).is_ok());
    effective.set_param(Param::ModMatrix(ModMatrixParam::SlotAmount(
        15,
        synth_core::BipolarValue::new(0.5),
    )));
    assert!(matches!(
        draft().admit(&effective.get_params()),
        Err(SavedParameterError::Fidelity { .. })
    ));
    effective.set_param(Param::ModMatrix(ModMatrixParam::SlotAmount(
        15,
        synth_core::BipolarValue::new(0.25),
    )));
    effective.set_param(Param::ModMatrix(ModMatrixParam::SlotSource(
        15,
        Some(synth_core::SrcAddr::Macro(
            synth_core::params::MacroSource::Velocity,
        )),
    )));
    assert!(matches!(
        draft().admit(&effective.get_params()),
        Err(SavedParameterError::Fidelity { .. })
    ));
    assert!(draft().admit(&parameters[..64]).is_err());
}

#[test]
fn matrix_unknown_destination_refuses_even_when_disabled() {
    let module = synth_modules::ModMatrix::new();
    for raw in [
        r#"{"slot_1_dest":"flt-1.nope","slot_1_enabled":false}"#,
        r#"{"slot_1_dest":"flt-1.Cutoff"}"#,
    ] {
        assert!(
            prepare(
                owner(),
                &module.get_params(),
                &module.descriptor(),
                &saved(raw),
                bindings()
            )
            .is_err(),
            "{raw}"
        );
    }
}

#[test]
fn matrix_grid_negative_zero_selects_the_first_declared_grid_without_defaulting() {
    let constructor = synth_modules::ModMatrix::new();
    for raw in [
        r#"{"grid_size":-0}"#,
        r#"{"grid_size":-0.0}"#,
        r#"{"grid_size":-0e100}"#,
    ] {
        let prepared = prepare(
            owner(),
            &constructor.get_params(),
            &constructor.descriptor(),
            &saved(raw),
            bindings(),
        )
        .unwrap();
        let NodeDefinition::ModMatrix(matrix) = prepared.definition() else {
            panic!("matrix");
        };
        assert_eq!(
            matrix.grid_size(),
            synth_project_v2::choices::ModMatrixGridSize::Grid1x1
        );
        let mut effective = synth_modules::ModMatrix::new();
        effective.set_param(Param::ModMatrix(ModMatrixParam::GridSize(
            synth_core::params::ModMatrixGridSize::Grid1x1,
        )));
        assert!(prepared.admit(&effective.get_params()).is_ok());
    }
}
