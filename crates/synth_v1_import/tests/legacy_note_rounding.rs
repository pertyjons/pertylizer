//! Plain-`serde_json` double-rounding witness for legacy note-config scalars.
//!
//! Kept in its own default-feature integration test (matching its pre-Stage-0
//! placement in `serialization_probe/src/strict_json.rs`) because enabling
//! `serde_json/float_roundtrip` intentionally changes `serde_json`'s `f32`
//! parser from `f64`-then-`f32` to exact decimal-to-`f32`.

#[test]
fn legacy_note_scalar_rounding_matches_plain_serde_without_changing_native_decimal_rules() {
    use synth_project_v2::{note_grid::NoteGridConfig, sampling::UnitValue};
    use synth_v1_import::authoring::saved_note_config::*;
    let raw = "0.5000000298023224";
    let source: synth_core::NormalizedValue = serde_json::from_str(raw).unwrap();
    let native: UnitValue = serde_json::from_str(raw).unwrap();
    assert_eq!(source.as_f32(), 0.5);
    assert_ne!(source.as_f32(), native.as_normalized().as_f32());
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
