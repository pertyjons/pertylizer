//! Multi-member diagnostics and logical Script values; no archive/publication claim.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod fixture;
use std::sync::Arc;
use synth_project_v2::choices::ModMatrixGridSize;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::ProjectDocument,
    format::FormatReadLimits,
    graph::{GraphNode, NodeDefinition},
    identity::{GraphId, NodeId},
    json::CanonicalJsonDepth,
    mod_grid::{
        ModGridCandidate, ModGridConfig, ModGridDefinition, ModGridNode, ModGridScope,
        ModGridVersion,
    },
    mod_matrix::{ControlScriptNode, ModMatrixDefinition, ModMatrixPosition, ModMatrixSlot},
    script_bindings::ScriptBindingTable,
    script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
    scripts::{ScriptDefinition, ScriptDomain, ScriptParameterId},
    values::{BipolarAmount, ParameterKey},
};
use synth_v1_import::conversion::{catalogue::Catalogue, report::*, source::*};
const PROJECT: &[u8] = b"{\"file_type\":\"project\",\"version\":\"1.1\",\"x\":-0.0}";
const METADATA: &[u8] = b"{\"x\":1.00}";
fn pointer(text: &str) -> JsonPointer {
    JsonPointer::parse(text.into()).unwrap()
}
fn name(text: &str) -> SourceMemberName {
    SourceMemberName::parse(text.into()).unwrap()
}
fn capture_members(entries: &[(&str, &[u8])]) -> Arc<SourceCapture> {
    let mut builder = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(entries.len()),
        CaptureLimits {
            members: SourceMemberCount::new(4),
            names: SourceNameBytes::new(1024),
            payload: SourcePayloadBytes::new(4096),
            values: JsonValueCount::new(100),
            pointers: JsonPointerBytes::new(4096),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    for (key, bytes) in entries {
        builder.admit_member(&name(key), bytes).unwrap();
    }
    Arc::new(builder.finish().unwrap())
}
fn capture() -> Arc<SourceCapture> {
    capture_members(&[
        ("samples/1.wav", b"abc"),
        ("project.json", PROJECT),
        ("metadata.json", METADATA),
        ("extra/", b""),
    ])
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
fn script(batch: &mut AllocationBatch) -> (NodeId, ScriptDefinition) {
    let node = batch.allocate().unwrap();
    let state = batch.allocate().unwrap();
    let knobs = ScriptParameterState::empty()
        .reserve(["absent", "stored"].map(|key| ParameterKey::try_from(key.to_owned()).unwrap()))
        .unwrap();
    let knobs = knobs
        .with_values(vec![ScriptStoredValue {
            id: ScriptParameterId::new(1),
            value: ScriptKnobValue::try_from(-0.0).unwrap(),
        }])
        .unwrap();
    (
        node,
        ScriptDefinition::new(
            ScriptDomain::Control,
            "param absent = 0.25; param stored = 0.5; out1 = stored;"
                .to_owned()
                .into(),
            state,
            knobs,
            ScriptBindingTable::empty(),
        ),
    )
}
fn matrix(batch: &mut AllocationBatch) -> (NodeId, NodeDefinition, NodeId) {
    let parent = batch.allocate().unwrap();
    let (child, definition) = script(batch);
    let child_id = child;
    let mut child = Some(ControlScriptNode::new(child, "child".into(), definition).unwrap());
    let slots = (0..16u8)
        .map(|slot| ModMatrixSlot {
            position: ModMatrixPosition::try_from(slot).unwrap(),
            source: None,
            destination: None,
            amount: BipolarAmount::try_from(0.0).unwrap(),
            enabled: false,
            script: if slot == 0 { child.take() } else { None },
        })
        .collect();
    (
        parent,
        NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(ModMatrixGridSize::Grid1x1, slots).unwrap(),
        )),
        child_id,
    )
}
fn native() -> (ProjectDocument, GraphId, [NodeId; 4]) {
    let (mut data, assets) = fixture::fixture();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    let (dsp, definition) = script(&mut batch);
    data.master.effects.nodes.push(GraphNode {
        id: dsp,
        description: "root".into(),
        definition: NodeDefinition::Script(definition),
    });
    let (parent, definition, child) = matrix(&mut batch);
    data.master.effects.nodes.push(GraphNode {
        id: parent,
        description: "matrix".into(),
        definition,
    });
    data.master.effect_order.extend([dsp, parent]);
    let grid = batch.allocate().unwrap();
    let (grid_root, definition) = script(&mut batch);
    let grid_root = ModGridNode {
        id: grid_root,
        description: "grid script".into(),
        config: ModGridConfig::Module {
            definition: Box::new(NodeDefinition::Script(definition)),
            seed: None,
        },
    };
    let (grid_parent, definition, grid_child) = matrix(&mut batch);
    let ids = [dsp, child, grid_root.id, grid_child];
    data.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: grid,
            name: "Grid".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: vec![],
            nodes: vec![
                grid_root,
                ModGridNode {
                    id: grid_parent,
                    description: "grid matrix".into(),
                    config: ModGridConfig::Module {
                        definition: Box::new(definition),
                        seed: None,
                    },
                },
            ],
            edges: vec![],
        })
        .unwrap(),
    );
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    let graph = data.master.effects.id;
    (data.validate(&assets).unwrap(), graph, ids)
}
fn exact(node: NodeId, parameter: u16) -> ReportAction {
    ReportAction::Exact {
        destination: ReportDestination::ScriptParameter {
            node,
            parameter: ScriptParameterId::new(parameter),
        },
    }
}
fn absence(node: NodeId) -> ReportAction {
    ReportAction::Normalized {
        destination: ReportDestination::ScriptParameter {
            node,
            parameter: ScriptParameterId::new(0),
        },
        reason: Normalization::NativeAbsence,
        policy: PolicyId::new("fixture_absent_knob".into()).unwrap(),
        evidence: None,
    }
}
fn omitted() -> ReportAction {
    ReportAction::Omitted {
        reason: Omission::UnknownField,
    }
}
fn unqualified() -> ReportAction {
    ReportAction::Unqualified {
        owner: ReportOwner::Document,
        capability: CapabilityId::new("pcm_decoding".into()).unwrap(),
    }
}
fn golden_report(
    budget: ReportLimits,
    capture: Arc<SourceCapture>,
    doc: &ProjectDocument,
    node: NodeId,
) -> Result<ConversionReport, ReportError> {
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new_v3(capture.clone(), doc, &catalogue, budget)?;
    report.record(pointer("/x"), exact(node, 1))?;
    report.record_at(
        capture
            .coordinate(&name("metadata.json"), pointer("/x"))
            .unwrap(),
        omitted(),
    )?;
    report.record_at(
        capture
            .coordinate(&name("samples/1.wav"), JsonPointer::root())
            .unwrap(),
        unqualified(),
    )?;
    report.record_at(
        capture
            .coordinate(&name("extra/"), JsonPointer::root())
            .unwrap(),
        ReportAction::Omitted {
            reason: Omission::UnsupportedKind,
        },
    )?;
    report.finish()
}
#[test]
fn version_three_exact_wire_budget_and_original_member_payloads_are_pinned() {
    let source = capture();
    let (doc, _, ids) = native();
    let report = golden_report(limits(), source.clone(), &doc, ids[0]).unwrap();
    let mut wire = report.export_json().to_owned();
    let json: serde_json::Value = serde_json::from_str(&wire).unwrap();
    for key in ["catalogue_revision", "native_semantic_digest"] {
        wire = wire.replace(json["header"][key].as_str().unwrap(), &format!("<{key}>"));
    }
    assert_eq!(
        wire,
        include_str!("fixtures/v1_report_export_v3.json").trim_end()
    );
    assert_eq!(
        report
            .entries()
            .map(|row| row.source_document().unwrap().to_owned())
            .collect::<Vec<_>>(),
        ["project", "metadata.json", "samples/1.wav", "extra/"]
    );
    assert_eq!(report.entries().next().unwrap().native_json(), Some("-0.0"));
    assert_eq!(report.entries().nth(1).unwrap().original(), Some("1.00"));
    assert_eq!(report.entries().nth(2).unwrap().original(), None);
    assert!(Arc::ptr_eq(report.capture().unwrap(), &source));
    let mut exact_budget = limits();
    exact_budget.encoded_bytes = ReportBytes::new(report.export_json().len());
    assert!(golden_report(exact_budget, source.clone(), &doc, ids[0]).is_ok());
    exact_budget.encoded_bytes = ReportBytes::new(report.export_json().len() - 1);
    assert!(matches!(
        golden_report(exact_budget, source, &doc, ids[0]),
        Err(ReportError::Budget)
    ));
    report.verify_candidate(&doc).unwrap();
    let (mut changed, assets) = fixture::fixture();
    changed.metadata.name = "another".into();
    assert!(matches!(
        report.verify_candidate(&changed.validate(&assets).unwrap()),
        Err(ReportError::CandidateMismatch)
    ));
    drop(doc);
    assert_eq!(
        report
            .capture()
            .unwrap()
            .member(&name("samples/1.wav"))
            .unwrap()
            .bytes(),
        b"abc"
    );
}
#[test]
fn logical_script_parameters_resolve_each_owner_and_preserve_sparse_absence() {
    let (doc, _, ids) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
    for node in ids {
        report.record(pointer("/x"), exact(node, 1)).unwrap();
        report.record(pointer("/missing"), absence(node)).unwrap();
    }
    let report = report.finish().unwrap();
    assert_eq!(
        report
            .entries()
            .map(|row| row.native_json().unwrap().to_owned())
            .collect::<Vec<_>>(),
        [
            "-0.0", "null", "-0.0", "null", "-0.0", "null", "-0.0", "null"
        ]
    );
    let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    assert_eq!(
        json["entries"][0]["action"]["destination"]["parameter"],
        "1"
    );
    assert_eq!(
        json["entries"][1]["action"]["destination"]["parameter"],
        "0"
    );
    for (node, parameter) in [(ids[0], 2), (doc.data().master.effects.nodes[1].id, 0)] {
        let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
        assert!(matches!(
            report.record(pointer("/x"), exact(node, parameter)),
            Err(ReportError::Destination)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
    assert!(matches!(
        report.record(pointer("/x"), exact(ids[0], 0)),
        Err(ReportError::Field)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn structural_paths_cannot_attribute_script_state_or_any_containing_subtree() {
    let (doc, graph, ids) = native();
    let catalogue = Catalogue::builtin().unwrap();
    for path in [
        "/script/parameter_state",
        "/script/parameter_state/values/0/value",
        "/script/parameter_state/history",
    ] {
        let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
        let action = ReportAction::Exact {
            destination: ReportDestination::NodeField {
                graph,
                node: ids[0],
                field: NativeFieldPath::parse(path.into()).unwrap(),
            },
        };
        assert!(matches!(
            report.record(pointer("/x"), action),
            Err(ReportError::Field)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    assert!(matches!(
        NativeFieldPath::parse("/script".into()),
        Err(ReportError::Field)
    ));
    for path in [
        "/mod_matrix/slots",
        "/mod_matrix/slots/0/script/definition/parameter_state/values/0/value",
    ] {
        let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
        assert!(matches!(
            report.record(
                pointer("/x"),
                ReportAction::Exact {
                    destination: ReportDestination::NodeField {
                        graph,
                        node: doc.data().master.effects.nodes[1].id,
                        field: NativeFieldPath::parse(path.into()).unwrap()
                    }
                }
            ),
            Err(ReportError::Field)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    for path in [
        "/master/effects",
        "/master/effects/nodes/0/definition/script/parameter_state/values/0/value",
        "/mod_grids",
        "/mod_grids/0/nodes/0/config/module/definition/script/parameter_state/history",
    ] {
        let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
        assert!(matches!(
            report.record(
                pointer("/x"),
                ReportAction::Exact {
                    destination: ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(path.into()).unwrap()
                    }
                }
            ),
            Err(ReportError::Field)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
    report
        .record(
            pointer("/x"),
            ReportAction::Exact {
                destination: ReportDestination::NodeField {
                    graph,
                    node: ids[0],
                    field: NativeFieldPath::parse("/script/source".into()).unwrap(),
                },
            },
        )
        .unwrap();
    assert_eq!(report.finish().unwrap().entries().count(), 1);
}
#[test]
fn source_mismatch_blob_exactness_and_capability_retargeting_poison_completion() {
    let (doc, _, ids) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture();
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    let foreign = capture()
        .coordinate(&name("project"), pointer("/x"))
        .unwrap();
    assert!(matches!(
        report.record_at(foreign, omitted()),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    assert!(matches!(
        report.record_at(
            source
                .coordinate(&name("samples/1.wav"), JsonPointer::root())
                .unwrap(),
            exact(ids[0], 1)
        ),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    report.record(pointer("/x"), unqualified()).unwrap();
    report.record(pointer("/x"), unqualified()).unwrap();
    assert!(matches!(
        report.record_at(
            source
                .coordinate(&name("samples/1.wav"), JsonPointer::root())
                .unwrap(),
            unqualified()
        ),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn evidence_failure_and_logical_capture_budget_are_fail_closed() {
    let (doc, _, ids) = native();
    let catalogue = Catalogue::builtin().unwrap();
    for evidence in ["{", "null trailing"] {
        let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, limits()).unwrap();
        assert!(report.value_evidence(evidence).is_err());
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    let mut budget = limits();
    budget.native_capture_bytes = ReportBytes::new(8);
    let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, budget).unwrap();
    report.record(pointer("/x"), exact(ids[0], 1)).unwrap(); // -0.0: four bytes
    report.record(pointer("/x"), exact(ids[0], 1)).unwrap(); // captured once
    report.record(pointer("/missing"), absence(ids[0])).unwrap(); // null: four bytes
    assert_eq!(report.finish().unwrap().entries().count(), 3);
    budget.native_capture_bytes = ReportBytes::new(7);
    let mut report = ReportBuilder::new_v3(capture(), &doc, &catalogue, budget).unwrap();
    report.record(pointer("/x"), exact(ids[0], 1)).unwrap();
    assert!(matches!(
        report.record(pointer("/missing"), absence(ids[0])),
        Err(ReportError::Budget)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn older_report_profiles_refuse_new_coordinates_and_destinations() {
    let (doc, _, ids) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let source = capture();
    for version in [1, 2] {
        let make = || {
            if version == 1 {
                ReportBuilder::new(source.primary().clone(), &doc, &catalogue, limits()).unwrap()
            } else {
                ReportBuilder::new_v2(source.primary().clone(), &doc, &catalogue, limits()).unwrap()
            }
        };
        let mut report = make();
        assert!(matches!(
            report.record(pointer("/x"), exact(ids[0], 1)),
            Err(ReportError::Version)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
        let mut report = make();
        assert!(matches!(
            report.record_at(
                source.coordinate(&name("project"), pointer("/x")).unwrap(),
                omitted()
            ),
            Err(ReportError::Version)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn missing_members_have_explicit_presence_and_never_claim_transferred_values() {
    let source = capture_members(&[("project.json", PROJECT)]);
    let (doc, _, ids) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let missing = || {
        source
            .coordinate(&name("metadata.json"), JsonPointer::root())
            .unwrap()
    };
    let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
    report
        .record_at(
            missing(),
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse("/metadata/author".into()).unwrap(),
                },
                reason: Normalization::NativeAbsence,
                policy: PolicyId::new("fixture_metadata_absent".into()).unwrap(),
                evidence: None,
            },
        )
        .unwrap();
    let report = report.finish().unwrap();
    let wire: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    assert_eq!(wire["entries"][0]["source_document"], "metadata.json");
    assert_eq!(
        wire["entries"][0]["source"],
        serde_json::json!({"kind":"missing_member"})
    );
    assert_eq!(wire["entries"][0]["native_json"], "null");
    assert_eq!(
        wire["header"]["source_members"].as_array().unwrap().len(),
        1
    );
    for action in [exact(ids[0], 1), unqualified()] {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        assert!(matches!(
            report.record_at(missing(), action),
            Err(ReportError::Source)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    for reason in [Normalization::SourceDefault, Normalization::NativeDefault] {
        let mut report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits()).unwrap();
        let mut action = absence(ids[0]);
        let ReportAction::Normalized { reason: actual, .. } = &mut action else {
            panic!("fixture action");
        };
        *actual = reason;
        assert!(matches!(
            report.record(pointer("/missing"), action),
            Err(ReportError::Field)
        ));
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
    let mut report = ReportBuilder::new_v3(source, &doc, &catalogue, limits()).unwrap();
    let null = report.value_evidence("null").unwrap();
    assert!(matches!(
        report.record(
            pointer("/x"),
            ReportAction::ValueChange {
                destination: ReportDestination::ScriptParameter {
                    node: ids[0],
                    parameter: ScriptParameterId::new(0)
                },
                reason: ValueChangeReason::NativeDefault,
                policy: PolicyId::new("fixture_absent".into()).unwrap(),
                before: None,
                after: null,
            }
        ),
        Err(ReportError::Field)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
#[test]
fn streamed_inventory_escaping_and_failed_evidence_count_against_exact_budgets() {
    let source = capture_members(&[("project.json", PROJECT), ("odd\"å", b"opaque")]);
    let (doc, _, _) = native();
    let catalogue = Catalogue::builtin().unwrap();
    let report = ReportBuilder::new_v3(source.clone(), &doc, &catalogue, limits())
        .unwrap()
        .finish()
        .unwrap();
    assert!(report.export_json().contains("odd\\\"å"));
    let mut budget = limits();
    budget.encoded_bytes = ReportBytes::new(report.export_json().len());
    assert_eq!(
        ReportBuilder::new_v3(source.clone(), &doc, &catalogue, budget)
            .unwrap()
            .finish()
            .unwrap()
            .export_json(),
        report.export_json()
    );
    budget.encoded_bytes = ReportBytes::new(report.export_json().len() - 1);
    assert!(matches!(
        ReportBuilder::new_v3(source.clone(), &doc, &catalogue, budget),
        Err(ReportError::Budget)
    ));
    let mut report = ReportBuilder::new_v3(source, &doc, &catalogue, limits()).unwrap();
    let oversized = format!("\"{}\"", "x".repeat(limits().encoded_bytes.get()));
    assert!(matches!(
        report.value_evidence(&oversized),
        Err(ReportError::Budget)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}
