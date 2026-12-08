//! Actual V1 request/default values through the canonical publication/copy path.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod canonical_fixture;

use synth_project_v2::{
    authoring::{
        copy::{CopyByteCount, CopyChoiceCount, CopyEntityCount, CopyLimits},
        note_rack::{NoteRackDraft, NoteRackStage},
        revision::{OpenInstanceCount, OpenInstanceRegistry},
    },
    document::ProjectDocument,
    json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
    note_grid::{ChordSelection, NoteGridAnalysisLimits, NoteGridConfig},
};
use synth_sequencer::{NoteModuleConfig, NoteProcessor};
use synth_v1_import::authoring::saved_note_config::{
    LegacyNoteConfigBytes, LegacyNoteConfigDisposition, LegacyNoteConfigEntries,
    LegacyNoteConfigLimits, LegacyNoteConfigProjection, SavedLegacyNoteConfig,
};

fn project(text: &str) -> LegacyNoteConfigProjection {
    SavedLegacyNoteConfig::parse(
        text,
        LegacyNoteConfigLimits {
            bytes: LegacyNoteConfigBytes::new(text.len()),
            step_levels: LegacyNoteConfigEntries::new(16),
            custom_offsets: LegacyNoteConfigEntries::new(16),
        },
    )
    .unwrap()
    .project()
    .unwrap()
}

