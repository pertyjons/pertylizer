//! Metadata construction and source/candidate-bound report evidence.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use std::sync::Arc;
use synth_project_v2::format::FormatReadLimits;
use synth_v1_import::conversion::{catalogue::Catalogue, project::*, report::*, source::*};
fn source(fields: &str) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode(
            Arc::from(format!(
                r#"{{"file_type":"project","version":"1.1",{fields}}}"#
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
fn convert(source: &Arc<SourceDocument>) -> ConvertedProjectMetadata {
    convert_project_metadata(source.clone(), SourceRecordFieldCount::new(50)).unwrap()
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(100_000),
        native_capture_bytes: ReportBytes::new(100_000),
        native_index_values: JsonValueCount::new(10_000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
#[test]
fn object_and_sequence_metadata_keep_separate_song_and_project_authors() {
    for fields in [
        r#""song":{"name":"\u00e5","author":"Song credit","description":"Intent"},"author":{"name":"Project credit","email":"mail","website":"site","license":"license"}"#,
        r#""song":["\u00e5","Song credit","Intent"],"author":["Project credit","mail","site","license"]"#,
    ] {
        let source = source(fields);
        let converted = convert(&source);
        assert_eq!(converted.metadata().name, "å");
        assert_eq!(converted.metadata().song_author, "Song credit");
        assert_eq!(converted.metadata().description, "Intent");
        assert_eq!(
            converted.metadata().author.as_ref().unwrap().name,
            "Project credit"
        );
        let (mut candidate, assets) = fixture::fixture();
        candidate.metadata = converted.metadata().clone();
        let native = candidate.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new(source.clone(), &native, &catalogue, limits()).unwrap();
        converted.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        assert_eq!(report.entries().count(), 7);
        assert!(
            report
                .entries()
                .all(|entry| matches!(entry.action(), ReportAction::Exact { .. }))
        );
        let entry = report.entries().next().unwrap();
        assert_eq!(entry.original(), Some(r#""\u00e5""#));
        assert_eq!(entry.native_json(), Some("\"å\""));
        assert_eq!(
            entry.path().as_str(),
            if fields.contains("\"song\":[") {
                "/song/0"
            } else {
                "/song/name"
            }
        );
    }
}
#[test]
fn missing_invalid_and_null_fields_get_explicit_distinct_repairs() {
    let source = source(r#""song":{"name":false,"author":null},"author":["Credit",null]"#);
    let converted = convert(&source);
    assert_eq!(converted.metadata().name, "");
    assert_eq!(converted.metadata().song_author, "");
    let author = converted.metadata().author.as_ref().unwrap();
    assert_eq!(author.name, "Credit");
    assert_eq!(author.email, "");
    let (mut candidate, assets) = fixture::fixture();
    candidate.metadata = converted.metadata().clone();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new(source, &native, &catalogue, limits()).unwrap();
    converted.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    let reasons: Vec<_> = report
        .entries()
        .map(|entry| match entry.action() {
            ReportAction::Normalized { reason, .. } => Some(*reason),
            ReportAction::Exact { .. } => None,
            action => panic!("{action:?}"),
        })
        .collect();
    assert_eq!(
        reasons,
        vec![
            Some(Normalization::NativeDefault),
            Some(Normalization::NativeDefault),
            Some(Normalization::SourceDefault),
            None,
            Some(Normalization::NativeDefault),
            Some(Normalization::SourceDefault),
            Some(Normalization::SourceDefault)
        ]
    );
    assert_eq!(report.entries().nth(5).unwrap().path().as_str(), "/author");
}
#[test]
fn credit_absence_invalid_owner_and_unknown_fields_are_not_silently_conflated() {
    for (field, expected) in [
        ("", Normalization::SourceDefault),
        (",\"author\":false", Normalization::NativeAbsence),
    ] {
        let source = source(&format!("\"song\":null{field}"));
        let converted = convert(&source);
        assert!(converted.metadata().author.is_none());
        let (mut candidate, assets) = fixture::fixture();
        candidate.metadata = converted.metadata().clone();
        let native = candidate.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new(source, &native, &catalogue, limits()).unwrap();
        converted.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        assert!(matches!(report.entries().last().unwrap().action(),
            ReportAction::Normalized { reason, .. } if *reason == expected));
    }
    for fields in [
        r#""song":{},"author":{"extra/key":1e1000}"#,
        r#""song":{},"author":["","","","",1e1000]"#,
    ] {
        let source = source(fields);
        let converted = convert(&source);
        let (mut candidate, assets) = fixture::fixture();
        candidate.metadata = converted.metadata().clone();
        let native = candidate.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new(source, &native, &catalogue, limits()).unwrap();
        converted.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        let last = report.entries().last().unwrap();
        assert_eq!(last.original(), Some("1e1000"));
        assert!(matches!(
            last.action(),
            ReportAction::Omitted {
                reason: Omission::UnknownField
            }
        ));
    }
}
#[test]
fn report_rejects_foreign_source_changed_metadata_and_budget_exhaustion() {
    let source = source(r#""song":{"name":"Original"},"author":null"#);
    for case in 0..3 {
        let converted = convert(&source);
        let (mut candidate, assets) = fixture::fixture();
        candidate.metadata = converted.metadata().clone();
        if case == 1 {
            candidate.metadata.name = "Changed".into();
        }
        let native = candidate.validate(&assets).unwrap();
        let selected = if case == 0 {
            Arc::new(
                SourceDocument::decode(
                    Arc::from(source.text()),
                    SourceLimits {
                        envelope: FormatReadLimits::DEFAULT,
                        values: JsonValueCount::new(1000),
                        pointer_bytes: JsonPointerBytes::new(100_000),
                    },
                )
                .unwrap(),
            )
        } else {
            source.clone()
        };
        let mut budget = limits();
        if case == 2 {
            budget.entries = ReportEntries::new(1);
        }
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new(selected, &native, &catalogue, budget).unwrap();
        assert!(converted.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}
#[test]
fn nested_record_budget_failure_aborts_metadata_construction() {
    let source = source(
        r#""song":{},"author":{"name":"x","email":"y","website":"z","license":"l","a":1,"b":2}"#,
    );
    assert!(matches!(
        convert_project_metadata(source, SourceRecordFieldCount::new(5)),
        Err(ProjectMetadataError::Record(SourceRecordError::Limit))
    ));
}

#[test]
fn missing_object_fields_keep_missing_coordinates_without_embedding_large_parents() {
    for fields in [
        format!(
            "\"padding\":{}",
            serde_json::to_string(&"x".repeat(200_000)).unwrap()
        ),
        r#""song":{},"author":{}"#.to_owned(),
    ] {
        let source = source(&fields);
        let converted = convert(&source);
        let (mut candidate, assets) = fixture::fixture();
        candidate.metadata = converted.metadata().clone();
        let native = candidate.validate(&assets).unwrap();
        let catalogue = Catalogue::builtin().unwrap();
        let mut report = ReportBuilder::new(source, &native, &catalogue, limits()).unwrap();
        converted.emit_report(&mut report).unwrap();
        let report = report.finish().unwrap();
        let paths: Vec<_> = report
            .entries()
            .map(|entry| {
                assert!(entry.original().is_none());
                entry.path().as_str().to_owned()
            })
            .collect();
        if fields.starts_with("\"padding\"") {
            assert_eq!(paths, ["/song", "/song", "/song", "/author"]);
        } else {
            assert_eq!(
                paths,
                [
                    "/song/name",
                    "/song/author",
                    "/song/description",
                    "/author/name",
                    "/author/email",
                    "/author/website",
                    "/author/license"
                ]
            );
        }
    }
}
