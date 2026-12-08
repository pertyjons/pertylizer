//! `serde_json` rounding witness for legacy note-config scalars.
//!
//! `SavedLegacyNoteConfig` delegates scalar parsing to `serde_json`, whereas
//! native `UnitValue` parses decimal lexemes directly to `f32`. Under plain
//! `serde_json` (without `float_roundtrip`, e.g. `cargo test -p synth_v1_import`),
//! `"0.5000000298023224"` double-rounds via `f64` to `0.5` while `UnitValue`
//! rounds directly to `0.50000006`. Under `--workspace`, `jsonschema` enables
//! `serde_json/float_roundtrip`, so both `serde_json` and `UnitValue` round to
//! `0.50000006`; in both configurations `SavedLegacyNoteConfig` matches
//! `serde_json` and native `UnitValue` rejects out-of-domain decimals.

#[test]
fn legacy_note_scalar_rounding_matches_plain_serde_without_changing_native_decimal_rules() {
    use synth_project_v2::{note_grid::NoteGridConfig, sampling::UnitValue};
    use synth_v1_import::authoring::saved_note_config::*;
    let raw = "0.5000000298023224";
    let plain_f32: f32 = serde_json::from_str(raw).unwrap();
    let source: synth_core::NormalizedValue = serde_json::from_str(raw).unwrap();
    let native: UnitValue = serde_json::from_str(raw).unwrap();
    assert_eq!(source.as_f32(), plain_f32);
    assert_eq!(native.as_normalized().as_f32(), 0.50000006);
    if plain_f32 == 0.5 {
        assert_ne!(source.as_f32(), native.as_normalized().as_f32());
    } else {
        // Unified workspace builds enable `serde_json/float_roundtrip` via `jsonschema`.
        assert_eq!(plain_f32, 0.50000006);
    }
    let text = format!("{{\"ProbabilityGate\":{{\"probability\":{raw}}}}}");
    let projected = SavedLegacyNoteConfig::parse(
        &text,
        LegacyNoteConfigLimits {
            bytes: LegacyNoteConfigBytes::new(text.len()),
            step_levels: LegacyNoteConfigEntries::new(0),
            custom_offsets: LegacyNoteConfigEntries::new(0),
        },
    )
    .unwrap()
    .project()
    .unwrap();
    let NoteGridConfig::ProbabilityGate { probability, .. } = projected.config() else {
        panic!("probability")
    };
    assert_eq!(probability.as_normalized().as_f32(), source.as_f32());
    for raw in ["1.00000000000000001", "-0.00000000000000001", "1e-1000"] {
        assert!(serde_json::from_str::<UnitValue>(raw).is_err());
    }
}