fn assert_published_reloaded_and_copied(config: &NoteGridConfig) {
    let (candidate, assets) = canonical_fixture::fixture();
    let pattern = candidate.patterns[0].id;
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(2));
    let mut owner = registry
        .open_with(candidate, assets, |bytes| {
            bytes.fill(19);
            Ok(())
        })
        .unwrap();
    let before = owner.snapshot();
    let prepared = owner
        .prepare_pattern_note_rack(
            before.revision().expected(),
            pattern,
            NoteRackDraft {
                name: "Source requests".into(),
                description: String::new(),
                color: None,
                stages: vec![NoteRackStage {
                    description: String::new(),
                    config: config.clone(),
                }],
            },
            NoteGridAnalysisLimits {
                nodes: 8.try_into().unwrap(),
                edges: 8.try_into().unwrap(),
            },
        )
        .unwrap();
    assert_eq!(
        prepared.candidate().data().note_graphs[0].nodes[0].config,
        *config
    );
    assert_eq!(
        owner.commit(prepared).unwrap().effect(),
        synth_project_v2::authoring::revision::SnapshotEffect::Published
    );
    let published = owner.snapshot();
    assert_eq!(
        published.document().data().note_graphs[0].nodes[0].config,
        *config
    );
    assert!(before.document().data().note_graphs.is_empty());

    let text = serde_json::to_string(published.document()).unwrap();
    let reloaded = ProjectDocument::decode_json(
        &text,
        published.assets(),
        CanonicalJsonLimits {
            bytes: CanonicalJsonBytes::new(text.len()),
            depth: CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    assert_eq!(reloaded.data(), published.document().data());
    let independent = registry
        .copy_independent_with(
            published.clone(),
            &[],
            CopyLimits {
                selected_entities: CopyEntityCount::new(128),
                binding_choices: CopyChoiceCount::new(128),
                captured_document_bytes: CopyByteCount::new(1_048_576),
                prepared_document_bytes: CopyByteCount::new(1_048_576),
                referenced_asset_bytes: CopyByteCount::new(0),
            },
            |bytes| {
                bytes.fill(29);
                Ok(())
            },
            |bytes| {
                bytes.fill(31);
                Ok(())
            },
        )
        .unwrap();
    let copied = independent.snapshot();
    assert_ne!(
        copied.document().data().allocation.namespace(),
        published.document().data().allocation.namespace()
    );
    assert_eq!(
        copied.document().data().note_graphs[0].nodes[0].config,
        *config
    );
    assert_eq!(
        owner.snapshot().document().data(),
        published.document().data()
    );
}

#[test]
fn every_v1_octave_request_survives_source_defaults_publication_reload_and_copy() {
    for raw in u8::MIN..=u8::MAX {
        let text = format!(r#"{{"Processor":{{"Arpeggiator":{{"octaves":{raw}}}}}}}"#);
        let legacy: NoteModuleConfig = serde_json::from_str(&text).unwrap();
        let NoteModuleConfig::Processor(NoteProcessor::Arpeggiator(arp)) = &legacy else {
            panic!("actual V1 arpeggiator")
        };
        assert_eq!(arp.octaves, raw);
        let projected = project(&text);
        let materialized = project(&serde_json::to_string(&legacy).unwrap());
        assert_eq!(
            projected.config(),
            materialized.config(),
            "actual V1 defaults for {raw}"
        );
        let NoteGridConfig::Arpeggiator(native) = projected.config() else {
            panic!("canonical arpeggiator")
        };
        assert_eq!(native.octaves.requested(), raw);
        assert_eq!(native.octaves.effective().get(), arp.octaves.clamp(1, 4));
        let row = projected
            .receipt()
            .fields()
            .iter()
            .find(|row| row.field() == "octaves")
            .unwrap();
        assert_eq!(row.raw(), Some(raw.to_string().as_str()));
        assert_eq!(row.projected(), raw.to_string());
        assert_eq!(row.disposition(), LegacyNoteConfigDisposition::Retained);
        assert_published_reloaded_and_copied(projected.config());
    }
}

#[test]
fn every_v1_chord_count_keeps_the_entire_bank_and_matches_the_live_prefix() {
    let bank = [-12_i8, 0, 3, 7, 11, 16, 23, 31];
    for raw in u8::MIN..=u8::MAX {
        let text =
            serde_json::json!({"Processor":{"Chord":{"intervals":bank,"count":raw}}}).to_string();
        let legacy: NoteModuleConfig = serde_json::from_str(&text).unwrap();
        let NoteModuleConfig::Processor(NoteProcessor::Chord(chord)) = &legacy else {
            panic!("actual V1 chord")
        };
        let projected = project(&text);
        let materialized = project(&serde_json::to_string(&legacy).unwrap());
        assert_eq!(
            projected.config(),
            materialized.config(),
            "actual V1 defaults for {raw}"
        );
        let NoteGridConfig::Chord {
            intervals,
            selection,
            ..
        } = projected.config()
        else {
            panic!("canonical chord")
        };
        assert_eq!(intervals.iter().map(|v| v.get()).collect::<Vec<_>>(), bank);
        let ChordSelection::Prefix(count) = selection else {
            panic!("source count must stay an explicit request")
        };
        assert_eq!(count.get(), u32::from(raw));
        assert_eq!(
            selection
                .active_intervals(intervals)
                .iter()
                .map(|v| v.get())
                .collect::<Vec<_>>(),
            chord.intervals()
        );
        let row = projected
            .receipt()
            .fields()
            .iter()
            .find(|row| row.field() == "count")
            .unwrap();
        assert_eq!(row.raw(), Some(raw.to_string().as_str()));
        assert_eq!(row.projected(), raw.to_string());
        assert_eq!(
            row.disposition(),
            LegacyNoteConfigDisposition::InterpretedV1
        );
        assert_published_reloaded_and_copied(projected.config());
    }
}

#[test]
fn omitted_request_defaults_match_actual_v1_and_remain_explicit_in_receipts() {
    for (kind, field, expected) in [("Arpeggiator", "octaves", "1"), ("Chord", "count", "3")] {
        let text = format!(r#"{{"Processor":{{"{kind}":{{}}}}}}"#);
        let legacy: NoteModuleConfig = serde_json::from_str(&text).unwrap();
        let projected = project(&text);
        assert_eq!(
            projected.config(),
            project(&serde_json::to_string(&legacy).unwrap()).config()
        );
        let row = projected
            .receipt()
            .fields()
            .iter()
            .find(|row| row.field() == field)
            .unwrap();
        assert_eq!(row.raw(), None);
        assert_eq!(row.projected(), expected);
        assert_eq!(row.disposition(), LegacyNoteConfigDisposition::Defaulted);
        assert_published_reloaded_and_copied(projected.config());
    }
}

#[test]
fn wider_native_domains_do_not_admit_invalid_v1_request_tokens() {
    for (kind, field) in [("Arpeggiator", "octaves"), ("Chord", "count")] {
        for token in [
            "-1", "256", "1.0", "1e0", "null", "true", "\"1\"", "[]", "{}",
        ] {
            let text = format!(r#"{{"Processor":{{"{kind}":{{"{field}":{token}}}}}}}"#);
            assert!(
                serde_json::from_str::<NoteModuleConfig>(&text).is_err(),
                "V1 {text}"
            );
            let result = SavedLegacyNoteConfig::parse(
                &text,
                LegacyNoteConfigLimits {
                    bytes: LegacyNoteConfigBytes::new(text.len()),
                    step_levels: LegacyNoteConfigEntries::new(16),
                    custom_offsets: LegacyNoteConfigEntries::new(16),
                },
            )
            .and_then(SavedLegacyNoteConfig::project);
            let error = result.unwrap_err().to_string();
            assert!(error.contains(field), "{text}: {error}");
        }
    }
}
