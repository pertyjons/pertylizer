//! Additional structural-repair tags without changing report V1/V2/V3 meanings.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use std::sync::Arc;
use synth_project_v2::{
    document::ProjectDocument, format::FormatReadLimits, json::CanonicalJsonDepth,
};
use synth_v1_import::conversion::{catalogue::Catalogue, report::*, source::*};
const SOURCE:&[u8]=b"{\"file_type\":\"project\",\"version\":\"1.1\",\"name\":\"Rack root\",\"sample_rate\":123,\"rows\":[{\"id\":1,\"name\":\"old\"}]}";
fn source() -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            SOURCE,
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(4096),
                values: JsonValueCount::new(100),
                pointers: JsonPointerBytes::new(4096),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(100_000),
        native_capture_bytes: ReportBytes::new(100_000),
        native_index_values: JsonValueCount::new(10000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn native() -> ProjectDocument {
    let (data, assets) = fixture::fixture();
    data.validate(&assets).unwrap()
}
fn pointer(text: &str) -> JsonPointer {
    JsonPointer::parse(text.into()).unwrap()
}
fn repair(field: &str) -> ReportAction {
    ReportAction::Normalized {
        destination: ReportDestination::SnapshotField {
            field: SnapshotFieldPath::parse(field.into()).unwrap(),
        },
        reason: Normalization::SourceRepair,
        policy: PolicyId::new("fixture_metadata_leaf_salvage_v1".into()).unwrap(),
        evidence: None,
    }
}
fn example(
    doc: &ProjectDocument,
    source: Arc<SourceCapture>,
    limits: ReportLimits,
) -> Result<ConversionReport, ReportError> {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new_v4(source, doc, &catalogue, limits)?;
    report.record(pointer("/name"), repair("/metadata/name"))?;
    report.record(pointer("/missing"), repair("/metadata/author"))?;
    report.record(
        pointer("/sample_rate"),
        ReportAction::Omitted {
            reason: Omission::SourceIgnored,
        },
    )?;
    report.record(
        pointer("/rows/0"),
        ReportAction::Omitted {
            reason: Omission::SourceShadowed,
        },
    )?;
    report.finish()
}
#[test]
fn version_four_wire_shape_missing_repair_and_exact_budget_are_pinned() {
    let doc = native();
    let source = source();
    let report = example(&doc, source.clone(), limits()).unwrap();
    let parsed: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    let mut actual = report.export_json().to_owned();
    for key in ["catalogue_revision", "native_semantic_digest"] {
        actual = actual.replace(parsed["header"][key].as_str().unwrap(), &format!("<{key}>"));
    }
    assert_eq!(
        actual,
        include_str!("fixtures/v1_report_export_v4.json").trim_end()
    );
    assert_eq!(parsed["entries"][1]["source"]["kind"], "missing");
    assert_eq!(parsed["entries"][1]["native_json"], "null");
    let mut exact = limits();
    exact.encoded_bytes = ReportBytes::new(report.export_json().len());
    assert_eq!(
        example(&doc, source.clone(), exact).unwrap().export_json(),
        report.export_json()
    );
    exact.encoded_bytes = ReportBytes::new(report.export_json().len() - 1);
    assert!(matches!(
        example(&doc, source, exact),
        Err(ReportError::Budget)
    ));
}
#[test]
fn every_older_profile_refuses_each_new_tag_and_poisoning_is_preserved() {
    let doc = native();
    let catalogue = Catalogue::builtin().unwrap();
    let source = source();
    for version in 1..=3 {
        for action in [
            repair("/metadata/name"),
            ReportAction::Omitted {
                reason: Omission::SourceIgnored,
            },
            ReportAction::Omitted {
                reason: Omission::SourceShadowed,
            },
        ] {
            let mut report = match version {
                1 => ReportBuilder::new(source.primary().clone(), &doc, &catalogue, limits())
                    .unwrap(),
                2 => ReportBuilder::new_v2(source.primary().clone(), &doc, &catalogue, limits())
                    .unwrap(),
                _ => ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap(),
            };
            assert!(matches!(
                report.record(pointer("/name"), action),
                Err(ReportError::Version)
            ));
            assert!(matches!(report.finish(), Err(ReportError::Failed)));
        }
    }
}
#[test]
fn repair_cannot_fabricate_missing_parents_or_ignore_absent_values() {
    let doc = native();
    let catalogue = Catalogue::builtin().unwrap();
    for (path, action) in [
        ("/missing/child", repair("/metadata/name")),
        (
            "/missing",
            ReportAction::Omitted {
                reason: Omission::SourceIgnored,
            },
        ),
        (
            "/missing",
            ReportAction::Omitted {
                reason: Omission::SourceShadowed,
            },
        ),
    ] {
        let mut report = ReportBuilder::new_v4(source(), &doc, &catalogue, limits()).unwrap();
        assert!(matches!(
            report.record(pointer(path), action),
            Err(ReportError::Source)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}
#[test]
fn structural_repair_never_turns_a_missing_archive_member_into_input() {
    let doc = native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut capture = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(2),
        CaptureLimits {
            members: SourceMemberCount::new(2),
            names: SourceNameBytes::new(100),
            payload: SourcePayloadBytes::new(4096),
            values: JsonValueCount::new(100),
            pointers: JsonPointerBytes::new(4096),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    capture
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            SOURCE,
        )
        .unwrap();
    let blob = SourceMemberName::parse("other.bin".into()).unwrap();
    capture.admit_member(&blob, b"opaque").unwrap();
    let capture = Arc::new(capture.finish().unwrap());
    let missing = capture
        .coordinate(
            &SourceMemberName::parse("metadata.json".into()).unwrap(),
            JsonPointer::root(),
        )
        .unwrap();
    let mut report = ReportBuilder::new_v4(capture.clone(), &doc, &catalogue, limits()).unwrap();
    assert!(matches!(
        report.record_at(missing.clone(), repair("/metadata/author")),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
    for reason in [Omission::SourceIgnored, Omission::SourceShadowed] {
        for coordinate in [
            missing.clone(),
            capture.coordinate(&blob, JsonPointer::root()).unwrap(),
        ] {
            let mut report =
                ReportBuilder::new_v4(capture.clone(), &doc, &catalogue, limits()).unwrap();
            assert!(matches!(
                report.record_at(coordinate, ReportAction::Omitted { reason }),
                Err(ReportError::Source)
            ));
            assert!(matches!(report.finish(), Err(ReportError::Failed)));
        }
    }
}
