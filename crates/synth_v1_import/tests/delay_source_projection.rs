//! V1 NoteDelay source projection retains full requests and marks defaulted fields.
use serde_json::json;
use synth_project_v2::note_grid::{NoteDelayVersion, NoteGridConfig};
use synth_sequencer::note_graph::NoteDelay;
use synth_v1_import::authoring::saved_note_config::{
    LegacyNoteConfigBytes, LegacyNoteConfigDisposition, LegacyNoteConfigEntries,
    LegacyNoteConfigLimits, SavedLegacyNoteConfig,
};

#[test]
fn source_projection_retains_full_requests_and_distinguishes_defaulted_fields() {
    let source_limits = LegacyNoteConfigLimits {
        bytes: LegacyNoteConfigBytes::new(4096),
        step_levels: LegacyNoteConfigEntries::new(32),
        custom_offsets: LegacyNoteConfigEntries::new(32),
    };
    for raw in u8::MIN..=u8::MAX {
        let text =
            json!({"NoteDelay":{"delay_ticks":u32::MAX,"repeats":raw,"feedback":0.5}}).to_string();
        let legacy: NoteDelay = serde_json::from_str(
            &json!({"delay_ticks":u32::MAX,"repeats":raw,"feedback":0.5}).to_string(),
        )
        .unwrap();
        let projection = SavedLegacyNoteConfig::parse(&text, source_limits)
            .unwrap()
            .project()
            .unwrap();
        let NoteGridConfig::Delay {
            version: NoteDelayVersion,
            delay,
            repeats,
            feedback,
        } = projection.config()
        else {
            panic!()
        };
        assert_eq!(delay.requested(), legacy.delay_ticks.0);
        assert_eq!(repeats.requested(), legacy.repeats);
        assert_eq!(
            feedback.as_normalized().as_f32().to_bits(),
            legacy.feedback.as_f32().to_bits()
        );
        assert_eq!(delay.effective_spacing(), None);
        let fields = projection.receipt().fields();
        for (field, expected) in [
            ("delay_ticks", u32::MAX.to_string()),
            ("repeats", raw.to_string()),
        ] {
            let row = fields.iter().find(|row| row.field() == field).unwrap();
            assert_eq!(row.raw(), Some(expected.as_str()));
            assert_eq!(row.projected(), expected);
            assert_eq!(row.disposition(), LegacyNoteConfigDisposition::Retained);
        }
    }
    let defaults = SavedLegacyNoteConfig::parse(r#"{"NoteDelay":{}}"#, source_limits)
        .unwrap()
        .project()
        .unwrap();
    let NoteGridConfig::Delay {
        delay,
        repeats,
        feedback,
        ..
    } = defaults.config()
    else {
        panic!()
    };
    assert_eq!(delay.requested(), 480);
    assert_eq!(repeats.requested(), 3);
    assert_eq!(
        feedback.as_normalized().as_f32().to_bits(),
        NoteDelay::default().feedback.as_f32().to_bits()
    );
    assert!(
        defaults
            .receipt()
            .fields()
            .iter()
            .all(|row| row.raw().is_none()
                && row.disposition() == LegacyNoteConfigDisposition::Defaulted)
    );
}
