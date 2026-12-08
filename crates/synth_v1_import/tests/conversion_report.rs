//! Source lexical fidelity and report failure boundaries, without V1 execution.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use sha2::{Digest, Sha256};
use std::sync::Arc;
use synth_core_v2::Gain;
use synth_project_v2::{
    authoring::AllocationAuthority,
    document::ProjectDocument,
    format::FormatReadLimits,
    graph::{AmplifierDefinition, GraphNode, NodeDefinition},
    identity::{GraphId, NodeId},
    json::{CanonicalJsonBytes, CanonicalJsonDepth},
    values::{LinearGain, Pan},
};
use synth_v1_import::conversion::{catalogue::Catalogue, report::*, source::*};
fn pointer(text: &str) -> JsonPointer {
    JsonPointer::parse(text.to_owned()).unwrap()
}
fn source_limits() -> SourceLimits {
    SourceLimits {
        envelope: FormatReadLimits::DEFAULT,
        values: JsonValueCount::new(1024),
        pointer_bytes: JsonPointerBytes::new(32768),
    }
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
fn source() -> Arc<SourceDocument> {
    Arc::new(SourceDocument::decode(Arc::from(r#" { "file_type":"project", "version":"1.1", "level":1.0, "x": -0.0, "null":null, "a/b":{"~x":[ 1e1000, "å\n" ]} } "#),source_limits()).unwrap())
}
fn native() -> (ProjectDocument, GraphId, NodeId) {
    let (mut data, assets) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let node = batch.allocate().unwrap();
    data.master.effects.nodes.push(GraphNode {
        id: node,
        description: "Native amplifier".into(),
        definition: NodeDefinition::Amplifier(AmplifierDefinition {
            level: LinearGain::try_from(Gain::UNITY).unwrap(),
            pan: Pan::try_from(0.0).unwrap(),
            cv_bipolar: false,
        }),
    });
    data.master.effect_order.push(node);
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let graph = data.master.effects.id;
    (data.validate(&assets).unwrap(), graph, node)
}
fn field(graph: GraphId, node: NodeId) -> ReportDestination {
    ReportDestination::NodeField {
        graph,
        node,
        field: NativeFieldPath::parse("/amplifier/level".into()).unwrap(),
    }
}
#[test]
fn source_index_retains_exact_lexemes_decoded_keys_and_null_presence() {
    let input = source();
    for (path, expected) in [
        ("/x", "-0.0"),
        ("/null", "null"),
        ("/a~1b/~0x/0", "1e1000"),
        ("/a~1b/~0x/1", r#""å\n""#),
    ] {
        assert_eq!(input.value(&pointer(path)), Some(expected));
    }
    assert!(input.value(&pointer("/absent")).is_none());
    assert!(input.text().starts_with(" { "));
    assert_eq!(input.locations().count(), 10);
    for bad in ["relative", "/~", "/~2"] {
        assert!(JsonPointer::parse(bad.to_owned()).is_err());
    }
    for text in [
        r#"{"file_type":"project","version":"1.1","a":1,"\u0061":2}"#,
        r#"{"file_type":"project","version":"1.1","x":{"/":1,"\u002f":2}}"#,
    ] {
        assert!(matches!(
            SourceDocument::decode(Arc::from(text), source_limits()),
            Err(SourceError::Duplicate(_))
        ));
    }
}
#[test]
fn source_budgets_and_versions_refuse_before_a_report_exists() {
    let text: Arc<str> = Arc::from(source().text());
    let mut limits = source_limits();
    limits.values = JsonValueCount::new(1);
    assert!(matches!(
        SourceDocument::decode(text.clone(), limits),
        Err(SourceError::Index)
    ));
    let mut limits = source_limits();
    limits.pointer_bytes = JsonPointerBytes::new(1);
    assert!(matches!(
        SourceDocument::decode(text.clone(), limits),
        Err(SourceError::Index)
    ));
    let mut limits = source_limits();
    limits.envelope.json.depth = CanonicalJsonDepth::try_from(1).unwrap();
    assert!(matches!(
        SourceDocument::decode(text.clone(), limits),
        Err(SourceError::Depth)
    ));
    let mut limits = source_limits();
    limits.envelope.json.bytes = CanonicalJsonBytes::new(1);
    assert!(matches!(
        SourceDocument::decode(text, limits),
        Err(SourceError::Bytes)
    ));
    let mut limited = source_limits();
    limited.envelope.total_decoded_bytes = synth_project_v2::format::ByteLength::new(1);
    assert!(matches!(
        SourceDocument::decode(Arc::from("??"), limited),
        Err(SourceError::Format(_))
    ));
    let native = serde_json::json!({"format":"pertylizer-project","version":3});
    assert!(matches!(
        SourceDocument::decode(
            Arc::from(serde_json::to_string(&native).unwrap()),
            source_limits()
        ),
        Err(SourceError::Version)
    ));
    for version in ["1.0", "1.1"] {
        assert!(
            SourceDocument::decode(
                Arc::from(format!(
                    r#"{{"file_type":"project","version":"{version}"}}"#
                )),
                source_limits()
            )
            .is_ok()
        );
    }
    for text in [
        r#"{"file_type":"project","version":"9"}"#,
        r#"{"file_type":"patch","version":"1.0"}"#,
        "[]",
        "{",
    ] {
        assert!(SourceDocument::decode(Arc::from(text), source_limits()).is_err());
    }
}
#[test]
fn byte_ingress_preserves_payload_and_refuses_text_repair_before_indexing() {
    let payload =
        "\r\n {\"file_type\":\"project\",\"version\":\"1.1\",\"name\":\"å\",\"x\":-0.0} \r\n";
    let mut bytes = payload.as_bytes().to_vec();
    let admitted = SourceDocument::decode_bytes(&bytes, source_limits()).unwrap();
    bytes.fill(0);
    assert_eq!(admitted.text().as_bytes(), payload.as_bytes());
    assert_eq!(admitted.value(&pointer("/x")), Some("-0.0"));
    assert!(matches!(
        SourceDocument::decode_bytes(b"\xff", source_limits()),
        Err(SourceError::Utf8(_))
    ));
    let with_bom = format!("\u{feff}{payload}");
    assert!(matches!(
        SourceDocument::decode_bytes(with_bom.as_bytes(), source_limits()),
        Err(SourceError::Json(_))
    ));
    let mut limits = source_limits();
    limits.envelope.json.bytes = CanonicalJsonBytes::new(0);
    assert!(matches!(
        SourceDocument::decode_bytes(b"\xff", limits),
        Err(SourceError::Bytes)
    ));
    let mut limits = source_limits();
    limits.envelope.total_decoded_bytes = synth_project_v2::format::ByteLength::new(0);
    assert!(matches!(
        SourceDocument::decode_bytes(b"\xff", limits),
        Err(SourceError::Format(_))
    ));
    let mut limits = source_limits();
    limits.values = JsonValueCount::new(1);
    assert!(matches!(
        SourceDocument::decode_bytes(payload.as_bytes(), limits),
        Err(SourceError::Index)
    ));
}
#[test]
fn reports_bind_source_and_native_fields_without_owning_native_state() {
    let (source, native, catalogue) = (source(), native(), Catalogue::builtin().unwrap());
    let (document, graph, node) = native;
    let before = serde_json::to_string(&document).unwrap();
    let mut builder =
        ReportBuilder::new(source.clone(), &document, &catalogue, report_limits()).unwrap();
    builder
        .record(
            pointer("/level"),
            ReportAction::Exact {
                destination: field(graph, node),
            },
        )
        .unwrap();
    builder
        .record(
            pointer("/null"),
            ReportAction::Omitted {
                reason: Omission::UnknownField,
            },
        )
        .unwrap();
    builder
        .record(
            pointer("/missing"),
            ReportAction::Normalized {
                destination: field(graph, node),
                reason: Normalization::NativeDefault,
                policy: PolicyId::new("native_amplifier_level".into()).unwrap(),
                evidence: None,
            },
        )
        .unwrap();
    for path in ["/a~1b", "/"] {
        let path = if path == "/" {
            pointer("")
        } else {
            pointer(path)
        };
        builder
            .record(
                path,
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(node),
                    capability: CapabilityId::new("amplifier_execution".into()).unwrap(),
                },
            )
            .unwrap();
    }
    let report = builder.finish().unwrap();
    assert_eq!(report.entries().count(), 4);
    let entries: Vec<_> = report.entries().collect();
    assert_eq!(entries[0].original(), Some("1.0"));
    assert_eq!(entries[0].native_json(), Some("1.0"));
    assert_eq!(entries[1].original(), Some("null"));
    assert_eq!(entries[2].original(), None);
    let encoded: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    assert_eq!(encoded["entries"][1]["source"]["kind"], "present");
    assert_eq!(encoded["entries"][2]["source"]["kind"], "missing");
    assert_eq!(serde_json::to_string(&document).unwrap(), before);
    drop(source);
    drop(document);
    assert!(report.source().text().contains("1e1000"));
}
#[test]
fn any_failed_record_poisoning_prevents_truncated_completion() {
    let (document, graph, node) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut limits = report_limits();
    limits.entries = ReportEntries::new(1);
    let mut builder = ReportBuilder::new(source(), &document, &catalogue, limits).unwrap();
    builder
        .record(
            pointer("/null"),
            ReportAction::Omitted {
                reason: Omission::UnknownField,
            },
        )
        .unwrap();
    assert!(matches!(
        builder.record(
            pointer("/x"),
            ReportAction::Exact {
                destination: field(graph, node)
            }
        ),
        Err(ReportError::Budget)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    for target in [
        ReportDestination::NodeField {
            graph,
            node,
            field: NativeFieldPath::parse("/amplifier/absent".into()).unwrap(),
        },
        field(graph, NodeId::try_from(999_u64).unwrap()),
    ] {
        let mut builder =
            ReportBuilder::new(source(), &document, &catalogue, report_limits()).unwrap();
        assert!(
            builder
                .record(
                    pointer("/x"),
                    ReportAction::Exact {
                        destination: target
                    }
                )
                .is_err()
        );
        assert!(builder.finish().is_err());
    }
}
#[test]
fn encoded_budget_counts_escaping_and_numbers_never_turn_into_null() {
    let (document, graph, node) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let make = |limits| {
        let mut builder = ReportBuilder::new(source(), &document, &catalogue, limits)?;
        builder.record(
            pointer("/a~1b/~0x/1"),
            ReportAction::Normalized {
                destination: field(graph, node),
                reason: Normalization::SourceSetter,
                policy: PolicyId::new("v1_normalization".into())?,
                evidence: Some(NumericEvidence {
                    before: DiagnosticNumber::from_binary32(f32::INFINITY),
                    after: DiagnosticNumber::from_binary32(-0.0),
                }),
            },
        )?;
        builder.finish()
    };
    let full = make(report_limits()).unwrap();
    let length = full.export_json().len();
    let mut exact = report_limits();
    exact.encoded_bytes = ReportBytes::new(length);
    assert_eq!(make(exact).unwrap().export_json(), full.export_json());
    exact.encoded_bytes = ReportBytes::new(length - 1);
    assert!(matches!(make(exact), Err(ReportError::Budget)));
    let json: serde_json::Value = serde_json::from_str(full.export_json()).unwrap();
    assert_eq!(
        json["entries"][0]["action"]["evidence"]["before"]["kind"],
        "positive_infinity"
    );
    assert_eq!(
        json["entries"][0]["action"]["evidence"]["after"]["bits"],
        (-0.0_f32).to_bits()
    );
}

fn json_index_census(value: &serde_json::Value, path: &str) -> (usize, usize) {
    let mut count = 1;
    let mut bytes = path.len();
    let children: Vec<_> = match value {
        serde_json::Value::Object(fields) => fields
            .iter()
            .map(|(key, value)| {
                (
                    format!("{path}/{}", key.replace('~', "~0").replace('/', "~1")),
                    value,
                )
            })
            .collect(),
        serde_json::Value::Array(values) => values
            .iter()
            .enumerate()
            .map(|(index, value)| (format!("{path}/{index}"), value))
            .collect(),
        _ => Vec::new(),
    };
    for (child, value) in children {
        let (child_count, child_bytes) = json_index_census(value, &child);
        count += child_count;
        bytes += child_bytes;
    }
    (count, bytes)
}

#[test]
fn invalid_paths_policies_and_destinations_poison_report_completion() {
    let (document, graph, node) = native();
    let catalogue = Catalogue::builtin().unwrap();
    for id in ["", "not a policy", "slash/name"] {
        assert!(PolicyId::new(id.into()).is_err());
        assert!(CapabilityId::new(id.into()).is_err());
    }
    for field in ["", "/amplifier", "relative"] {
        assert!(NativeFieldPath::parse(field.into()).is_err());
    }
    let normalized = |destination, reason| ReportAction::Normalized {
        destination,
        reason,
        policy: PolicyId::new("fixture_policy".into()).unwrap(),
        evidence: None,
    };
    for (path, action) in [
        (
            pointer("/absent"),
            ReportAction::Omitted {
                reason: Omission::UnknownField,
            },
        ),
        (
            pointer("/x/absent"),
            normalized(field(graph, node), Normalization::NativeDefault),
        ),
        (
            pointer("/x"),
            normalized(
                ReportDestination::entity(node),
                Normalization::NativeDefault,
            ),
        ),
        (
            pointer("/x"),
            normalized(field(graph, node), Normalization::NativeAbsence),
        ),
        (
            pointer("/x"),
            ReportAction::Unqualified {
                owner: ReportOwner::entity(NodeId::try_from(999_u64).unwrap()),
                capability: CapabilityId::new("execution".into()).unwrap(),
            },
        ),
    ] {
        let mut builder =
            ReportBuilder::new(source(), &document, &catalogue, report_limits()).unwrap();
        assert!(builder.record(path, action).is_err());
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
    let mut limits = report_limits();
    limits.native_capture_bytes = ReportBytes::new(1);
    let mut builder = ReportBuilder::new(source(), &document, &catalogue, limits).unwrap();
    assert!(matches!(
        builder.record(
            pointer("/level"),
            ReportAction::Exact {
                destination: field(graph, node)
            }
        ),
        Err(ReportError::Budget)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    assert!(SnapshotFieldPath::parse(String::new()).is_err());
    let mut builder = ReportBuilder::new(source(), &document, &catalogue, report_limits()).unwrap();
    assert!(matches!(
        builder.record(
            pointer("/level"),
            ReportAction::Exact {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse("/absent".into()).unwrap()
                }
            }
        ),
        Err(ReportError::Destination)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    for variant in 0..3 {
        let mut limits = report_limits();
        match variant {
            0 => limits.native_capture_bytes = ReportBytes::new(1),
            1 => limits.native_index_values = JsonValueCount::new(0),
            _ => limits.native_index_pointer_bytes = JsonPointerBytes::new(0),
        }
        let mut builder = ReportBuilder::new(source(), &document, &catalogue, limits).unwrap();
        assert!(matches!(
            builder.record(
                pointer("/level"),
                ReportAction::Exact {
                    destination: ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse("/metadata/author".into()).unwrap()
                    }
                }
            ),
            Err(ReportError::Budget)
        ));
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
    let node_text =
        serde_json::to_string(&document.data().master.effects.nodes[0].definition).unwrap();
    let snapshot_text = serde_json::to_string(&document).unwrap();
    let node_census = json_index_census(&serde_json::from_str(&node_text).unwrap(), "");
    let snapshot_census = json_index_census(&serde_json::from_str(&snapshot_text).unwrap(), "");
    assert_eq!(node_census, (5, 61));
    let mut exact_once = report_limits();
    exact_once.native_capture_bytes = ReportBytes::new(node_text.len());
    exact_once.native_index_values = JsonValueCount::new(node_census.0);
    exact_once.native_index_pointer_bytes = JsonPointerBytes::new(node_census.1);
    let mut builder = ReportBuilder::new(source(), &document, &catalogue, exact_once).unwrap();
    for _ in 0..2 {
        builder
            .record(
                pointer("/level"),
                ReportAction::Exact {
                    destination: field(graph, node),
                },
            )
            .unwrap();
    }
    assert_eq!(builder.finish().unwrap().entries().count(), 2);
    for variant in 0..3 {
        let mut limits = report_limits();
        limits.native_capture_bytes = ReportBytes::new(node_text.len() + snapshot_text.len());
        limits.native_index_values = JsonValueCount::new(node_census.0 + snapshot_census.0);
        limits.native_index_pointer_bytes =
            JsonPointerBytes::new(node_census.1 + snapshot_census.1);
        match variant {
            0 => limits.native_capture_bytes = ReportBytes::new(snapshot_text.len()),
            1 => limits.native_index_values = JsonValueCount::new(snapshot_census.0),
            _ => limits.native_index_pointer_bytes = JsonPointerBytes::new(snapshot_census.1),
        }
        let mut builder = ReportBuilder::new(source(), &document, &catalogue, limits).unwrap();
        builder
            .record(
                pointer("/level"),
                ReportAction::Exact {
                    destination: field(graph, node),
                },
            )
            .unwrap();
        assert!(matches!(
            builder.record(
                pointer("/null"),
                ReportAction::Exact {
                    destination: ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse("/metadata/author".into()).unwrap()
                    }
                }
            ),
            Err(ReportError::Budget)
        ));
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
}
#[test]
fn report_export_version_one_wire_shape_is_pinned() {
    let (document, graph, node) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder = ReportBuilder::new(source(), &document, &catalogue, report_limits()).unwrap();
    builder
        .record(
            pointer("/level"),
            ReportAction::Exact {
                destination: field(graph, node),
            },
        )
        .unwrap();
    builder
        .record(
            pointer("/null"),
            ReportAction::Omitted {
                reason: Omission::UnknownField,
            },
        )
        .unwrap();
    builder
        .record(
            pointer("/missing_author"),
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse("/metadata/author".into()).unwrap(),
                },
                reason: Normalization::NativeAbsence,
                policy: PolicyId::new("fixture_optional_author_absent".into()).unwrap(),
                evidence: None,
            },
        )
        .unwrap();
    builder
        .record(
            pointer("/a~1b"),
            ReportAction::Unqualified {
                owner: ReportOwner::entity(node),
                capability: CapabilityId::new("fixture_amplifier_execution".into()).unwrap(),
            },
        )
        .unwrap();
    builder
        .record(
            pointer(""),
            ReportAction::Unqualified {
                owner: ReportOwner::Document,
                capability: CapabilityId::new("fixture_transport_execution".into()).unwrap(),
            },
        )
        .unwrap();
    builder
        .record(
            pointer("/a~1b"),
            ReportAction::Unqualified {
                owner: ReportOwner::Document,
                capability: CapabilityId::new("fixture_transport_execution".into()).unwrap(),
            },
        )
        .unwrap();
    let report = builder.finish().unwrap();
    report.verify_candidate(&document).unwrap();
    let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    let keys = |value: &serde_json::Value| {
        value
            .as_object()
            .unwrap()
            .keys()
            .cloned()
            .collect::<std::collections::BTreeSet<_>>()
    };
    assert_eq!(
        keys(&json),
        ["header", "entries"]
            .into_iter()
            .map(str::to_owned)
            .collect()
    );
    assert_eq!(
        keys(&json["header"]),
        [
            "format",
            "version",
            "source_version",
            "source_sha256",
            "catalogue_revision",
            "native_namespace",
            "native_semantic_digest"
        ]
        .into_iter()
        .map(str::to_owned)
        .collect()
    );
    assert_eq!(json["header"]["format"], "pertylizer.v1_conversion_report");
    assert_eq!(json["header"]["version"], 1);
    let direct = Sha256::digest(serde_json::to_vec(&document).unwrap());
    assert_eq!(
        synth_project_v2::format::SemanticProjectDigest::of(&document)
            .unwrap()
            .bytes()
            .as_slice(),
        direct.as_slice()
    );
    let expected: String = direct.iter().map(|byte| format!("{byte:02x}")).collect();
    assert_eq!(json["header"]["native_semantic_digest"], expected);
    assert_eq!(
        json["entries"][2],
        serde_json::json!({"source_path":"/missing_author","source":{"kind":"missing"},"action":{"kind":"normalized","destination":{"kind":"snapshot_field","field":"/metadata/author"},"reason":"native_absence","policy":"fixture_optional_author_absent","evidence":null},"native_json":"null"})
    );
    assert_eq!(
        json["entries"][3],
        serde_json::json!({"source_path":"/a~1b","source":{"kind":"present","json":report.source().value(&pointer("/a~1b")).unwrap()},"action":{"kind":"unqualified","owner":{"kind":"entity","entity_kind":"node","id":node},"capability":"fixture_amplifier_execution"},"native_json":null})
    );
    assert_eq!(
        json["entries"][0],
        serde_json::json!({"source_path":"/level","source":{"kind":"present","json":"1.0"},"action":{"kind":"exact","destination":{"kind":"node_field","graph":graph,"node":node,"field":"/amplifier/level"}},"native_json":"1.0"})
    );
    assert_eq!(
        json["entries"][1],
        serde_json::json!({"source_path":"/null","source":{"kind":"present","json":"null"},"action":{"kind":"omitted","reason":"unknown_field"},"native_json":null})
    );
    assert_eq!(
        json["entries"][4]["action"],
        serde_json::json!({"kind":"unqualified","owner":{"kind":"document"},"capability":"fixture_transport_execution"})
    );
    assert_eq!(json["header"]["source_version"], "1.1");
    assert_eq!(json["header"]["native_namespace"], "17".repeat(16));
    assert_eq!(json["entries"][0]["action"]["destination"]["graph"], "4");
    assert_eq!(json["entries"][0]["action"]["destination"]["node"], "9");
    assert_eq!(json["entries"][3]["action"]["owner"]["id"], "9");
    assert_eq!(
        json["entries"][4],
        serde_json::json!({"source_path":"","source":{"kind":"present","json":report.source().text().trim()},"action":{"kind":"unqualified","owner":{"kind":"document"},"capability":"fixture_transport_execution"},"native_json":null})
    );
    let mut normalized = report.export_json().to_owned();
    for field in [
        "source_sha256",
        "catalogue_revision",
        "native_semantic_digest",
    ] {
        let value = json["header"][field].as_str().unwrap();
        assert_eq!(value.len(), 64);
        assert!(
            value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        );
        let actual = format!("\"{field}\":\"{value}\"");
        normalized = normalized.replacen(&actual, &format!("\"{field}\":\"<{field}>\""), 1);
    }
    let source_hash: String = Sha256::digest(report.source().text().as_bytes())
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect();
    assert_eq!(json["header"]["source_sha256"], source_hash);
    assert_eq!(
        json["header"]["catalogue_revision"],
        catalogue.source_revision()
    );
    assert_eq!(
        normalized,
        include_str!("fixtures/v1_report_export_v1.json").trim_end_matches('\n')
    );
    let mut changed = document.candidate();
    changed.metadata.description.push_str(" changed");
    let (_, assets) = fixture::fixture();
    let changed = changed.validate(&assets).unwrap();
    assert!(matches!(
        report.verify_candidate(&changed),
        Err(ReportError::CandidateMismatch)
    ));
    let nan = f32::from_bits(0xffc01234);
    let wire = serde_json::to_value(DiagnosticNumber::from_binary32(nan)).unwrap();
    assert_eq!(
        wire,
        serde_json::json!({"kind":"not_a_number","bits":nan.to_bits()})
    );
}
