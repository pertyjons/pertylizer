//! Explicit standalone sources never acquire project capture/report authority.
#[path = "support/project_runtime_conversion_limits.rs"]
mod conversion_limits;
#[path = "support/note_rack_fixture.rs"]
mod fixture;
use std::sync::Arc;
use synth_project_v2::{
    conversion::{
        catalogue::Catalogue,
        project::{
            ProjectCensusError, ProjectGlobalControlsError, ProjectMetadataError,
            ProjectOwnerCensus, ProjectRecordKind, ProjectSourceRecord, ProjectTransportError,
            SourceRecordError, convert_project_global_controls, convert_project_metadata,
            convert_project_transport,
        },
        report::{ReportBuilder, ReportError},
        source::{
            ConversionSourceKind, JsonPointer, JsonPointerBytes, JsonValueCount, SourceDocument,
            SourceError, SourceLimits, StandaloneSourceKind as Kind,
        },
    },
    format::{FormatReadLimits, LegacyProjectVersion},
    json::{CanonicalJsonBytes, CanonicalJsonDepth},
};
fn limits() -> SourceLimits {
    SourceLimits {
        envelope: FormatReadLimits::DEFAULT,
        values: JsonValueCount::new(1000),
        pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn decode(text: &str, kind: Kind) -> Result<SourceDocument, SourceError> {
    SourceDocument::decode_standalone(Arc::from(text), kind, limits())
}
#[test]
fn exact_standalone_text_and_coordinates_have_no_project_envelope_or_defaults() {
    let text = " { \"name\":\"å\", \"version\":\"author revision\", \"modules\":[], \"connections\":[], \"unknown/~\": -0.000e0 } ";
    for kind in [Kind::Patch, Kind::GroupTemplate] {
        let source = decode(text, kind).unwrap();
        assert_eq!(source.text(), text);
        assert_eq!(source.kind(), ConversionSourceKind::Standalone(kind));
        assert_eq!(source.version(), LegacyProjectVersion::V1_1);
        assert_eq!(
            source.value(&JsonPointer::parse("/unknown~1~0".into()).unwrap()),
            Some("-0.000e0")
        );
        assert_eq!(
            source.value(&JsonPointer::root().member("version")),
            Some("\"author revision\"")
        );
        for absent in [
            "file_type",
            "format",
            "instruments",
            "song",
            "seed",
            "settings",
        ] {
            assert!(source.value(&JsonPointer::root().member(absent)).is_none());
        }
        assert!(SourceDocument::decode(Arc::from(text), limits()).is_err());
    }
}
#[test]
fn explicit_standalone_entry_refuses_project_native_markers_and_nonobjects() {
    for kind in [Kind::Patch, Kind::GroupTemplate] {
        for text in [
            "[]",
            "null",
            "1",
            r#"{"file_type":"project","version":"1.1"}"#,
            r#"{"format":"pertylizer-project","version":2}"#,
            r#"{"format":"pertylizer-project","version":3}"#,
            r#"{"format":null,"modules":[]}"#,
        ] {
            assert!(
                matches!(decode(text, kind), Err(SourceError::StandaloneKind)),
                "{text}"
            );
        }
        assert!(matches!(
            decode(r#"{"modules":[],"mod\u0075les":[]}"#, kind),
            Err(SourceError::Duplicate(_))
        ));
    }
    let project = SourceDocument::decode(
        Arc::from(r#"{"file_type":"project","version":"1.1"}"#),
        limits(),
    )
    .unwrap();
    assert_eq!(project.kind(), ConversionSourceKind::Project);
}
#[test]
fn standalone_indexing_enforces_original_bytes_values_and_pointer_limits() {
    let text = r#"{"modules":[],"connections":[],"unknown":{"x":1}}"#;
    let mut exact = limits();
    exact.envelope.json.bytes = CanonicalJsonBytes::new(text.len());
    exact.envelope.json.depth = CanonicalJsonDepth::try_from(2).unwrap();
    let source = SourceDocument::decode_standalone(Arc::from(text), Kind::Patch, exact).unwrap();
    exact.values = JsonValueCount::new(source.locations().count());
    exact.pointer_bytes =
        JsonPointerBytes::new(source.locations().map(|path| path.as_str().len()).sum());
    assert!(SourceDocument::decode_standalone(Arc::from(text), Kind::Patch, exact).is_ok());
    let mut short = exact;
    short.envelope.json.bytes = CanonicalJsonBytes::new(text.len() - 1);
    assert!(matches!(
        SourceDocument::decode_standalone(Arc::from(text), Kind::Patch, short),
        Err(SourceError::Bytes)
    ));
    short = exact;
    short.envelope.json.depth = CanonicalJsonDepth::try_from(1).unwrap();
    assert!(matches!(
        SourceDocument::decode_standalone(Arc::from(text), Kind::Patch, short),
        Err(SourceError::Depth)
    ));
    short = exact;
    short.values = JsonValueCount::new(exact.values.get() - 1);
    assert!(matches!(
        SourceDocument::decode_standalone(Arc::from(text), Kind::Patch, short),
        Err(SourceError::Index)
    ));
    short = exact;
    short.pointer_bytes = JsonPointerBytes::new(exact.pointer_bytes.get() - 1);
    assert!(matches!(
        SourceDocument::decode_standalone(Arc::from(text), Kind::Patch, short),
        Err(SourceError::Index)
    ));
}
#[test]
fn project_census_and_project_reports_refuse_standalone_sources() {
    let catalogue = Catalogue::builtin().unwrap();
    let (candidate, assets) = fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let limits = conversion_limits::limits();
    for kind in [Kind::Patch, Kind::GroupTemplate] {
        let source =
            Arc::new(decode(r#"{"modules":[],"connections":[],"instruments":[]}"#, kind).unwrap());
        assert!(matches!(
            ProjectOwnerCensus::capture(source.clone(), limits.census),
            Err(ProjectCensusError::ProjectSourceRequired)
        ));
        assert!(matches!(
            ReportBuilder::new(source.clone(), &native, &catalogue, limits.report),
            Err(ReportError::ProjectSourceRequired)
        ));
        assert!(matches!(
            ReportBuilder::new_v2(source.clone(), &native, &catalogue, limits.report),
            Err(ReportError::ProjectSourceRequired)
        ));
        assert!(matches!(
            ProjectSourceRecord::capture(
                source.clone(),
                JsonPointer::root(),
                ProjectRecordKind::Project,
                limits.fields
            ),
            Err(SourceRecordError::ProjectSourceRequired)
        ));
        assert!(matches!(
            convert_project_global_controls(source.clone(), native.data().master.id, limits.fields),
            Err(ProjectGlobalControlsError::Record(
                SourceRecordError::ProjectSourceRequired
            ))
        ));
        assert!(matches!(
            convert_project_transport(source.clone(), limits.transport),
            Err(ProjectTransportError::Record(
                SourceRecordError::ProjectSourceRequired
            ))
        ));
        assert!(matches!(
            convert_project_metadata(source, limits.fields),
            Err(ProjectMetadataError::Record(
                SourceRecordError::ProjectSourceRequired
            ))
        ));
    }
}
