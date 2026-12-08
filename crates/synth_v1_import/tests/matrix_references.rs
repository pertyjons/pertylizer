//! Exact root Matrix string prepass versus numeric and foreign identity routes.
use std::sync::Arc;
use synth_core::{
    ModuleType,
    params::{ModMatrixParam, Param, SamplerParam},
};
use synth_project_v2::format::{FormatReadLimits, LegacyProjectVersion};
use synth_v1_import::{
    authoring::{saved_modules::SavedModuleCount, saved_parameters::LegacyParameterLookup},
    conversion::{catalogue::Catalogue, matrix::*, source::*},
};
fn source(modules: &str) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"1.1","patch":{{"modules":{modules}}}}}"#
            )),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    )
}
fn census(modules: &str) -> MatrixReferenceCensus {
    MatrixReferenceCensus::capture(
        source(modules),
        JsonPointer::parse("/patch".into()).unwrap(),
        SavedModuleCount::new(100),
    )
    .unwrap()
}
fn addresses(value: &MatrixReferenceValue) -> Option<String> {
    match value.requested() {
        Param::ModMatrix(ModMatrixParam::SlotSource(_, value)) => {
            value.as_ref().map(synth_core::SrcAddr::to_address_string)
        }
        Param::ModMatrix(ModMatrixParam::SlotDestination(_, value)) => {
            value.as_ref().map(synth_core::DestAddr::to_address_string)
        }
        _ => panic!("reference request"),
    }
}
#[test]
fn raw_prefix_census_keeps_zero_duplicates_stale_types_and_skipped_visualizers() {
    let census = census(
        r#"[{"id":"env-9","type":"envelope"},{"id":"env-3","type":"level_meter"},{"id":"env-03","type":"noise"},{"id":"env-0"},{"id":"bad-id"},null]"#,
    );
    assert_eq!(
        census
            .instances(ModuleType::Envelope)
            .iter()
            .map(|v| v.as_u16())
            .collect::<Vec<_>>(),
        [0, 3, 3, 9]
    );
    assert!(census.instances(ModuleType::Noise).is_empty());
    assert_eq!(census.scope().as_str(), "/patch");
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
        .unwrap();
    let parameter = module
        .parameter("slot_1_source", LegacyParameterLookup::Patch)
        .unwrap();
    let value = census
        .interpret(parameter, "slot_1_source", r#""env2""#)
        .unwrap();
    assert_eq!(addresses(&value).as_deref(), Some("env-3.out"));
    assert_eq!(value.upgraded_address(), Some("env-3.out"));
}
#[test]
fn string_suffix_upgrade_display_alias_and_plain_parse_fallback_stay_distinct() {
    let references = census(r#"[{"id":"env-6"},{"id":"env-5"},{"id":"flt-8"},{"id":"flt-7"}]"#);
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
        .unwrap();
    for (key, raw, expected, upgraded) in [
        ("slot_1_source", r#""env2""#, Some("env-6.out"), true),
        (
            "slot_1_dest",
            r#""flt2_cutoff""#,
            Some("flt-8.cutoff"),
            true,
        ),
        (
            "slot_1_source",
            r#""env-0007.out""#,
            Some("env-7.out"),
            false,
        ),
        ("slot_1_source", r#""none""#, None, false),
        ("slot_1_source", r#""invalid""#, None, false),
    ] {
        let parameter = module.parameter(key, LegacyParameterLookup::Patch).unwrap();
        let value = references.interpret(parameter, key, raw).unwrap();
        assert_eq!(addresses(&value).as_deref(), expected);
        assert_eq!(value.upgraded_address().is_some(), upgraded);
        assert_eq!(value.original(), raw);
        assert!(value.common_interpretation().is_none());
    }
    let table: serde_json::Value =
        serde_json::from_str(include_str!("../src/conversion/catalogue.json")).unwrap();
    let alias = table["modules"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["kind"] == "mod_matrix")
        .unwrap()["parameters"]
        .as_array()
        .unwrap()
        .iter()
        .find(|p| p["type_id"] == "slot_1_source")
        .unwrap()["name"]
        .as_str()
        .unwrap();
    assert!(!alias.ends_with("_source"));
    let parameter = module
        .parameter(alias, LegacyParameterLookup::Patch)
        .unwrap();
    let value = references.interpret(parameter, alias, r#""env2""#).unwrap();
    assert_eq!(addresses(&value).as_deref(), Some("env-2.out"));
    let empty = census("[]");
    let value = empty
        .interpret(parameter, "slot_1_source", r#""env2""#)
        .unwrap();
    assert_eq!(addresses(&value).as_deref(), Some("env-2.out"));
}
#[test]
fn numeric_bool_overflow_and_foreign_ids_never_use_positional_string_upgrade() {
    let census = census(r#"[{"id":"env-5"},{"id":"env-6"},{"id":"flt-7"},{"id":"flt-8"}]"#);
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
        .unwrap();
    for (key, raw, expected) in [
        ("slot_1_source", "4.75", Some("env-2.out")),
        ("slot_1_dest", "11.75", Some("flt-2.cutoff")),
        ("slot_1_source", "true", Some("lfo-1.out")),
        ("slot_1_dest", "true", Some("osc-1.pitch")),
        ("slot_1_source", "false", None),
        ("slot_1_source", "-1", None),
        ("slot_1_source", "1e39", None),
    ] {
        let parameter = module.parameter(key, LegacyParameterLookup::Patch).unwrap();
        let value = census.interpret(parameter, key, raw).unwrap();
        assert_eq!(addresses(&value).as_deref(), expected);
        assert!(value.upgraded_address().is_none());
        assert!(value.common_interpretation().unwrap().scalar().is_some());
    }
    let parameter = module
        .parameter("slot_1_source", LegacyParameterLookup::Patch)
        .unwrap();
    let value = census
        .interpret(
            parameter,
            "slot_1_source",
            r#"{"sample_id":18446744073709551615}"#,
        )
        .unwrap();
    let Param::Sampler(SamplerParam::SampleSelect(id)) = value.requested() else {
        panic!("foreign identity")
    };
    assert_eq!(id.as_u64(), u64::MAX);
    assert!(value.common_interpretation().unwrap().scalar().is_none());
}
#[test]
fn source_pool_limits_and_parameter_profile_mismatches_refuse() {
    assert!(matches!(
        MatrixReferenceCensus::capture(
            source("[{}]"),
            JsonPointer::parse("/patch".into()).unwrap(),
            SavedModuleCount::new(0)
        ),
        Err(MatrixReferenceError::Limit)
    ));
    assert!(
        MatrixReferenceCensus::capture(
            source("null"),
            JsonPointer::parse("/patch".into()).unwrap(),
            SavedModuleCount::new(10)
        )
        .is_err()
    );
    let census = census("[]");
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_0, ModuleType::ModMatrix)
        .unwrap();
    assert!(matches!(
        census.interpret(
            module
                .parameter("slot_1_source", LegacyParameterLookup::Patch)
                .unwrap(),
            "slot_1_source",
            "0"
        ),
        Err(MatrixReferenceError::Parameter)
    ));
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::ModMatrix)
        .unwrap();
    assert!(matches!(
        census.interpret(
            module
                .parameter("slot_1_amount", LegacyParameterLookup::Patch)
                .unwrap(),
            "slot_1_amount",
            "0"
        ),
        Err(MatrixReferenceError::Parameter)
    ));
}
