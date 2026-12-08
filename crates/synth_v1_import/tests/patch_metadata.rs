//! Best-effort patch leaves, live owner provenance and final report destinations.
#[path = "support/project_conversion_fixture.rs"]
mod shared;
use serde_json::{Value, json};
use std::sync::Arc;
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{AllocationAuthority, AllocationBatch},
    document::{ProjectCandidate, ProjectDocument},
};
use synth_v1_import::{
    authoring::saved_metadata::SavedMetadataTagCount,
    conversion::{catalogue::Catalogue, project::*, report::*, source::*},
};
fn limits() -> PatchMetadataLimits {
    PatchMetadataLimits {
        fields: SourceRecordFieldCount::new(50),
        tags: SavedMetadataTagCount::new(100),
    }
}
fn prepare(
    rows: &str,
) -> (
    AllocationAuthority,
    ReservedProjectOwners,
    AllocationBatch,
    ProjectCandidate,
    CanonicalAssets,
) {
    let shared::Fixture {
        authority,
        owners,
        allocation: batch,
        candidate,
        assets,
        capture,
    } = shared::Fixture::new(rows);
    assert!(Arc::ptr_eq(capture.primary(), owners.census().source()));
    (authority, owners, batch, candidate, assets)
}
fn convert(
    owners: &ReservedProjectOwners,
    batch: &AllocationBatch,
    authority: &AllocationAuthority,
) -> ConvertedPatchMetadata {
    convert_instrument_patch_metadata(
        owners,
        batch,
        authority,
        LegacyInstrumentId::new(7),
        limits(),
    )
    .unwrap()
}
fn native(
    converted: &ConvertedPatchMetadata,
    mut candidate: ProjectCandidate,
    assets: &CanonicalAssets,
    batch: &AllocationBatch,
    authority: &AllocationAuthority,
) -> ProjectDocument {
    let instrument = shared::instrument(converted.owner(), converted.metadata());
    candidate.instruments.push(instrument);
    candidate.allocation = batch.candidate_snapshot(authority).unwrap();
    candidate.validate(assets).unwrap()
}
fn report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(100),
        encoded_bytes: ReportBytes::new(100_000),
        native_capture_bytes: ReportBytes::new(100_000),
        native_index_values: JsonValueCount::new(10_000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn emit(
    converted: ConvertedPatchMetadata,
    source: Arc<SourceDocument>,
    native: &ProjectDocument,
) -> ConversionReport {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new(source, native, &catalogue, report_limits()).unwrap();
    converted.emit_report(&mut report).unwrap();
    report.finish().unwrap()
}
#[test]
fn object_and_positional_patch_metadata_preserve_every_value_with_real_owner_paths() {
    let object = json!({"name":"Patch å","version":"custom version","description":"Description",
        "notes":"Notes","author":{"name":"Credit","email":"mail","website":"site","license":"license"},
        "color":" #12aBcD80 ","tags":["one","two","one"],"modules":[],"connections":[],"groups":[],"settings":{}});
    let sequence: Value = vec![
        "name",
        "author",
        "version",
        "description",
        "color",
        "notes",
        "tags",
        "modules",
        "connections",
        "groups",
        "settings",
    ]
    .into_iter()
    .map(|key| object[key].clone())
    .collect();
    for patch in [object, sequence] {
        let rows = json!([{"id":"invalid"},{"id":7,"patch":patch}]).to_string();
        let (authority, owners, batch, candidate, assets) = prepare(&rows);
        let converted = convert(&owners, &batch, &authority);
        let metadata = converted.metadata();
        assert_eq!(metadata.name, "Patch å");
        assert_eq!(metadata.version, "custom version");
        assert_eq!(metadata.description.as_deref(), Some("Description"));
        assert_eq!(metadata.notes.as_deref(), Some("Notes"));
        assert_eq!(metadata.author.as_ref().unwrap().email, "mail");
        assert_eq!(metadata.color.unwrap().as_rgba(), [0x12, 0xab, 0xcd, 0x80]);
        assert_eq!(metadata.tags, ["one", "two", "one"]);
        let native = native(&converted, candidate, &assets, &batch, &authority);
        let report = emit(converted, owners.census().source().clone(), &native);
        assert!(
            report
                .entries()
                .all(|entry| entry.path().as_str().starts_with("/instruments/1/patch/"))
        );
        assert!(report.entries().all(|entry| {
            !entry.path().as_str().ends_with("/patch/tags")
                && !entry.path().as_str().ends_with("/patch/6")
        }));
        let encoded: Value = serde_json::from_str(report.export_json()).unwrap();
        // Source row 1 became native owner 0: report fields must follow the
        // retained stable identity rather than reusing the source position.
        assert!(
            encoded
                .to_string()
                .contains("/instruments/0/patch/metadata")
        );
        let tag_values: Vec<_> = report
            .entries()
            .filter_map(|entry| {
                let path = entry.path().as_str();
                (path.contains("/tags/") || path.contains("/6/"))
                    .then(|| entry.native_json().unwrap().to_owned())
            })
            .collect();
        assert_eq!(tag_values, ["\"one\"", "\"two\"", "\"one\""]);
    }
}
#[test]
fn malformed_leaves_repair_independently_and_invalid_tag_rows_do_not_hide_valid_siblings() {
    let (authority, owners, batch, candidate, assets) = prepare(
        r#"[{"id":7,"patch":{"name":null,"version":false,"description":5,"notes":"","author":{"name":"Credit","email":null,"extra/key":1e1000},"color":"bad","tags":["first",false,"",1e1000,"last","first"]}}]"#,
    );
    let converted = convert(&owners, &batch, &authority);
    assert_eq!(converted.metadata().name, "");
    assert_eq!(converted.metadata().version, "1.0");
    assert!(converted.metadata().description.is_none());
    assert_eq!(converted.metadata().notes.as_deref(), Some(""));
    assert_eq!(converted.metadata().author.as_ref().unwrap().name, "Credit");
    assert_eq!(converted.metadata().author.as_ref().unwrap().email, "");
    assert!(converted.metadata().color.is_none());
    assert_eq!(converted.metadata().tags, ["first", "", "last", "first"]);
    let native = native(&converted, candidate, &assets, &batch, &authority);
    let report = emit(converted, owners.census().source().clone(), &native);
    assert!(
        report
            .entries()
            .all(|entry| !entry.path().as_str().ends_with("/patch/tags"))
    );
    let invalid: Vec<_> = report
        .entries()
        .filter(|entry| {
            matches!(
                entry.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidValue
                }
            )
        })
        .map(|entry| entry.path().as_str().to_owned())
        .collect();
    assert_eq!(
        invalid,
        ["/instruments/0/patch/tags/1", "/instruments/0/patch/tags/3"]
    );
    assert!(
        report
            .entries()
            .any(|entry| entry.path().as_str().ends_with("/extra~1key")
                && entry.original() == Some("1e1000")
                && matches!(
                    entry.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                ))
    );
}
#[test]
fn missing_null_and_invalid_optional_fields_have_distinct_report_dispositions() {
    for patch in [
        r#"{"name":"Patch"}"#,
        r#"["Patch"]"#,
        r#"{"name":"Patch","author":null,"description":null,"notes":null,"color":null,"tags":[]}"#,
    ] {
        let (authority, owners, batch, candidate, assets) =
            prepare(&format!("[{{\"id\":7,\"patch\":{patch}}}]"));
        let converted = convert(&owners, &batch, &authority);
        assert_eq!(converted.metadata().version, "1.0");
        assert!(converted.metadata().author.is_none());
        assert!(converted.metadata().description.is_none());
        let native = native(&converted, candidate, &assets, &batch, &authority);
        let report = emit(converted, owners.census().source().clone(), &native);
        let version = report.entries().nth(1).unwrap();
        assert!(matches!(
            version.action(),
            ReportAction::Normalized {
                reason: Normalization::SourceDefault,
                ..
            }
        ));
        if patch.starts_with('[') {
            assert_eq!(version.path().as_str(), "/instruments/0/patch");
        } else {
            assert_eq!(version.path().as_str(), "/instruments/0/patch/version");
            assert!(version.original().is_none());
        }
        if patch.contains("null") {
            assert!(
                report
                    .entries()
                    .skip(2)
                    .all(|entry| matches!(entry.action(), ReportAction::Exact { .. }))
            );
            assert!(matches!(
                report.entries().nth(2).unwrap().action(),
                ReportAction::Exact { .. }
            ));
            assert_eq!(report.entries().nth(2).unwrap().original(), Some("null"));
        } else {
            assert!(report.entries().skip(1).all(|entry| matches!(
                entry.action(),
                ReportAction::Normalized {
                    reason: Normalization::SourceDefault,
                    ..
                }
            )));
        }
    }
}
#[test]
fn owner_provenance_required_patch_and_nested_limits_refuse_without_committing() {
    let (mut authority, owners, batch, _, _) = prepare(
        r#"[{"id":7,"patch":{"tags":[false,false]}},{"id":8},{"id":9,"patch":false},{"id":10,"patch":{}},{"id":10,"patch":{}}]"#,
    );
    let initial = authority.snapshot().clone();
    let sibling = authority.begin();
    assert!(matches!(
        convert_instrument_patch_metadata(
            &owners,
            &sibling,
            &authority,
            LegacyInstrumentId::new(7),
            limits()
        ),
        Err(PatchMetadataError::Reservation(
            ProjectReservationError::BatchContext
        ))
    ));
    assert!(matches!(
        convert_instrument_patch_metadata(
            &owners,
            &batch,
            &authority,
            LegacyInstrumentId::new(8),
            limits()
        ),
        Err(PatchMetadataError::MissingPatch)
    ));
    assert!(matches!(
        convert_instrument_patch_metadata(
            &owners,
            &batch,
            &authority,
            LegacyInstrumentId::new(9),
            limits()
        ),
        Err(PatchMetadataError::Record(SourceRecordError::Shape))
    ));
    for source_id in [10, 11] {
        assert!(matches!(
            convert_instrument_patch_metadata(
                &owners,
                &batch,
                &authority,
                LegacyInstrumentId::new(source_id),
                limits()
            ),
            Err(PatchMetadataError::OwnerUnavailable)
        ));
    }
    let mut bounded = limits();
    bounded.tags = SavedMetadataTagCount::new(1);
    assert!(matches!(
        convert_instrument_patch_metadata(
            &owners,
            &batch,
            &authority,
            LegacyInstrumentId::new(7),
            bounded
        ),
        Err(PatchMetadataError::TagLimit)
    ));
    assert_eq!(authority.snapshot(), &initial);
    authority.restore(&initial).unwrap();
    assert!(matches!(
        convert_instrument_patch_metadata(
            &owners,
            &batch,
            &authority,
            LegacyInstrumentId::new(7),
            limits()
        ),
        Err(PatchMetadataError::Reservation(
            ProjectReservationError::Allocation(
                synth_project_v2::identity::AllocationError::StaleBatch
            )
        ))
    ));
}
#[test]
fn report_rejects_changed_metadata_foreign_source_missing_owner_and_budget_failure() {
    let (authority, owners, batch, candidate, assets) =
        prepare(r#"[{"id":7,"patch":{"name":"Patch","tags":["x"]}}]"#);
    for case in 0..4 {
        let converted = convert(&owners, &batch, &authority);
        let mut native = native(&converted, candidate.clone(), &assets, &batch, &authority);
        if case == 0 || case == 1 {
            let mut changed = native.data().clone();
            if case == 0 {
                changed.instruments[0]
                    .patch
                    .metadata
                    .tags
                    .push("changed".into());
            } else {
                changed.instruments.clear();
            }
            native = changed.validate(&assets).unwrap();
        }
        let source = if case == 2 {
            let (_, foreign, _, _, _) =
                prepare(r#"[{"id":7,"patch":{"name":"Patch","tags":["x"]}}]"#);
            foreign.census().source().clone()
        } else {
            owners.census().source().clone()
        };
        let catalogue = Catalogue::builtin().unwrap();
        let mut limits = report_limits();
        if case == 3 {
            limits.entries = ReportEntries::new(1);
        }
        let mut report = ReportBuilder::new(source, &native, &catalogue, limits).unwrap();
        assert!(converted.emit_report(&mut report).is_err());
        assert!(report.finish().is_err());
    }
}

#[test]
fn patch_specific_report_dispositions_explain_each_repair_and_empty_tag_result() {
    for (field, value, reason, native_json) in [
        ("name", json!(null), Normalization::NativeDefault, "\"\""),
        (
            "version",
            json!(false),
            Normalization::NativeDefault,
            "\"1.0\"",
        ),
        (
            "version",
            json!(null),
            Normalization::NativeDefault,
            "\"1.0\"",
        ),
        (
            "description",
            json!(5),
            Normalization::NativeAbsence,
            "null",
        ),
        ("notes", json!(false), Normalization::NativeAbsence, "null"),
        ("color", json!("bad"), Normalization::NativeAbsence, "null"),
        (
            "color",
            json!("#12aBcD80"),
            Normalization::SourceType,
            "[18,171,205,128]",
        ),
        ("tags", json!(null), Normalization::NativeDefault, "[]"),
        ("tags", json!(false), Normalization::NativeDefault, "[]"),
        ("tags", json!("wrong"), Normalization::NativeDefault, "[]"),
        ("tags", json!({}), Normalization::NativeDefault, "[]"),
        (
            "tags",
            json!([false, 1e200]),
            Normalization::NativeDefault,
            "[]",
        ),
    ] {
        let mut patch = json!({"name":"Patch", "version":"1.0"});
        patch[field] = value.clone();
        let rows = json!([{"id":7,"patch":patch}]).to_string();
        let (authority, owners, batch, candidate, assets) = prepare(&rows);
        let converted = convert(&owners, &batch, &authority);
        let native = native(&converted, candidate, &assets, &batch, &authority);
        let report = emit(converted, owners.census().source().clone(), &native);
        let expected_path = format!("/instruments/0/patch/{field}");
        let entry = report
            .entries()
            .find(|entry| entry.path().as_str() == expected_path)
            .unwrap();
        assert!(
            matches!(entry.action(), ReportAction::Normalized { reason: actual, .. } if *actual == reason)
        );
        assert_eq!(entry.native_json(), Some(native_json));
        let original = serde_json::to_string(&value).unwrap();
        assert_eq!(entry.original(), Some(original.as_str()));
        if field == "tags" && value.is_array() {
            let omitted: Vec<_> = report
                .entries()
                .filter(|entry| {
                    matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    )
                })
                .map(|entry| entry.path().as_str().to_owned())
                .collect();
            assert_eq!(
                omitted,
                ["/instruments/0/patch/tags/0", "/instruments/0/patch/tags/1"]
            );
        }
    }
}
