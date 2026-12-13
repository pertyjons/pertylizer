//! Fault controls for the private whole-project gate; not source-law or corpus proof.
use super::*;
use crate::conversion::source::{
    CaptureLimits, SourceMemberCount, SourceNameBytes, SourcePayloadBytes,
};
use synth_project_v2::{format::FormatReadLimits, json::CanonicalJsonDepth};
fn capture(text: &[u8]) -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            text,
            CaptureLimits {
                members: SourceMemberCount::new(8),
                names: SourceNameBytes::new(1000),
                payload: SourcePayloadBytes::new(100_000),
                values: JsonValueCount::new(1000),
                pointers: JsonPointerBytes::new(100_000),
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
        native_index_values: JsonValueCount::new(10_000),
        native_index_pointer_bytes: JsonPointerBytes::new(100_000),
    }
}
fn stages(report: &mut ReportBuilder<'_>) {
    for stage in [
        Stage::Library,
        Stage::Instruments,
        Stage::Returns,
        Stage::Tracks,
        Stage::Sections,
        Stage::Patterns,
        Stage::Arrangement,
        Stage::Metadata,
        Stage::Transport,
        Stage::Globals,
        Stage::Effects,
        Stage::Sends,
        Stage::ModGrids,
        Stage::Root,
    ] {
        report.complete_project_stage(stage).unwrap();
    }
}
fn row_action() -> ReportAction {
    ReportAction::Omitted {
        reason: Omission::UnsupportedKind,
    }
}
fn leaves(capture: &Arc<SourceCapture>) -> Vec<JsonPointer> {
    capture
        .member(&capture.primary_member_name())
        .unwrap()
        .json_leaf_locations()
        .cloned()
        .collect()
}
fn record_leaves(report: &mut ReportBuilder<'_>, capture: &Arc<SourceCapture>) {
    for pointer in leaves(capture) {
        report.record_interpreted(pointer, row_action()).unwrap();
    }
}
#[test]
fn public_rows_never_gain_ownership_from_an_interpreter_origin() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture(br#"{"file_type":"project","version":"1.1","unknown":1}"#);
    for inside in [false, true] {
        let mut report =
            ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
                .unwrap();
        stages(&mut report);
        for pointer in leaves(&source) {
            if inside {
                report
                    .with_captured_origin(CapturedOrigin::Graph, |report| {
                        report.record(pointer, row_action())
                    })
                    .unwrap();
            } else {
                let coordinate = source
                    .coordinate(&source.primary_member_name(), pointer)
                    .unwrap();
                report.record_at(coordinate, row_action()).unwrap();
            }
        }
        assert!(matches!(
            report.finish(),
            Err(ReportError::ProjectCoverage { .. })
        ));
    }
    // Public component reports deliberately remain partial, even with no rows.
    assert!(
        ReportBuilder::new_v5(source, &native, &catalogue, limits())
            .unwrap()
            .finish()
            .is_ok()
    );
}
#[test]
fn missing_leaf_creation_anchor_and_unqualified_notice_do_not_complete_a_project() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture(br#"{"file_type":"project","version":"1.0","unknown":1}"#);
    for anchor in [
        None,
        Some(CapturedOrigin::Creation),
        Some(CapturedOrigin::LibraryAnchor),
    ] {
        let mut report =
            ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
                .unwrap();
        stages(&mut report);
        for pointer in leaves(&source) {
            if pointer.as_str() == "/unknown" {
                if let Some(origin) = anchor {
                    report
                        .with_captured_origin(origin, |report| {
                            report.record_interpreted(pointer, row_action())
                        })
                        .unwrap();
                } else {
                    report
                        .record_interpreted(
                            pointer,
                            ReportAction::Unqualified {
                                owner: ReportOwner::Document,
                                capability: CapabilityId::new("coverage_probe".into()).unwrap(),
                            },
                        )
                        .unwrap();
                }
            } else {
                report.record_interpreted(pointer, row_action()).unwrap();
            }
        }
        match report.finish() {
            Err(ReportError::ProjectCoverage { pointer, .. }) => {
                assert_eq!(pointer.as_str(), "/unknown")
            }
            _ => panic!("missing/anchor source leaf must refuse"),
        }
    }
}
#[test]
fn private_interpretation_preserves_empty_escaped_and_raw_number_leaves() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    for version in ["1.0", "1.1"] {
        let text = format!(
            r#"{{"file_type":"project","version":"{version}","future":{{"empty":[],"a/b~c":1e1000,"tiny":1e-1000}}}}"#
        );
        let source = capture(text.as_bytes());
        let mut report =
            ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
                .unwrap();
        stages(&mut report);
        // An actual whole unknown-value interpretation expands explicit leaves.
        report
            .omit_interpreted_value(
                JsonPointer::parse("/future".into()).unwrap(),
                Omission::UnknownField,
            )
            .unwrap();
        for field in ["/file_type", "/version"] {
            report
                .record_interpreted(JsonPointer::parse(field.into()).unwrap(), row_action())
                .unwrap();
        }
        let report = report.finish().unwrap();
        let json = report.export_json();
        assert!(json.contains("/future/a~1b~0c"));
        assert!(json.contains("1e1000"));
        assert!(json.contains("1e-1000"));
        assert!(json.contains("dependent_omission"));
        assert!(!json.contains("source_scope"));
        assert!(!json.contains("ownership"));
        report.verify_candidate(&native).unwrap();
    }
}
#[test]
fn root_omission_and_equal_byte_foreign_capture_poison_the_builder() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let bytes = br#"{"file_type":"project","version":"1.1","unknown":1}"#;
    let source = capture(bytes);
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    assert!(matches!(
        report.record_interpreted(JsonPointer::root(), row_action()),
        Err(ReportError::Coverage)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
    let foreign = capture(bytes);
    let coordinate = foreign
        .coordinate(
            &foreign.primary_member_name(),
            JsonPointer::parse("/unknown".into()).unwrap(),
        )
        .unwrap();
    let mut report =
        ReportBuilder::new_complete_project(source, &native, &catalogue, limits()).unwrap();
    assert!(matches!(
        report.record_at_interpreted(coordinate, row_action()),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn missing_and_duplicate_real_stage_markers_refuse_completion() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture(br#"{"file_type":"project","version":"1.1"}"#);
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    record_leaves(&mut report, &source);
    assert!(matches!(report.finish(), Err(ReportError::Coverage)));
    let mut report =
        ReportBuilder::new_complete_project(source, &native, &catalogue, limits()).unwrap();
    report.complete_project_stage(Stage::Library).unwrap();
    assert!(matches!(
        report.complete_project_stage(Stage::Library),
        Err(ReportError::Coverage)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn exact_and_one_below_explicit_row_and_encoded_limits_are_enforced() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture(br#"{"file_type":"project","version":"1.1","unknown":1}"#);
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    stages(&mut report);
    record_leaves(&mut report, &source);
    let length = report.finish().unwrap().export_json().len();
    let mut exact = limits();
    exact.entries = ReportEntries::new(3);
    exact.encoded_bytes = ReportBytes::new(length);
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, exact)
            .unwrap();
    stages(&mut report);
    record_leaves(&mut report, &source);
    assert!(report.finish().is_ok());
    for row_limit in [true, false] {
        let mut short = exact;
        if row_limit {
            short.entries = ReportEntries::new(2);
        } else {
            short.encoded_bytes = ReportBytes::new(length - 1);
        }
        let mut report =
            ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, short)
                .unwrap();
        stages(&mut report);
        let results: Vec<_> = leaves(&source)
            .into_iter()
            .map(|pointer| report.record_interpreted(pointer, row_action()))
            .collect();
        assert!(results.iter().any(Result::is_err));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn execution_only_omission_never_explains_unreported_compound_children() {
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let source =
        capture(br#"{"file_type":"project","version":"1.1","future":{"kept_but_unreported":1}}"#);
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    stages(&mut report);
    for path in ["/file_type", "/version"] {
        report
            .record_interpreted(JsonPointer::parse(path.into()).unwrap(), row_action())
            .unwrap();
    }
    report
        .record_interpreted(
            JsonPointer::parse("/future".into()).unwrap(),
            ReportAction::Omitted {
                reason: Omission::SourceIgnored,
            },
        )
        .unwrap();
    match report.finish() {
        Err(ReportError::ProjectCoverage { pointer, .. }) => {
            assert_eq!(pointer.as_str(), "/future/kept_but_unreported")
        }
        _ => panic!("execution omission must not cover an unreported child"),
    }
    // The same reason with an explicit whole-value decision covers the leaves.
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    stages(&mut report);
    for path in ["/file_type", "/version"] {
        report
            .record_interpreted(JsonPointer::parse(path.into()).unwrap(), row_action())
            .unwrap();
    }
    report
        .omit_interpreted_value(
            JsonPointer::parse("/future".into()).unwrap(),
            Omission::SourceIgnored,
        )
        .unwrap();
    assert!(report.finish().is_ok());
}

#[test]
fn rejected_original_and_native_absence_can_share_one_source_leaf() {
    let (mut candidate, assets) = crate::canonical_test_fixture::fixture();
    candidate.editor.focused_instrument = None;
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture(br#"{"file_type":"project","version":"1.1","active_instrument_id":"x"}"#);
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    stages(&mut report);
    for path in ["/file_type", "/version"] {
        report
            .record_interpreted(JsonPointer::parse(path.into()).unwrap(), row_action())
            .unwrap();
    }
    let pointer = JsonPointer::parse("/active_instrument_id".into()).unwrap();
    report
        .record_interpreted(
            pointer.clone(),
            ReportAction::Omitted {
                reason: Omission::InvalidValue,
            },
        )
        .unwrap();
    report
        .record_interpreted(
            pointer,
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse("/editor/focused_instrument".into()).unwrap(),
                },
                reason: Normalization::NativeAbsence,
                policy: PolicyId::new("native_unavailable_saved_focus_absence_v1".into()).unwrap(),
                evidence: None,
            },
        )
        .unwrap();
    assert!(report.finish().is_ok());
}

#[test]
fn whole_value_operation_references_stay_in_the_reviewed_source_inventory() {
    use std::path::{Path, PathBuf};
    fn visit(root: &Path, directory: &Path, references: &mut BTreeMap<PathBuf, usize>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, references);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && path.file_name().is_some_and(|name| name != "tests.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                // Conservative lexical inventory, including declarations and
                // comments. This is not a Rust resolver or a source-law proof.
                let count = text.matches("omit_interpreted_value").count()
                    + text.matches("omit_at_interpreted_value").count();
                if count != 0 {
                    references.insert(path.strip_prefix(root).unwrap().to_owned(), count);
                }
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut actual = BTreeMap::new();
    visit(&root, &root, &mut actual);
    let expected = BTreeMap::from([
        (PathBuf::from("conversion/report.rs"), 3),
        (PathBuf::from("conversion/scripts/nodes/reporting.rs"), 3),
        (PathBuf::from("conversion/matrix/nodes/reporting.rs"), 4),
        (PathBuf::from("conversion/project/sidechain.rs"), 1),
        (PathBuf::from("conversion/project/sections.rs"), 1),
        (PathBuf::from("conversion/project/groups/reporting.rs"), 1),
        (PathBuf::from("conversion/sampler/nodes.rs"), 1),
        (PathBuf::from("conversion/sample_library/reporting.rs"), 2),
        (
            PathBuf::from("conversion/project/mod_grids/reporting.rs"),
            2,
        ),
        (PathBuf::from("conversion/project/song_transport.rs"), 2),
        (PathBuf::from("conversion/project/patterns.rs"), 2),
        (
            PathBuf::from("conversion/project/automation_join/reporting.rs"),
            1,
        ),
        (PathBuf::from("conversion/project/patch_settings.rs"), 2),
        (PathBuf::from("conversion/graph_parts/reporting.rs"), 1),
        (PathBuf::from("conversion/project/pool_defaults.rs"), 1),
        (PathBuf::from("conversion/project/sends/reporting.rs"), 2),
        (PathBuf::from("conversion/project/instruments.rs"), 2),
        (PathBuf::from("conversion/project/instrument_set.rs"), 1),
        (PathBuf::from("conversion/project/mod_grids/scripts.rs"), 3),
        (PathBuf::from("conversion/project/patch_metadata.rs"), 1),
        (PathBuf::from("conversion/project/template_metadata.rs"), 1),
        (
            PathBuf::from("conversion/project/arrangement/reporting.rs"),
            3,
        ),
        (PathBuf::from("conversion/parameter_object.rs"), 5),
        (PathBuf::from("conversion/project/metadata.rs"), 2),
        (
            PathBuf::from("conversion/project/instrument_controls.rs"),
            1,
        ),
        (PathBuf::from("conversion/project/track_controls.rs"), 1),
        (PathBuf::from("conversion/project/track_set.rs"), 1),
        (PathBuf::from("conversion/project/return_controls.rs"), 1),
        (PathBuf::from("conversion/project/return_set.rs"), 1),
        (
            PathBuf::from("conversion/project/complete/root_fields.rs"),
            1,
        ),
        (PathBuf::from("conversion/project/global_controls.rs"), 1),
        (
            PathBuf::from("conversion/project/global_effects/reporting.rs"),
            1,
        ),
    ]);
    assert_eq!(
        actual, expected,
        "new whole-value operations require interpreter review and controls"
    );
}

#[test]
fn actual_empty_parameter_maps_have_explicit_source_default_rows_not_creation_coverage() {
    use crate::{
        authoring::saved_parameters::LegacyParameterLookup,
        conversion::parameter_object::{
            ParameterTarget, SOURCE_DEFAULT_POLICY, convert_parameters,
        },
    };
    use synth_project_v2::{
        authoring::AllocationAuthority, format::LegacyProjectVersion, graph::GraphNode,
    };
    for version in [LegacyProjectVersion::V1_0, LegacyProjectVersion::V1_1] {
        let version_text = match version {
            LegacyProjectVersion::V1_0 => "1.0",
            LegacyProjectVersion::V1_1 => "1.1",
        };
        for delete in [false, true] {
            let text = format!(
                r#"{{"file_type":"project","version":"{version_text}","module":{{"parameters":{{  }} }} }}"#
            );
            let source = capture(text.as_bytes());
            let (mut data, assets) = crate::canonical_test_fixture::fixture();
            let authority = AllocationAuthority::open(data.allocation.clone());
            let mut batch = authority.begin();
            let node = batch.allocate().unwrap();
            let catalogue = Catalogue::builtin().unwrap();
            let converted = convert_parameters(
                Arc::clone(source.primary()),
                JsonPointer::parse("/module/parameters".into()).unwrap(),
                ParameterTarget {
                    graph: data.master.effects.id,
                    node,
                },
                catalogue
                    .module(version, synth_core::ModuleType::Amplifier)
                    .unwrap(),
                LegacyParameterLookup::Patch,
            )
            .unwrap();
            let (definition, trace) = converted.into_parts();
            data.master.effects.nodes.push(GraphNode {
                id: node,
                description: String::new(),
                definition,
            });
            data.master.effect_order.push(node);
            data.allocation = batch.candidate_snapshot(&authority).unwrap();
            let native = data.validate(&assets).unwrap();
            let mut report = ReportBuilder::new_complete_project(
                Arc::clone(&source),
                &native,
                &catalogue,
                limits(),
            )
            .unwrap();
            stages(&mut report);
            for path in ["/file_type", "/version"] {
                report
                    .record_interpreted(JsonPointer::parse(path.into()).unwrap(), row_action())
                    .unwrap();
            }
            trace.emit_report(&mut report).unwrap();
            assert!(report.rows.iter().any(|row| row.path.as_str() == "/module/parameters"
                && row.ownership == Ownership::Interpreted
                && matches!(&row.action, ReportAction::Normalized { reason: Normalization::SourceDefault, policy, .. } if policy.as_str() == SOURCE_DEFAULT_POLICY)));
            if delete {
                // Real emitted rows are removed; remaining constructor defaults
                // must not make the empty source object appear accounted for.
                report
                    .rows
                    .retain(|row| row.path.as_str() != "/module/parameters");
                for row in &mut report.rows {
                    if row.origin == Some(CapturedOrigin::Creation) {
                        row.path = JsonPointer::parse("/module/parameters".into()).unwrap();
                        row.coordinate = Some(
                            source
                                .coordinate(&source.primary_member_name(), row.path.clone())
                                .unwrap(),
                        );
                    }
                }
                // Exercise coverage directly: row deletion also invalidates the
                // encoded-byte tally, which is an independent finish guard.
                match report
                    .project
                    .as_ref()
                    .unwrap()
                    .finish(&report.rows, report.limits)
                {
                    Err(ReportError::ProjectCoverage { pointer, .. }) => {
                        assert_eq!(pointer.as_str(), "/module/parameters")
                    }
                    _ => panic!("creation defaults cannot cover an actual empty map"),
                }
            } else {
                report.finish().unwrap().verify_candidate(&native).unwrap();
            }
        }
    }
}

#[test]
fn identical_pointers_in_other_members_cannot_complete_the_primary_source() {
    use crate::conversion::source::SourceCaptureBuilder;
    let mut bundle = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(4),
        CaptureLimits {
            members: SourceMemberCount::new(8),
            names: SourceNameBytes::new(1000),
            payload: SourcePayloadBytes::new(100_000),
            values: JsonValueCount::new(1000),
            pointers: JsonPointerBytes::new(100_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    for (name, bytes) in [
        (
            "project.json",
            br#"{"file_type":"project","version":"1.1","shared":1}"#.as_slice(),
        ),
        ("metadata.json", br#"{"shared":2}"#.as_slice()),
        ("opaque.bin", b"bytes".as_slice()),
        ("unused/", b"".as_slice()),
    ] {
        bundle
            .admit_member(&SourceMemberName::parse(name.into()).unwrap(), bytes)
            .unwrap();
    }
    let source = Arc::new(bundle.finish().unwrap());
    let (candidate, assets) = crate::canonical_test_fixture::fixture();
    let native = candidate.validate(&assets).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    for primary_present in [false, true] {
        let mut report =
            ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
                .unwrap();
        stages(&mut report);
        for member in source.members() {
            let pointers: Vec<_> = if member.kind() == SourceMemberKind::Json {
                member.json_leaf_locations().cloned().collect()
            } else {
                vec![JsonPointer::root()]
            };
            for pointer in pointers {
                if !primary_present
                    && member.name() == &source.primary_member_name()
                    && pointer.as_str() == "/shared"
                {
                    continue;
                }
                report
                    .record_at_interpreted(
                        source.coordinate(member.name(), pointer).unwrap(),
                        row_action(),
                    )
                    .unwrap();
            }
        }
        if primary_present {
            report.finish().unwrap().verify_candidate(&native).unwrap();
        } else {
            match report.finish() {
                Err(ReportError::ProjectCoverage { member, pointer }) => {
                    assert_eq!(member, source.primary_member_name());
                    assert_eq!(pointer.as_str(), "/shared");
                }
                _ => panic!("a supporting member must not cover a primary leaf"),
            }
        }
    }
}

#[test]
fn real_parameter_interpreter_omits_only_unknown_contents_and_keeps_the_known_sibling() {
    use crate::{
        authoring::saved_parameters::LegacyParameterLookup,
        conversion::parameter_object::{ParameterTarget, convert_parameters},
    };
    use synth_project_v2::{
        authoring::AllocationAuthority, format::LegacyProjectVersion, graph::GraphNode,
    };
    let source = capture(br#"{"file_type":"project","version":"1.1","module":{"parameters":{"level":0.25,"future":{"child":1}}}}"#);
    let (mut data, assets) = crate::canonical_test_fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let node = batch.allocate().unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let (definition, trace) = convert_parameters(
        Arc::clone(source.primary()),
        JsonPointer::parse("/module/parameters".into()).unwrap(),
        ParameterTarget {
            graph: data.master.effects.id,
            node,
        },
        catalogue
            .module(
                LegacyProjectVersion::V1_1,
                synth_core::ModuleType::Amplifier,
            )
            .unwrap(),
        LegacyParameterLookup::GlobalEffect,
    )
    .unwrap()
    .into_parts();
    assert_eq!(
        serde_json::to_value(&definition).unwrap()["amplifier"]["level"],
        0.25
    );
    data.master.effects.nodes.push(GraphNode {
        id: node,
        description: String::new(),
        definition,
    });
    data.master.effect_order.push(node);
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let native = data.validate(&assets).unwrap();
    let mut report =
        ReportBuilder::new_complete_project(Arc::clone(&source), &native, &catalogue, limits())
            .unwrap();
    stages(&mut report);
    for path in ["/file_type", "/version"] {
        report
            .record_interpreted(JsonPointer::parse(path.into()).unwrap(), row_action())
            .unwrap();
    }
    trace.emit_report(&mut report).unwrap();
    let report = report.finish().unwrap();
    assert!(
        report
            .entries()
            .any(|entry| entry.path().as_str() == "/module/parameters/level"
                && matches!(
                    entry.action(),
                    ReportAction::Exact { .. } | ReportAction::Normalized { .. }
                ))
    );
    assert!(report.entries().any(|entry| entry.path().as_str()
        == "/module/parameters/future/child"
        && matches!(
            entry.action(),
            ReportAction::Omitted {
                reason: Omission::DependentOmission
            }
        )));
    assert!(!report.entries().any(|entry| matches!(
        entry.path().as_str(),
        "/module/parameters" | "/module/parameters/level"
    ) && matches!(
        entry.action(),
        ReportAction::Omitted { .. }
    )));
}

#[test]
fn whole_value_dispatch_input_references_stay_in_the_reviewed_scope_inventory() {
    use std::path::{Path, PathBuf};
    // These references feed the reviewed dispatchers as well as matching them.
    // Count consumers too, so a new producer cannot hide behind one forwarding
    // call. This remains a lexical change detector, not a resolver or a proof
    // that arbitrary helper chains and aliases are disposition-complete.
    const TOKENS: &[&str] = &[
        "omitted(",
        "omit_reference_value(",
        "Event::Omitted {",
        "Row::OmittedValue(",
        "Row::omitted(",
        "Row::captured_omission(",
        "Row::project_omission(",
        "Disposition::Omitted(",
        "Disposition::RejectedValue",
        "Row::Omitted(",
        "Self::Omitted(",
        "Self::RejectedValue(",
        "Row::RejectedValue(",
        "Action::Omitted(",
        "Action::RejectedValue",
        "Event::OmittedValue(",
        "Event::RejectedValue(",
    ];
    fn visit(root: &Path, directory: &Path, references: &mut BTreeMap<PathBuf, usize>) {
        for entry in std::fs::read_dir(directory).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                visit(root, &path, references);
            } else if path.extension().is_some_and(|extension| extension == "rs")
                && path.file_name().is_some_and(|name| name != "tests.rs")
            {
                let text = std::fs::read_to_string(&path).unwrap();
                let count = TOKENS.iter().map(|token| text.matches(token).count()).sum();
                if count != 0 {
                    references.insert(path.strip_prefix(root).unwrap().to_owned(), count);
                }
            }
        }
    }
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/conversion");
    let mut actual = BTreeMap::new();
    visit(&root, &root, &mut actual);
    let expected = BTreeMap::from([
        (PathBuf::from("graph_parts/effect_chain.rs"), 16),
        (PathBuf::from("graph_parts/reporting.rs"), 3),
        (PathBuf::from("graph_parts.rs"), 39),
        (PathBuf::from("project/arrangement/fields.rs"), 6),
        (PathBuf::from("project/arrangement/reporting.rs"), 2),
        (PathBuf::from("project/arrangement.rs"), 2),
        (PathBuf::from("project/automation_join/occurrences.rs"), 4),
        (PathBuf::from("project/automation_join/reporting.rs"), 5),
        (PathBuf::from("project/automation_join.rs"), 2),
        (PathBuf::from("project/automation_points.rs"), 11),
        (PathBuf::from("project/groups/references.rs"), 25),
        (PathBuf::from("project/groups/reporting.rs"), 2),
        (PathBuf::from("project/groups.rs"), 17),
        (PathBuf::from("project/mod_grids/config.rs"), 17),
        (PathBuf::from("project/mod_grids/reporting.rs"), 2),
        (PathBuf::from("project/mod_grids/taps.rs"), 3),
        (PathBuf::from("project/mod_grids/targets.rs"), 8),
        (PathBuf::from("project/mod_grids/topology.rs"), 6),
        (PathBuf::from("project/mod_grids.rs"), 11),
        (PathBuf::from("project/patch_settings.rs"), 17),
        (PathBuf::from("project/patterns/automation.rs"), 3),
        (PathBuf::from("project/patterns/bindings.rs"), 4),
        (PathBuf::from("project/patterns/notes.rs"), 4),
        (PathBuf::from("project/patterns/pooled/topology.rs"), 5),
        (PathBuf::from("project/patterns/pooled.rs"), 11),
        (PathBuf::from("project/patterns/racks.rs"), 1),
        (PathBuf::from("project/patterns/values.rs"), 2),
        (PathBuf::from("project/patterns.rs"), 9),
        (PathBuf::from("project/sections/fields.rs"), 2),
        (PathBuf::from("project/sections.rs"), 3),
        (PathBuf::from("project/sends/reporting.rs"), 5),
        (PathBuf::from("project/sends/source.rs"), 7),
        (PathBuf::from("project/song_transport/changes.rs"), 5),
        (PathBuf::from("project/song_transport/scalars.rs"), 7),
        (PathBuf::from("project/song_transport.rs"), 3),
        (PathBuf::from("sample_library/metadata.rs"), 3),
        (PathBuf::from("sample_library/reporting.rs"), 3),
        (PathBuf::from("sampler/nodes.rs"), 6),
    ]);
    assert_eq!(
        actual, expected,
        "new whole-value dispatch inputs need an interpreter review and controls"
    );
}
