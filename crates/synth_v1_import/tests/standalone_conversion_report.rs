//! Actual package targets, without invented project/report publication authority.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod canonical_fixture;
#[path = "../../synth_project_v2/tests/support/standalone_fixture.rs"]
mod fixture;
#[path = "../../synth_project_v2/tests/support/sample_map_fixture.rs"]
mod sample_map_fixture;
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::AllocationAuthority,
    editor::EditorLayoutScope,
    format::{
        FormatReadLimits,
        package::{DecodedPackage, ValidatedPackage},
    },
    sampling::SamplingData,
    standalone::{PresetCandidate, PresetContent},
    tuning::TuningSelection,
};
use synth_v1_import::conversion::{
    catalogue::Catalogue,
    graph_parts::{
        GraphConversionOutcome, GraphSourceLimits, InstrumentGraphTargets, convert_graph_parts,
    },
    report::*,
    source::*,
};
fn source(kind: StandaloneSourceKind) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode_standalone(
            Arc::from(match kind {
                StandaloneSourceKind::Patch => r#"{"name":"Instrument","value":-0.0}"#,
                StandaloneSourceKind::GroupTemplate => r#"{"name":"Template","value":-0.0}"#,
            }),
            kind,
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    )
}
fn limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100_000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}
fn project_capture() -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            br#"{"file_type":"project","version":"1.1","name":"Instrument","value":-0.0}"#,
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(1000),
                values: JsonValueCount::new(1000),
                pointers: JsonPointerBytes::new(100_000),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn preset_body() -> PresetCandidate {
    let mut body = fixture::preset();
    body.source_context = None;
    let PresetContent::Instrument(instrument) = &mut body.content else {
        panic!("instrument");
    };
    instrument.performance.tuning = TuningSelection::Definition {
        tuning: body.resources.tunings[0].id(),
    };
    body
}
fn preset() -> ValidatedPackage {
    ValidatedPackage::Preset(Box::new(
        preset_body()
            .validate(fixture::source_with_assets().1)
            .unwrap(),
    ))
}
fn template() -> ValidatedPackage {
    ValidatedPackage::Template(Box::new(
        fixture::template()
            .validate(fixture::source_with_assets().1)
            .unwrap(),
    ))
}
fn exact(path: &str) -> ReportAction {
    ReportAction::Exact {
        destination: ReportDestination::SnapshotField {
            field: SnapshotFieldPath::parse(path.into()).unwrap(),
        },
    }
}
#[test]
fn reports_bind_actual_package_kind_body_and_digest_without_project_source_claims() {
    let catalogue = Catalogue::builtin().unwrap();
    for (package, kind, field, label) in [
        (
            preset(),
            StandaloneSourceKind::Patch,
            "/content/instrument/name",
            "preset",
        ),
        (
            template(),
            StandaloneSourceKind::GroupTemplate,
            "/metadata/name",
            "template",
        ),
    ] {
        let mut builder =
            ReportBuilder::new_standalone(source(kind), &package, &catalogue, limits()).unwrap();
        builder
            .record(JsonPointer::root().member("name"), exact(field))
            .unwrap();
        let report = builder.finish().unwrap();
        report.verify_package(&package).unwrap();
        assert!(matches!(
            report.verify_candidate(&fixture::source()),
            Err(ReportError::CandidateMismatch)
        ));
        let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
        assert_eq!(
            json["header"]["format"],
            "pertylizer.v1_standalone_conversion_report"
        );
        assert_eq!(json["header"]["version"], 1);
        assert_eq!(json["header"]["native_kind"], label);
        assert_eq!(
            json["header"]["source_kind"],
            if label == "preset" {
                "patch"
            } else {
                "group_template"
            }
        );
        assert_eq!(json["header"]["module_profile"], "current_v1");
        let digest: String = package
            .semantic_digest()
            .unwrap()
            .bytes()
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        assert_eq!(json["header"]["native_semantic_digest"], digest);
        assert!(json["header"].get("source_version").is_none());
        assert!(json["header"].get("source_members").is_none());
        assert!(report.capture().is_none());
        assert_eq!(
            report.entries().next().unwrap().native_json().unwrap(),
            if label == "preset" {
                "\"Instrument\""
            } else {
                "\"Template\""
            }
        );
        let encoded = package.encode(FormatReadLimits::DEFAULT).unwrap();
        let restored = DecodedPackage::decode(&encoded, FormatReadLimits::DEFAULT)
            .unwrap()
            .validate(package.assets().clone())
            .unwrap();
        report.verify_package(&restored).unwrap();
    }
}
#[test]
fn wrong_source_kind_project_context_bare_patch_and_changed_candidate_refuse() {
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    assert!(matches!(
        ReportBuilder::new_standalone(
            source(StandaloneSourceKind::GroupTemplate),
            &package,
            &catalogue,
            limits()
        ),
        Err(ReportError::StandaloneTarget)
    ));
    let with_context = ValidatedPackage::Preset(Box::new(
        fixture::preset()
            .validate(fixture::source_with_assets().1)
            .unwrap(),
    ));
    assert!(matches!(
        ReportBuilder::new_standalone(
            source(StandaloneSourceKind::Patch),
            &with_context,
            &catalogue,
            limits()
        ),
        Err(ReportError::StandaloneTarget)
    ));
    let mut captured = fixture::template();
    captured.origin = synth_project_v2::standalone::TemplateOrigin::Captured {
        role: synth_project_v2::graph::DspGraphRole::Patch,
        processing_order: None,
    };
    let captured = ValidatedPackage::Template(Box::new(
        captured.validate(fixture::source_with_assets().1).unwrap(),
    ));
    assert!(matches!(
        ReportBuilder::new_standalone(
            source(StandaloneSourceKind::GroupTemplate),
            &captured,
            &catalogue,
            limits()
        ),
        Err(ReportError::StandaloneTarget)
    ));
    let mut bare = preset_body();
    let PresetContent::Instrument(instrument) = bare.content else {
        panic!("instrument");
    };
    bare.content = PresetContent::Patch(Box::new(instrument.patch));
    bare.resources.tunings.clear();
    let bare = ValidatedPackage::Preset(Box::new(
        bare.validate(fixture::source_with_assets().1).unwrap(),
    ));
    assert!(matches!(
        ReportBuilder::new_standalone(
            source(StandaloneSourceKind::Patch),
            &bare,
            &catalogue,
            limits()
        ),
        Err(ReportError::StandaloneTarget)
    ));
    let report = ReportBuilder::new_standalone(
        source(StandaloneSourceKind::Patch),
        &package,
        &catalogue,
        limits(),
    )
    .unwrap()
    .finish()
    .unwrap();
    let mut changed = preset_body();
    let PresetContent::Instrument(instrument) = &mut changed.content else {
        panic!("instrument");
    };
    instrument.name = "Changed".into();
    let changed = ValidatedPackage::Preset(Box::new(
        changed.validate(fixture::source_with_assets().1).unwrap(),
    ));
    assert!(matches!(
        report.verify_package(&changed),
        Err(ReportError::CandidateMismatch)
    ));
}
#[test]
fn package_field_quota_refusals_poison_completion() {
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    for record_limit in [true, false] {
        let mut settings = limits();
        if record_limit {
            settings.entries = ReportEntries::new(0);
        } else {
            settings.native_index_values = JsonValueCount::new(0);
        }
        let mut builder = ReportBuilder::new_standalone(
            source(StandaloneSourceKind::Patch),
            &package,
            &catalogue,
            settings,
        )
        .unwrap();
        assert!(matches!(
            builder.record(
                JsonPointer::root().member("name"),
                exact("/content/instrument/name")
            ),
            Err(ReportError::Budget)
        ));
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn actual_body_capture_and_complete_report_bytes_have_exact_boundaries() {
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    let ValidatedPackage::Preset(preset) = &package else {
        panic!("preset");
    };
    let body_bytes = serde_json::to_string(preset.body()).unwrap().len();
    let mut settings = limits();
    settings.entries = ReportEntries::new(1);
    settings.native_capture_bytes = ReportBytes::new(body_bytes);
    let emit = |settings| {
        let mut builder = ReportBuilder::new_standalone(
            source(StandaloneSourceKind::Patch),
            &package,
            &catalogue,
            settings,
        )
        .unwrap();
        builder.record(
            JsonPointer::root().member("name"),
            exact("/content/instrument/name"),
        )?;
        builder.finish()
    };
    let complete = emit(settings).unwrap().export_json().len();
    settings.encoded_bytes = ReportBytes::new(complete);
    assert_eq!(emit(settings).unwrap().export_json().len(), complete);
    let mut short = settings;
    short.encoded_bytes = ReportBytes::new(complete - 1);
    assert!(matches!(emit(short), Err(ReportError::Budget)));
    short = settings;
    short.native_capture_bytes = ReportBytes::new(body_bytes - 1);
    assert!(matches!(emit(short), Err(ReportError::Budget)));
}
#[test]
fn logical_script_values_are_available_but_structural_state_capture_is_refused() {
    use synth_project_v2::{
        graph::{GraphNode, NodeDefinition},
        script_bindings::ScriptBindingTable,
        script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
        scripts::{ScriptDefinition, ScriptDomain, ScriptParameterId},
        values::ParameterKey,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let mut body = preset_body();
    let authority = AllocationAuthority::open(body.resources.allocation.clone());
    let mut batch = authority.begin();
    let node = batch.allocate().unwrap();
    let state = batch.allocate().unwrap();
    let knobs = ScriptParameterState::empty()
        .reserve(["absent", "stored"].map(|key| ParameterKey::try_from(key.to_owned()).unwrap()))
        .unwrap()
        .with_values(vec![ScriptStoredValue {
            id: ScriptParameterId::new(1),
            value: ScriptKnobValue::try_from(-0.0).unwrap(),
        }])
        .unwrap();
    let PresetContent::Instrument(instrument) = &mut body.content else {
        panic!("instrument");
    };
    let graph = instrument.patch.graph.id;
    instrument.patch.graph.nodes.push(GraphNode {
        id: node,
        description: "Script".into(),
        definition: NodeDefinition::Script(ScriptDefinition::new(
            ScriptDomain::Control,
            "param absent = 0.25; param stored = 0.5; out1 = stored;"
                .to_owned()
                .into(),
            state,
            knobs,
            ScriptBindingTable::empty(),
        )),
    });
    body.resources.allocation = batch.candidate_snapshot(&authority).unwrap();
    let package = ValidatedPackage::Preset(Box::new(
        body.validate(fixture::source_with_assets().1).unwrap(),
    ));
    let mut builder = ReportBuilder::new_standalone(
        source(StandaloneSourceKind::Patch),
        &package,
        &catalogue,
        limits(),
    )
    .unwrap();
    builder
        .record(
            JsonPointer::root().member("value"),
            ReportAction::Exact {
                destination: ReportDestination::ScriptParameter {
                    node,
                    parameter: ScriptParameterId::new(1),
                },
            },
        )
        .unwrap();
    builder
        .record(
            JsonPointer::root().member("absent"),
            ReportAction::Normalized {
                destination: ReportDestination::ScriptParameter {
                    node,
                    parameter: ScriptParameterId::new(0),
                },
                reason: Normalization::NativeAbsence,
                policy: PolicyId::new("fixture_absent_knob".into()).unwrap(),
                evidence: None,
            },
        )
        .unwrap();
    let report = builder.finish().unwrap();
    assert_eq!(
        report
            .entries()
            .map(|entry| entry.native_json().unwrap().to_owned())
            .collect::<Vec<_>>(),
        ["-0.0", "null"]
    );
    for action in [
        exact("/content/instrument/patch/graph/nodes"),
        ReportAction::Exact {
            destination: ReportDestination::NodeField {
                graph,
                node,
                field: NativeFieldPath::parse("/script/parameter_state".into()).unwrap(),
            },
        },
    ] {
        let mut builder = ReportBuilder::new_standalone(
            source(StandaloneSourceKind::Patch),
            &package,
            &catalogue,
            limits(),
        )
        .unwrap();
        assert!(matches!(
            builder.record(JsonPointer::root().member("name"), action),
            Err(ReportError::Field)
        ));
        assert!(matches!(builder.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn a_project_resource_capture_cannot_certify_standalone_assets() {
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    let capture = Arc::new(
        SourceCapture::plain(
            br#"{"file_type":"project","version":"1.1"}"#,
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(1000),
                values: JsonValueCount::new(1000),
                pointers: JsonPointerBytes::new(100_000),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    );
    assert!(matches!(
        ReportBuilder::new_standalone(capture.primary().clone(), &package, &catalogue, limits()),
        Err(ReportError::StandaloneTarget)
    ));
    let ValidatedPackage::Preset(preset) = &package else {
        panic!("preset");
    };
    let mappings =
        SampleMappings::new(capture, preset.body().resources.allocation.namespace(), []).unwrap();
    let mut builder = ReportBuilder::new_standalone(
        source(StandaloneSourceKind::Patch),
        &package,
        &catalogue,
        limits(),
    )
    .unwrap();
    assert!(matches!(
        builder.bind_sample_mappings(mappings),
        Err(ReportError::StandaloneCaptureRequired)
    ));
    assert!(matches!(builder.finish(), Err(ReportError::Failed)));
}

#[test]
fn standalone_json_presence_rules_match_project_v5_including_repairs_and_absences() {
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    let native = fixture::source();
    for reason in [
        Normalization::SourceRepair,
        Normalization::SourceDefault,
        Normalization::NativeDefault,
        Normalization::NativeAbsence,
    ] {
        for (path, admitted) in [
            ("/color", true),
            ("/missing/color", false),
            ("/name/child", false),
        ] {
            let action = |field| ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(field).unwrap(),
                },
                reason,
                policy: PolicyId::new("fixture_presence".into()).unwrap(),
                evidence: None,
            };
            let mut standalone = ReportBuilder::new_standalone(
                source(StandaloneSourceKind::Patch),
                &package,
                &catalogue,
                limits(),
            )
            .unwrap();
            let mut project =
                ReportBuilder::new_v5(project_capture(), &native, &catalogue, limits()).unwrap();
            let path = JsonPointer::parse(path.into()).unwrap();
            let left = standalone.record(path.clone(), action("/content/instrument/color".into()));
            let right = project.record(path, action("/instruments/0/color".into()));
            assert_eq!(left.is_ok(), admitted);
            assert_eq!(right.is_ok(), admitted);
            if admitted {
                assert_eq!(
                    standalone
                        .finish()
                        .unwrap()
                        .entries()
                        .next()
                        .unwrap()
                        .native_json(),
                    Some("null")
                );
                assert_eq!(
                    project
                        .finish()
                        .unwrap()
                        .entries()
                        .next()
                        .unwrap()
                        .native_json(),
                    Some("null")
                );
            } else {
                assert!(matches!(left, Err(ReportError::Source)));
                assert!(matches!(right, Err(ReportError::Source)));
                assert!(matches!(standalone.finish(), Err(ReportError::Failed)));
                assert!(matches!(project.finish(), Err(ReportError::Failed)));
            }
        }
    }
    for reason in [Omission::SourceIgnored, Omission::SourceShadowed] {
        for (path, admitted) in [("/name", true), ("/color", false)] {
            let mut standalone = ReportBuilder::new_standalone(
                source(StandaloneSourceKind::Patch),
                &package,
                &catalogue,
                limits(),
            )
            .unwrap();
            let mut project =
                ReportBuilder::new_v5(project_capture(), &native, &catalogue, limits()).unwrap();
            assert_eq!(
                project
                    .record(
                        JsonPointer::parse(path.into()).unwrap(),
                        ReportAction::Omitted { reason }
                    )
                    .is_ok(),
                admitted
            );
            assert_eq!(project.finish().is_ok(), admitted);
            assert_eq!(
                standalone
                    .record(
                        JsonPointer::parse(path.into()).unwrap(),
                        ReportAction::Omitted { reason }
                    )
                    .is_ok(),
                admitted
            );
            assert_eq!(standalone.finish().is_ok(), admitted);
        }
    }
}

#[test]
fn repeated_unqualified_rows_match_v5_source_binding_and_idempotence() {
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    let native = fixture::source();
    let mut settings = limits();
    settings.entries = ReportEntries::new(1);
    let action = || ReportAction::Unqualified {
        owner: ReportOwner::Document,
        capability: CapabilityId::new("fixture_unqualified".into()).unwrap(),
    };
    for (path, admitted) in [("/name", true), ("/value", false)] {
        let mut standalone = ReportBuilder::new_standalone(
            source(StandaloneSourceKind::Patch),
            &package,
            &catalogue,
            settings,
        )
        .unwrap();
        let mut project =
            ReportBuilder::new_v5(project_capture(), &native, &catalogue, settings).unwrap();
        for report in [&mut standalone, &mut project] {
            report
                .record(JsonPointer::root().member("name"), action())
                .unwrap();
            let result = report.record(JsonPointer::parse(path.into()).unwrap(), action());
            assert_eq!(result.is_ok(), admitted);
            if !admitted {
                assert!(matches!(result, Err(ReportError::Source)));
            }
        }
        if admitted {
            assert_eq!(standalone.finish().unwrap().entries().count(), 1);
            assert_eq!(project.finish().unwrap().entries().count(), 1);
        } else {
            assert!(matches!(standalone.finish(), Err(ReportError::Failed)));
            assert!(matches!(project.finish(), Err(ReportError::Failed)));
        }
    }
}

#[test]
fn shared_graph_trace_emits_against_real_instrument_package_paths() {
    use synth_v1_import::authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let text = serde_json::json!({"modules":[{"id":"amp-1","type":synth_core::params::ModuleType::Amplifier,"description":"Direct amp","position":{"x":1.25,"y":-2.5},"params":{"level":0.375}}],"connections":[]}).to_string();
    let source = Arc::new(
        SourceDocument::decode_standalone(
            Arc::from(text),
            StandaloneSourceKind::Patch,
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    );
    for (swapped, foreign_source) in [(false, false), (true, false), (false, true)] {
        let mut body = preset_body();
        let authority = AllocationAuthority::open(body.resources.allocation.clone());
        let mut batch = authority.begin();
        let targets =
            InstrumentGraphTargets::new(batch.allocate().unwrap(), batch.allocate().unwrap())
                .unwrap();
        let conversion = convert_graph_parts(
            source.clone(),
            JsonPointer::root(),
            targets,
            &catalogue,
            batch,
            GraphSourceLimits {
                modules: SavedModuleCount::new(10),
                connections: LegacyConnectionCount::new(10),
            },
        )
        .unwrap();
        let GraphConversionOutcome::Retained { parts, trace } = conversion.outcome else {
            panic!("retained");
        };
        let PresetContent::Instrument(instrument) = &mut body.content else {
            panic!("instrument");
        };
        instrument.patch.graph = parts.voice;
        instrument.channel.insert_order = parts.effects.nodes.iter().map(|node| node.id).collect();
        instrument.channel.inserts = parts.effects;
        if swapped {
            std::mem::swap(
                &mut instrument.patch.graph.id,
                &mut instrument.channel.inserts.id,
            );
        }
        body.layouts[0].scope = EditorLayoutScope::Instrument {
            instrument: instrument.id,
        };
        body.layouts[0].nodes = parts.positions;
        body.resources.sampling = SamplingData::new(vec![], vec![]).unwrap();
        body.resources.allocation = conversion
            .allocation
            .candidate_snapshot(&authority)
            .unwrap();
        let package =
            ValidatedPackage::Preset(Box::new(body.validate(CanonicalAssets::default()).unwrap()));
        let report_source = if foreign_source {
            Arc::new(
                SourceDocument::decode_standalone(
                    Arc::from(source.text()),
                    StandaloneSourceKind::Patch,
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
        let mut builder =
            ReportBuilder::new_standalone(report_source, &package, &catalogue, limits()).unwrap();
        if swapped || foreign_source {
            let failure = trace.emit_report(&mut builder);
            if swapped {
                assert!(matches!(failure, Err(ReportError::Destination)));
            } else {
                assert!(matches!(failure, Err(ReportError::Source)));
            }
            assert!(matches!(builder.finish(), Err(ReportError::Failed)));
            continue;
        }
        trace.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        report.verify_package(&package).unwrap();
        let paths: Vec<_> = report
            .entries()
            .filter_map(|entry| match entry.action() {
                ReportAction::Exact {
                    destination: ReportDestination::SnapshotField { field },
                } => Some(field.as_str().to_owned()),
                _ => None,
            })
            .collect();
        assert!(
            paths
                .iter()
                .any(|path| path.starts_with("/content/instrument/patch/graph/nodes/")),
            "{paths:?}"
        );
        assert!(
            paths
                .iter()
                .any(|path| path.starts_with("/layouts/0/nodes/")),
            "{paths:?}"
        );
        assert!(paths.iter().all(|path| !path.starts_with("/instruments/")));
    }
}

fn metadata_limits() -> synth_v1_import::conversion::project::PatchMetadataLimits {
    use synth_v1_import::{
        authoring::saved_metadata::SavedMetadataTagCount, conversion::project::*,
    };
    PatchMetadataLimits {
        fields: SourceRecordFieldCount::new(50),
        tags: SavedMetadataTagCount::new(10),
    }
}
fn metadata_source(text: &str, kind: StandaloneSourceKind) -> Arc<SourceDocument> {
    Arc::new(
        SourceDocument::decode_standalone(
            Arc::from(text),
            kind,
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(1000),
                pointer_bytes: JsonPointerBytes::new(100_000),
            },
        )
        .unwrap(),
    )
}
#[test]
fn standalone_metadata_transfers_repairs_and_reports_actual_preset_fields() {
    use synth_v1_import::conversion::project::convert_standalone_patch_metadata;
    let source = metadata_source(
        r##"{"name":"Native preset","version":"custom","description":23,"notes":"notes","author":{"name":"Author","extra":true},"color":" #12aBcD80 ","tags":["one",false,"one"]}"##,
        StandaloneSourceKind::Patch,
    );
    let converted = convert_standalone_patch_metadata(source.clone(), metadata_limits()).unwrap();
    assert_eq!(converted.metadata().name, "Native preset");
    assert_eq!(converted.metadata().version, "custom");
    assert_eq!(converted.metadata().description, None);
    assert_eq!(converted.metadata().tags, ["one", "one"]);
    assert_eq!(
        converted.metadata().color,
        Some(synth_project_v2::values::ProjectColor::new([
            0x12, 0xab, 0xcd, 0x80
        ]))
    );
    let mut body = preset_body();
    let PresetContent::Instrument(instrument) = &mut body.content else {
        panic!("instrument");
    };
    instrument.patch.metadata = converted.metadata().clone();
    let package = ValidatedPackage::Preset(Box::new(
        body.validate(fixture::source_with_assets().1).unwrap(),
    ));
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_package(&package).unwrap();
    let tag = report
        .entries()
        .find(|entry| entry.path().as_str() == "/tags/2")
        .unwrap();
    assert!(
        matches!(tag.action(), ReportAction::Exact { destination: ReportDestination::SnapshotField { field } } if field.as_str() == "/content/instrument/patch/metadata/tags/1")
    );
    assert_eq!(tag.original(), Some("\"one\""));
    assert_eq!(tag.native_json(), Some("\"one\""));
    for (path, reason, native) in [
        ("/description", Normalization::NativeAbsence, "null"),
        ("/color", Normalization::SourceType, "[18,171,205,128]"),
    ] {
        let entry = report
            .entries()
            .find(|entry| entry.path().as_str() == path)
            .unwrap();
        assert!(
            matches!(entry.action(), ReportAction::Normalized { reason: actual, .. } if *actual == reason)
        );
        assert_eq!(entry.native_json(), Some(native));
    }
    for (path, reason) in [
        ("/tags/1", Omission::InvalidValue),
        ("/author/extra", Omission::UnknownField),
    ] {
        let entry = report
            .entries()
            .find(|entry| entry.path().as_str() == path)
            .unwrap();
        assert!(matches!(
            (entry.action(), reason),
            (
                ReportAction::Omitted {
                    reason: Omission::InvalidValue
                },
                Omission::InvalidValue
            ) | (
                ReportAction::Omitted {
                    reason: Omission::UnknownField
                },
                Omission::UnknownField
            )
        ));
    }
}
#[test]
fn standalone_metadata_rejects_wrong_roots_tag_overflow_and_mismatched_results() {
    use synth_v1_import::conversion::project::{
        PatchMetadataError, convert_standalone_patch_metadata,
    };
    assert!(matches!(
        convert_standalone_patch_metadata(
            source(StandaloneSourceKind::GroupTemplate),
            metadata_limits()
        ),
        Err(PatchMetadataError::StandalonePatchRequired)
    ));
    let patch = metadata_source(r#"{"tags":["one","two"]}"#, StandaloneSourceKind::Patch);
    let mut limited = metadata_limits();
    limited.tags = synth_v1_import::authoring::saved_metadata::SavedMetadataTagCount::new(1);
    assert!(matches!(
        convert_standalone_patch_metadata(patch, limited),
        Err(PatchMetadataError::TagLimit)
    ));
    let missing = metadata_source("{}", StandaloneSourceKind::Patch);
    let converted = convert_standalone_patch_metadata(missing.clone(), metadata_limits()).unwrap();
    let mut body = preset_body();
    let PresetContent::Instrument(instrument) = &mut body.content else {
        panic!("instrument");
    };
    instrument.patch.metadata = converted.metadata().clone();
    let package = ValidatedPackage::Preset(Box::new(
        body.validate(fixture::source_with_assets().1).unwrap(),
    ));
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_standalone(missing, &package, &catalogue, limits()).unwrap();
    converted.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    for field in [
        "name",
        "version",
        "description",
        "notes",
        "author",
        "color",
        "tags",
    ] {
        let path = format!("/{field}");
        let entry = report
            .entries()
            .find(|entry| entry.path().as_str() == path)
            .unwrap();
        let expected = if field == "name" {
            Normalization::NativeDefault
        } else {
            Normalization::SourceDefault
        };
        assert!(
            matches!(entry.action(), ReportAction::Normalized { reason, .. } if *reason == expected)
        );
        assert_eq!(entry.original(), None);
    }
    let fields = metadata_source(
        r#"{"name":"one","version":"two"}"#,
        StandaloneSourceKind::Patch,
    );
    let mut limited = metadata_limits();
    limited.fields = synth_v1_import::conversion::project::SourceRecordFieldCount::new(1);
    assert!(matches!(
        convert_standalone_patch_metadata(fields, limited),
        Err(PatchMetadataError::Record(
            synth_v1_import::conversion::project::SourceRecordError::Limit
        ))
    ));
    let catalogue = Catalogue::builtin().unwrap();
    let package = preset();
    for foreign_source in [false, true] {
        let original = source(StandaloneSourceKind::Patch);
        let converted =
            convert_standalone_patch_metadata(original.clone(), metadata_limits()).unwrap();
        let bound = if foreign_source {
            source(StandaloneSourceKind::Patch)
        } else {
            original
        };
        let mut builder =
            ReportBuilder::new_standalone(bound, &package, &catalogue, limits()).unwrap();
        let error = converted.emit_report(&mut builder).unwrap_err();
        assert!(matches!(
            (foreign_source, error),
            (true, ReportError::Source) | (false, ReportError::Destination)
        ));
        assert!(builder.finish().is_err());
    }
}

fn standalone_settings_parts(
    settings: &str,
) -> (
    Arc<SourceDocument>,
    synth_v1_import::conversion::graph_parts::GraphParts,
    synth_project_v2::authoring::AllocationBatch,
    AllocationAuthority,
    PresetCandidate,
) {
    use synth_v1_import::authoring::{
        copy::legacy_modules::connections::LegacyConnectionCount, saved_modules::SavedModuleCount,
    };
    let text = format!(
        r#"{{"modules":[{{"id":"chr-3","type":"chorus","parameters":{{}},"position":{{"x":0,"y":0}}}},{{"id":"chr-1","type":"chorus","parameters":{{}},"position":{{"x":0,"y":0}}}},{{"id":"chr-2","type":"chorus","parameters":{{}},"position":{{"x":0,"y":0}}}},{{"id":"osc-1","type":"oscillator","parameters":{{}},"position":{{"x":0,"y":0}}}},{{"id":"amp-1","type":"amplifier","parameters":{{}},"position":{{"x":0,"y":0}}}}],"connections":[{{"from":["osc-1","out"],"to":["amp-1","in"]}}]{settings}}}"#
    );
    let source = metadata_source(&text, StandaloneSourceKind::Patch);
    let body = preset_body();
    let authority = AllocationAuthority::open(body.resources.allocation.clone());
    let mut batch = authority.begin();
    let targets =
        InstrumentGraphTargets::new(batch.allocate().unwrap(), batch.allocate().unwrap()).unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let conversion = convert_graph_parts(
        source.clone(),
        JsonPointer::root(),
        targets,
        &catalogue,
        batch,
        GraphSourceLimits {
            modules: SavedModuleCount::new(10),
            connections: LegacyConnectionCount::new(10),
        },
    )
    .unwrap();
    let GraphConversionOutcome::Retained { parts, .. } = conversion.outcome else {
        panic!("retained");
    };
    assert_eq!(parts.effects.nodes.len(), 3);
    assert_eq!(parts.voice.nodes.len(), 2);
    (source, *parts, conversion.allocation, authority, body)
}
fn standalone_settings_limits() -> synth_v1_import::conversion::project::PatchSettingsLimits {
    use synth_v1_import::{
        authoring::copy::legacy_modules::effects::LegacyEffectOrderCount, conversion::project::*,
    };
    PatchSettingsLimits {
        fields: SourceRecordFieldCount::new(50),
        order: LegacyEffectOrderCount::new(10),
    }
}
fn settings_package(
    mut body: PresetCandidate,
    parts: synth_v1_import::conversion::graph_parts::GraphParts,
    allocation: synth_project_v2::authoring::AllocationBatch,
    authority: &AllocationAuthority,
    settings: &synth_v1_import::conversion::project::ConvertedStandalonePatchSettings,
) -> ValidatedPackage {
    let PresetContent::Instrument(instrument) = &mut body.content else {
        panic!("instrument");
    };
    instrument.patch.graph = parts.voice;
    instrument.channel.inserts = parts.effects;
    settings.apply_to(instrument).unwrap();
    body.layouts[0].scope = EditorLayoutScope::Instrument {
        instrument: instrument.id,
    };
    body.layouts[0].nodes = parts.positions;
    body.resources.sampling = SamplingData::new(vec![], vec![]).unwrap();
    body.resources.allocation = allocation.candidate_snapshot(authority).unwrap();
    ValidatedPackage::Preset(Box::new(body.validate(CanonicalAssets::default()).unwrap()))
}
#[test]
fn standalone_settings_preserve_source_order_and_ignore_global_snapshots() {
    use synth_v1_import::conversion::{
        graph_parts::ModuleResolution, project::prepare_standalone_patch_settings,
    };
    let (source, mut parts, allocation, authority, body) = standalone_settings_parts(
        r#", "settings":{"octave_offset":-7,"master_volume":0.2,"bpm":132.0,"glide_time":0.3,"canvas_size":{"width":30,"height":40},"extra":true,"effect_chain_order":["chr-2","osc-1","chr-2","chr-99",null]}"#,
    );
    let expected: Vec<_> = ["chr-2", "chr-3", "chr-1"]
        .into_iter()
        .map(|key| {
            let ModuleResolution::Retained(binding) = parts
                .bindings
                .resolve(&source, &JsonPointer::root(), key)
                .unwrap()
            else {
                panic!("retained");
            };
            binding.node()
        })
        .collect();
    parts.effects.nodes.reverse();
    let settings = prepare_standalone_patch_settings(source.clone(), standalone_settings_limits())
        .unwrap()
        .bind_graph(&parts)
        .unwrap();
    assert_eq!(settings.insert_order(), expected);
    assert_eq!(settings.preview_octave().as_i32(), -7);
    let package = settings_package(body, parts, allocation, &authority, &settings);
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
    settings.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_package(&package).unwrap();
    for (key, original) in [
        ("master_volume", "0.2"),
        ("bpm", "132.0"),
        ("glide_time", "0.3"),
        ("canvas_size", "{\"width\":30,\"height\":40}"),
    ] {
        let path = format!("/settings/{key}");
        let entry = report
            .entries()
            .find(|row| row.path().as_str() == path)
            .unwrap();
        assert!(matches!(
            entry.action(),
            ReportAction::Omitted {
                reason: Omission::SourceIgnored
            }
        ));
        assert_eq!(entry.original(), Some(original));
    }
    let preview = report
        .entries()
        .find(|row| row.path().as_str() == "/settings/octave_offset")
        .unwrap();
    assert!(
        matches!(preview.action(), ReportAction::Exact { destination: ReportDestination::SnapshotField { field } } if field.as_str() == "/content/instrument/performance/preview_octave")
    );
    assert_eq!(preview.native_json(), Some("-7"));
    for (index, expected) in [
        (1, Omission::InvalidTopology),
        (2, Omission::SourceIgnored),
        (3, Omission::InvalidIdentity),
        (4, Omission::InvalidValue),
    ] {
        let path = format!("/settings/effect_chain_order/{index}");
        let row = report
            .entries()
            .find(|row| row.path().as_str() == path)
            .unwrap();
        assert!(matches!(
            (row.action(), expected),
            (
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                },
                Omission::InvalidTopology
            ) | (
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored
                },
                Omission::SourceIgnored
            ) | (
                ReportAction::Omitted {
                    reason: Omission::InvalidIdentity
                },
                Omission::InvalidIdentity
            ) | (
                ReportAction::Omitted {
                    reason: Omission::InvalidValue
                },
                Omission::InvalidValue
            )
        ));
    }
    let order = report
        .entries()
        .find(|row| row.path().as_str() == "/settings/effect_chain_order")
        .unwrap();
    assert!(matches!(
        order.action(),
        ReportAction::Normalized {
            reason: Normalization::SourceSetter,
            ..
        }
    ));
    let extra = report
        .entries()
        .find(|row| row.path().as_str() == "/settings/extra")
        .unwrap();
    assert!(matches!(
        extra.action(),
        ReportAction::Omitted {
            reason: Omission::UnknownField
        }
    ));
    let first = report
        .entries()
        .find(|row| row.path().as_str() == "/settings/effect_chain_order/0")
        .unwrap();
    assert!(
        matches!(first.action(), ReportAction::Exact { destination: ReportDestination::SnapshotField { field } } if field.as_str() == "/content/instrument/channel/insert_order/0")
    );
    assert!(
        report
            .export_json()
            .contains("v1_standalone_tempo_not_materialized")
    );
    assert!(
        report
            .export_json()
            .contains("v1_standalone_patch_settings_and_order_v1")
    );
    assert!(
        !report
            .export_json()
            .contains("v1_embedded_patch_settings_and_order_v1")
    );
}
#[test]
fn standalone_settings_defaults_limits_and_foreign_sources_are_explicit() {
    use synth_v1_import::conversion::project::{
        PatchSettingsError, prepare_standalone_patch_settings,
    };
    for (settings, expected) in [
        ("", Normalization::SourceDefault),
        (r#", "settings":{}"#, Normalization::SourceDefault),
        (r#", "settings":null"#, Normalization::NativeDefault),
        (
            r#", "settings":{"octave_offset":"bad","effect_chain_order":true}"#,
            Normalization::NativeDefault,
        ),
    ] {
        let (source, parts, allocation, authority, body) = standalone_settings_parts(settings);
        let converted =
            prepare_standalone_patch_settings(source.clone(), standalone_settings_limits())
                .unwrap()
                .bind_graph(&parts)
                .unwrap();
        assert_eq!(converted.preview_octave().as_i32(), 0);
        let package = settings_package(body, parts, allocation, &authority, &converted);
        let catalogue = Catalogue::builtin().unwrap();
        let mut builder =
            ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
        converted.emit_report(&mut builder).unwrap();
        let report = builder.finish().unwrap();
        assert_eq!(
            report.entries().count(),
            if settings.is_empty() { 4 } else { 3 }
        );
        for row in report
            .entries()
            .filter(|row| matches!(row.action(), ReportAction::Unqualified { .. }))
        {
            assert_eq!(row.path().as_str(), "");
            assert!(
                matches!(row.action(), ReportAction::Unqualified { owner: ReportOwner::Document, capability } if capability.as_str() == "v1_standalone_tempo_not_materialized" || (settings.is_empty() && capability.as_str() == "v1_standalone_missing_settings_default_120_bpm_not_materialized"))
            );
        }
        for row in report
            .entries()
            .filter(|row| !matches!(row.action(), ReportAction::Unqualified { .. }))
        {
            assert!(
                matches!(row.action(), ReportAction::Normalized { reason, .. } if *reason == expected)
            );
        }
    }
    let (source, parts, ..) =
        standalone_settings_parts(r#", "settings":{"effect_chain_order":["chr-1","chr-2"]}"#);
    let mut limited = standalone_settings_limits();
    limited.order =
        synth_v1_import::authoring::copy::legacy_modules::effects::LegacyEffectOrderCount::new(1);
    assert!(matches!(
        prepare_standalone_patch_settings(source.clone(), limited),
        Err(PatchSettingsError::OrderLimit)
    ));
    let foreign = metadata_source(source.text(), StandaloneSourceKind::Patch);
    assert!(matches!(
        prepare_standalone_patch_settings(foreign, standalone_settings_limits())
            .unwrap()
            .bind_graph(&parts),
        Err(PatchSettingsError::Context)
    ));
    assert!(matches!(
        prepare_standalone_patch_settings(
            metadata_source("{}", StandaloneSourceKind::GroupTemplate),
            standalone_settings_limits()
        ),
        Err(PatchSettingsError::StandalonePatchRequired)
    ));
}

#[test]
fn standalone_outputs_project_source_selection_into_actual_preset_graph() {
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount,
            saved_modules::SavedModuleCount,
        },
        conversion::project::{
            bind_standalone_outputs, output_source::analyze_source_voice_outputs,
            prepare_standalone_patch_settings,
        },
    };
    let catalogue = Catalogue::builtin().unwrap();
    let (source, mut parts, allocation, authority, mut body) = standalone_settings_parts("");
    let outputs = bind_standalone_outputs(
        analyze_source_voice_outputs(
            source.clone(),
            JsonPointer::root(),
            GraphSourceLimits {
                modules: SavedModuleCount::new(10),
                connections: LegacyConnectionCount::new(10),
            },
        )
        .unwrap(),
        &catalogue,
        &parts,
    )
    .unwrap();
    let selected = outputs.mono().endpoint().unwrap();
    let synth_v1_import::conversion::graph_parts::ModuleResolution::Retained(binding) = parts
        .bindings
        .resolve(&source, &JsonPointer::root(), "amp-1")
        .unwrap()
    else {
        panic!("amplifier");
    };
    assert_eq!(selected.node, binding.node());
    assert_eq!(selected.port.as_str(), "out");
    let settings = prepare_standalone_patch_settings(source.clone(), standalone_settings_limits())
        .unwrap()
        .bind_graph(&parts)
        .unwrap();
    let PresetContent::Instrument(instrument) = &mut body.content else {
        panic!("instrument");
    };
    instrument.patch.graph = parts.voice.clone();
    instrument.channel.inserts = parts.effects.clone();
    outputs.apply_to(instrument).unwrap();
    assert_eq!(instrument.patch.graph.output.as_ref(), Some(selected));
    let mut foreign_graphs = instrument.clone();
    std::mem::swap(
        &mut foreign_graphs.patch.graph.id,
        &mut foreign_graphs.channel.inserts.id,
    );
    assert!(outputs.apply_to(&mut foreign_graphs).is_err());
    assert!(settings.apply_to(&mut foreign_graphs).is_err());
    let mut changed = instrument.clone();
    changed.patch.graph.nodes.clear();
    assert!(outputs.apply_to(&mut changed).is_err());
    parts.voice = instrument.patch.graph.clone();
    let package = settings_package(body, parts, allocation, &authority, &settings);
    let mut builder =
        ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
    outputs.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    report.verify_package(&package).unwrap();
    let projection = report
        .entries()
        .find(|row| matches!(row.action(), ReportAction::Normalized { .. }))
        .unwrap();
    assert!(
        matches!(projection.action(), ReportAction::Normalized { destination: ReportDestination::SnapshotField { field }, reason: Normalization::SourceSetter, .. } if field.as_str() == "/content/instrument/patch/graph/output")
    );
    assert_eq!(
        projection.native_json(),
        Some(serde_json::to_string(selected).unwrap().as_str())
    );
    assert!(
        report
            .export_json()
            .contains("v1_standalone_patch_loader_admission_unchecked")
    );
    assert!(
        !report
            .export_json()
            .contains("v1_project_file_admission_unchecked")
    );
}
#[test]
fn standalone_output_receipts_reject_foreign_sources_and_changed_destinations() {
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount,
            saved_modules::SavedModuleCount,
        },
        conversion::project::{
            bind_standalone_outputs, output_source::analyze_source_voice_outputs,
            prepare_standalone_patch_settings,
        },
    };
    let catalogue = Catalogue::builtin().unwrap();
    let (source, parts, allocation, authority, body) = standalone_settings_parts("");
    let graph_limits = GraphSourceLimits {
        modules: SavedModuleCount::new(10),
        connections: LegacyConnectionCount::new(10),
    };
    let foreign = metadata_source(source.text(), StandaloneSourceKind::Patch);
    assert!(
        bind_standalone_outputs(
            analyze_source_voice_outputs(foreign, JsonPointer::root(), graph_limits).unwrap(),
            &catalogue,
            &parts
        )
        .is_err()
    );
    let outputs = bind_standalone_outputs(
        analyze_source_voice_outputs(source.clone(), JsonPointer::root(), graph_limits).unwrap(),
        &catalogue,
        &parts,
    )
    .unwrap();
    let settings = prepare_standalone_patch_settings(source.clone(), standalone_settings_limits())
        .unwrap()
        .bind_graph(&parts)
        .unwrap();
    let package = settings_package(body, parts, allocation, &authority, &settings);
    let mut builder =
        ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
    assert!(matches!(
        outputs.emit_report(&mut builder),
        Err(ReportError::Destination)
    ));
    assert!(builder.finish().is_err());
}

fn preset_creation() -> synth_v1_import::conversion::standalone::StandalonePresetCreation {
    let body = preset_body();
    let PresetContent::Instrument(instrument) = body.content else {
        panic!("instrument");
    };
    let mut performance = instrument.performance;
    performance.tuning = TuningSelection::ProjectDefault {};
    synth_v1_import::conversion::standalone::StandalonePresetCreation {
        description: "Explicit caller description".into(),
        category: instrument.category,
        color: instrument.color,
        performance,
        mix: instrument.channel.mix,
        trim: instrument.trim,
        output_trim: instrument.patch.output_trim,
    }
}
fn standalone_preset_limits() -> synth_v1_import::conversion::standalone::StandalonePresetLimits {
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::{
                connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
            },
            saved_modules::SavedModuleCount,
        },
        conversion::{project::*, standalone::StandalonePresetLimits},
    };
    StandalonePresetLimits {
        fields: SourceRecordFieldCount::new(100),
        tags: synth_v1_import::authoring::saved_metadata::SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
        effect_order: LegacyEffectOrderCount::new(100),
        groups: ProjectGroupLimits {
            fields: SourceRecordFieldCount::new(100),
            groups: ProjectGroupCount::new(100),
            members: ProjectGroupMemberCount::new(100),
            ports: ProjectExposedPortCount::new(100),
        },
        report: limits(),
    }
}
#[test]
fn standalone_preset_constructor_retains_groups_settings_and_canonical_package() {
    use synth_v1_import::conversion::standalone::convert_standalone_preset;
    let catalogue = Catalogue::builtin().unwrap();
    let source = standalone_settings_parts(r##", "name":"Standalone source","version":"authored","extra":{"value":17},"groups":[{"id":0,"name":"Source group","color":"#12345678","members":["amp-1","chr-2"],"collapsed":true,"position":[2,-3],"exposed_inputs":[],"exposed_outputs":[{"label":"Output","module_id":"amp-1","port":"out"}]}],"settings":{"octave_offset":-2,"master_volume":0.2,"glide_time":3,"bpm":132,"effect_chain_order":["chr-2"]}"##).0;
    let converted = convert_standalone_preset(
        source.clone(),
        synth_project_v2::identity::ProjectNamespace::from_bytes([71; 16]),
        preset_creation(),
        &catalogue,
        standalone_preset_limits(),
    )
    .unwrap();
    let ValidatedPackage::Preset(preset) = &converted.package else {
        panic!("preset");
    };
    assert_eq!(preset.body().source_context, None);
    let PresetContent::Instrument(instrument) = &preset.body().content else {
        panic!("instrument");
    };
    assert_eq!(instrument.name, "Standalone source");
    assert_eq!(instrument.patch.metadata.version, "authored");
    assert_eq!(instrument.description, "Explicit caller description");
    assert_eq!(instrument.performance.preview_octave.as_i32(), -2);
    assert_eq!(instrument.performance.glide_override, None);
    assert_eq!(instrument.trim, preset_creation().trim);
    assert!(instrument.patch.graph.output.is_some());
    assert_eq!(instrument.channel.insert_order.len(), 3);
    assert_eq!(preset.body().layouts[0].groups.len(), 1);
    let group = &preset.body().layouts[0].groups[0];
    assert_eq!(group.name, "Source group");
    assert_eq!(group.members.len(), 2);
    assert_eq!(group.outputs.len(), 1);
    assert!(group.collapsed);
    assert_eq!(group.color.unwrap().as_rgba(), [0x12, 0x34, 0x56, 0x78]);
    assert!(
        converted
            .report
            .entries()
            .any(|row| row.path().as_str() == "/extra"
                && matches!(
                    row.action(),
                    ReportAction::Omitted {
                        reason: Omission::UnknownField
                    }
                ))
    );
    let encoded = converted.package.encode(FormatReadLimits::DEFAULT).unwrap();
    let restored = DecodedPackage::decode(&encoded, FormatReadLimits::DEFAULT)
        .unwrap()
        .validate(CanonicalAssets::default())
        .unwrap();
    assert_eq!(encoded, restored.encode(FormatReadLimits::DEFAULT).unwrap());
    assert_eq!(
        converted.package.semantic_digest().unwrap(),
        restored.semantic_digest().unwrap()
    );
    converted.report.verify_package(&restored).unwrap();
    assert!(!converted.report.export_json().contains("/instruments/0"));
}
#[test]
fn standalone_preset_namespace_determinism_and_named_refusals() {
    use synth_project_v2::identity::ProjectNamespace;
    use synth_v1_import::conversion::standalone::{
        StandalonePresetError, convert_standalone_preset,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let source = standalone_settings_parts("").0;
    let namespace = ProjectNamespace::from_bytes([73; 16]);
    let first = convert_standalone_preset(
        source.clone(),
        namespace,
        preset_creation(),
        &catalogue,
        standalone_preset_limits(),
    )
    .unwrap();
    let again = convert_standalone_preset(
        source.clone(),
        namespace,
        preset_creation(),
        &catalogue,
        standalone_preset_limits(),
    )
    .unwrap();
    assert_eq!(
        first.package.encode(FormatReadLimits::DEFAULT).unwrap(),
        again.package.encode(FormatReadLimits::DEFAULT).unwrap()
    );
    assert_eq!(first.report.export_json(), again.report.export_json());
    let different = convert_standalone_preset(
        source.clone(),
        ProjectNamespace::from_bytes([74; 16]),
        preset_creation(),
        &catalogue,
        standalone_preset_limits(),
    )
    .unwrap();
    assert_ne!(
        first.package.semantic_digest().unwrap(),
        different.package.semantic_digest().unwrap()
    );
    let wrong = metadata_source("{}", StandaloneSourceKind::GroupTemplate);
    assert!(matches!(
        convert_standalone_preset(
            wrong,
            namespace,
            preset_creation(),
            &catalogue,
            standalone_preset_limits()
        ),
        Err(StandalonePresetError::Source)
    ));
    let invalid = metadata_source("{}", StandaloneSourceKind::Patch);
    assert!(matches!(
        convert_standalone_preset(
            invalid,
            namespace,
            preset_creation(),
            &catalogue,
            standalone_preset_limits()
        ),
        Err(StandalonePresetError::Topology)
    ));
    let sampler = metadata_source(
        r#"{"modules":[{"id":"sam-1","type":"sampler","position":[0,0],"params":{}}],"connections":[]}"#,
        StandaloneSourceKind::Patch,
    );
    assert!(matches!(
        convert_standalone_preset(
            sampler,
            namespace,
            preset_creation(),
            &catalogue,
            standalone_preset_limits()
        ),
        Err(StandalonePresetError::MissingSamplerResources)
    ));
    let mut external = preset_creation();
    external.performance.tuning = TuningSelection::Definition {
        tuning: preset_body().resources.tunings[0].id(),
    };
    assert!(matches!(
        convert_standalone_preset(
            source.clone(),
            namespace,
            external,
            &catalogue,
            standalone_preset_limits()
        ),
        Err(StandalonePresetError::CreationReferences)
    ));
    let mut external = preset_creation();
    let PresetContent::Instrument(owner) = preset_body().content else {
        panic!("instrument");
    };
    external.performance.sidechain = Some(synth_project_v2::document::AudioTap {
        owner: synth_project_v2::document::AudioTapOwner::Channel(owner.channel.id),
        position: synth_project_v2::document::TapPosition::PostEffects,
    });
    assert!(matches!(
        convert_standalone_preset(
            source.clone(),
            namespace,
            external,
            &catalogue,
            standalone_preset_limits()
        ),
        Err(StandalonePresetError::CreationReferences)
    ));
    let empty = metadata_source(
        r#"{"modules": [ ], "connections": []}"#,
        StandaloneSourceKind::Patch,
    );
    let empty_result = convert_standalone_preset(
        empty,
        namespace,
        preset_creation(),
        &catalogue,
        standalone_preset_limits(),
    )
    .unwrap();
    for pool in ["/modules", "/connections"] {
        let rows: Vec<_> = empty_result
            .report
            .entries()
            .filter(|row| row.path().as_str() == pool)
            .collect();
        assert_eq!(rows.len(), 2);
        assert!(
            rows.iter()
                .all(|row| matches!(row.action(), ReportAction::Exact { .. })
                    && row.native_json() == Some("[]"))
        );
    }
    let mut limited = standalone_preset_limits();
    limited.report.entries = ReportEntries::new(0);
    assert!(matches!(
        convert_standalone_preset(source, namespace, preset_creation(), &catalogue, limited),
        Err(StandalonePresetError::Report(_))
    ));
}

#[test]
fn standalone_settings_report_failures_poison_completion() {
    use synth_v1_import::conversion::project::prepare_standalone_patch_settings;
    let catalogue = Catalogue::builtin().unwrap();
    for alteration in 0..4 {
        let (source, parts, allocation, authority, body) = standalone_settings_parts("");
        let settings =
            prepare_standalone_patch_settings(source.clone(), standalone_settings_limits())
                .unwrap()
                .bind_graph(&parts)
                .unwrap();
        let package = settings_package(body, parts, allocation, &authority, &settings);
        let ValidatedPackage::Preset(preset) = package else {
            panic!("preset");
        };
        let mut body = preset.body().clone();
        let PresetContent::Instrument(instrument) = &mut body.content else {
            panic!("instrument");
        };
        match alteration {
            1 => {
                instrument.performance.preview_octave =
                    synth_project_v2::values::PreviewOctave::new(8)
            }
            2 => instrument.channel.insert_order.reverse(),
            3 => {
                let removed = instrument.channel.inserts.nodes.pop().unwrap().id;
                instrument
                    .channel
                    .insert_order
                    .retain(|node| *node != removed);
                body.layouts[0]
                    .nodes
                    .retain(|position| position.node != removed);
            }
            _ => {}
        }
        let package =
            ValidatedPackage::Preset(Box::new(body.validate(CanonicalAssets::default()).unwrap()));
        let report_source = match alteration {
            0 => metadata_source(source.text(), StandaloneSourceKind::Patch),
            _ => source,
        };
        let mut builder =
            ReportBuilder::new_standalone(report_source, &package, &catalogue, limits()).unwrap();
        assert!(matches!(
            settings.emit_report(&mut builder),
            Err(ReportError::Source | ReportError::Destination)
        ));
        assert!(builder.finish().is_err());
    }
}
#[test]
fn standalone_output_surface_guards_and_stereo_capabilities_are_source_bound() {
    use synth_project_v2::identity::{AllocationState, ProjectNamespace};
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount,
            saved_modules::SavedModuleCount,
        },
        conversion::project::{
            bind_standalone_outputs, output_source::analyze_source_voice_outputs,
        },
    };
    let catalogue = Catalogue::builtin().unwrap();
    let limits_graph = GraphSourceLimits {
        modules: SavedModuleCount::new(10),
        connections: LegacyConnectionCount::new(10),
    };
    for (kind, nested) in [
        (StandaloneSourceKind::GroupTemplate, false),
        (StandaloneSourceKind::Patch, true),
        (StandaloneSourceKind::Patch, false),
    ] {
        let inner = r#"{"modules":[{"id":"out-9","type":"stereo_output","position":[0,0]},{"id":"amp-2","type":"stereo_output","position":[0,0]}],"connections":[]}"#;
        let text = if nested {
            format!("{{\"nested\":{inner}}}")
        } else {
            inner.to_owned()
        };
        let source = metadata_source(&text, kind);
        let scope = if nested {
            JsonPointer::root().member("nested")
        } else {
            JsonPointer::root()
        };
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([76; 16])));
        let mut batch = authority.begin();
        let targets =
            InstrumentGraphTargets::new(batch.allocate().unwrap(), batch.allocate().unwrap())
                .unwrap();
        let graph = convert_graph_parts(
            source.clone(),
            scope.clone(),
            targets,
            &catalogue,
            batch,
            limits_graph,
        )
        .unwrap();
        let GraphConversionOutcome::Retained { parts, .. } = graph.outcome else {
            panic!("retained");
        };
        let outputs = bind_standalone_outputs(
            analyze_source_voice_outputs(source.clone(), scope, limits_graph).unwrap(),
            &catalogue,
            &parts,
        );
        if kind == StandaloneSourceKind::GroupTemplate || nested {
            assert!(outputs.is_err());
            continue;
        }
        let outputs = outputs.unwrap();
        assert_eq!(outputs.left().endpoint().unwrap().port.as_str(), "out_l");
        assert_eq!(outputs.right().endpoint().unwrap().port.as_str(), "out_r");
        let converted = synth_v1_import::conversion::standalone::convert_standalone_preset(
            source,
            ProjectNamespace::from_bytes([77; 16]),
            preset_creation(),
            &catalogue,
            standalone_preset_limits(),
        )
        .unwrap();
        let voice = match &converted.package {
            ValidatedPackage::Preset(p) => match &p.body().content {
                PresetContent::Instrument(i) => i.patch.graph.id,
                _ => panic!("instrument"),
            },
            _ => panic!("preset"),
        };
        let row = converted.report.entries().find(|row| matches!(row.action(), ReportAction::Unqualified { capability, .. } if capability.as_str() == "v1_independent_stereo_output_selection")).unwrap();
        assert!(
            matches!(row.action(), ReportAction::Unqualified { owner: ReportOwner::Entity(identity), .. } if *identity == synth_project_v2::identity_table::EntityIdentity::of(voice))
        );
    }

    let node = |id: &str, kind: synth_core::ModuleType| serde_json::json!({"id":id,"type":kind,"position":[0,0]});
    let fooglers = format!("{}-1", synth_core::ModuleType::Fooglers.prefix());
    for (value, capability) in [
        (
            serde_json::json!({"modules":[node("out-1", synth_core::ModuleType::StereoOutput), node("out-01", synth_core::ModuleType::StereoOutput)],"connections":[]}),
            "v1_selected_output_declaration_ambiguous",
        ),
        (
            serde_json::json!({"modules":[null,node("out-1", synth_core::ModuleType::StereoOutput)],"connections":[null]}),
            "v1_output_topology_repaired_rows",
        ),
        (
            serde_json::json!({"modules":[node("amp-1", synth_core::ModuleType::Amplifier),node(&fooglers, synth_core::ModuleType::Fooglers)],"connections":[{"from":["amp-1","out"],"to":[fooglers,"in"]}]}),
            "fooglers",
        ),
    ] {
        let source = metadata_source(&value.to_string(), StandaloneSourceKind::Patch);
        let converted = synth_v1_import::conversion::standalone::convert_standalone_preset(
            source,
            ProjectNamespace::from_bytes([78; 16]),
            preset_creation(),
            &catalogue,
            standalone_preset_limits(),
        )
        .unwrap();
        let ValidatedPackage::Preset(preset) = &converted.package else {
            panic!("preset");
        };
        let PresetContent::Instrument(instrument) = &preset.body().content else {
            panic!("instrument");
        };
        if capability == "fooglers" {
            let output = instrument.patch.graph.output.as_ref().unwrap();
            assert_eq!(output.port.as_str(), "out");
            assert!(
                instrument
                    .patch
                    .graph
                    .nodes
                    .iter()
                    .any(|node| node.id == output.node
                        && matches!(
                            node.definition,
                            synth_project_v2::graph::NodeDefinition::Fooglers(_)
                        ))
            );
            continue;
        }
        if capability != "v1_output_topology_repaired_rows" {
            assert!(instrument.patch.graph.output.is_none());
        }
        let row = converted.report.entries().find(|row| matches!(row.action(), ReportAction::Unqualified { capability: actual, .. } if actual.as_str() == capability)).unwrap();
        assert_eq!(row.path().as_str(), "");
        assert!(
            matches!(row.action(), ReportAction::Unqualified { owner, .. } if *owner == ReportOwner::entity(instrument.patch.graph.id))
        );
    }
}

#[test]
fn standalone_group_receipts_verify_actual_layout_graph_owner_and_source() {
    use synth_project_v2::identity::InstrumentId;
    use synth_v1_import::conversion::project::{
        convert_standalone_groups, prepare_standalone_patch_settings,
    };
    let catalogue = Catalogue::builtin().unwrap();
    for alteration in 0..6 {
        let (source, parts, allocation, authority, mut body) = standalone_settings_parts(
            r#", "groups":[{"id":0,"name":"Source group","members":["amp-1","chr-2"],"collapsed":false,"position":[0,0],"exposed_inputs":[],"exposed_outputs":[]}]"#,
        );
        let PresetContent::Instrument(instrument) = &body.content else {
            panic!("instrument");
        };
        let groups = convert_standalone_groups(
            source.clone(),
            instrument.id,
            &catalogue,
            standalone_preset_limits().groups,
            &parts,
            allocation,
        )
        .unwrap();
        body.layouts = vec![groups.converted.layout().clone()];
        let mut allocation = groups.allocation;
        let other_instrument = allocation.allocate::<InstrumentId>().unwrap();
        let settings =
            prepare_standalone_patch_settings(source.clone(), standalone_settings_limits())
                .unwrap()
                .bind_graph(&parts)
                .unwrap();
        let package = settings_package(body, parts, allocation, &authority, &settings);
        let ValidatedPackage::Preset(preset) = package else {
            panic!("preset");
        };
        let mut body = preset.body().clone();
        match alteration {
            2 => body.layouts[0].groups[0].name = "Changed group".into(),
            3 => {
                body.layouts[0].nodes[0].position.x =
                    synth_project_v2::values::CanvasCoordinate::try_from(9.0).unwrap()
            }
            4 => {
                let PresetContent::Instrument(instrument) = &mut body.content else {
                    panic!("instrument");
                };
                instrument.patch.graph.nodes[0].description = "Changed node".into();
            }
            5 => {
                let PresetContent::Instrument(instrument) = &mut body.content else {
                    panic!("instrument");
                };
                instrument.id = other_instrument;
                body.layouts[0].scope = EditorLayoutScope::Instrument {
                    instrument: other_instrument,
                };
            }
            _ => {}
        }
        let package =
            ValidatedPackage::Preset(Box::new(body.validate(CanonicalAssets::default()).unwrap()));
        let report_source = if alteration == 1 {
            metadata_source(source.text(), StandaloneSourceKind::Patch)
        } else {
            source
        };
        let mut builder =
            ReportBuilder::new_standalone(report_source, &package, &catalogue, limits()).unwrap();
        if alteration == 0 {
            groups.converted.emit_report(&mut builder).unwrap();
            let report = builder.finish().unwrap();
            let name = report
                .entries()
                .find(|row| row.path().as_str() == "/groups/0/name")
                .unwrap();
            assert!(
                matches!(name.action(), ReportAction::Exact { destination: ReportDestination::SnapshotField { field } } if field.as_str() == "/layouts/0/groups/0/name")
            );
            assert_eq!(name.native_json(), Some("\"Source group\""));
        } else {
            assert!(matches!(
                groups.converted.emit_report(&mut builder),
                Err(ReportError::Source | ReportError::Destination)
            ));
            assert!(builder.finish().is_err());
        }
    }
    let (source, _, _, _, body) = standalone_settings_parts("");
    let PresetContent::Instrument(instrument) = &body.content else {
        panic!("instrument");
    };
    let wrong_kind = metadata_source(source.text(), StandaloneSourceKind::GroupTemplate);
    let authority = AllocationAuthority::open(body.resources.allocation.clone());
    let mut allocation = authority.begin();
    let targets = InstrumentGraphTargets::new(
        allocation.allocate().unwrap(),
        allocation.allocate().unwrap(),
    )
    .unwrap();
    let graph = convert_graph_parts(
        wrong_kind.clone(),
        JsonPointer::root(),
        targets,
        &catalogue,
        allocation,
        standalone_preset_limits().graph,
    )
    .unwrap();
    let GraphConversionOutcome::Retained { parts, .. } = graph.outcome else {
        panic!("retained group-template source graph");
    };
    assert!(
        convert_standalone_groups(
            wrong_kind,
            instrument.id,
            &catalogue,
            standalone_preset_limits().groups,
            &parts,
            graph.allocation
        )
        .is_err()
    );
}

fn unhosted_graph_case(
    text: &str,
) -> (
    Arc<SourceDocument>,
    synth_v1_import::conversion::graph_parts::GraphConversion<
        synth_v1_import::conversion::graph_parts::UnhostedGraphParts,
    >,
    AllocationAuthority,
    synth_project_v2::standalone::TemplateCandidate,
) {
    let source = metadata_source(text, StandaloneSourceKind::GroupTemplate);
    let body = fixture::template();
    let authority = AllocationAuthority::open(body.resources.allocation.clone());
    let mut allocation = authority.begin();
    let target = allocation.allocate().unwrap();
    let converted = synth_v1_import::conversion::graph_parts::convert_unhosted_graph(
        source.clone(),
        target,
        &Catalogue::builtin().unwrap(),
        allocation,
        standalone_preset_limits().graph,
    )
    .unwrap();
    (source, converted, authority, body)
}
fn bind_unhosted_body(
    mut body: synth_project_v2::standalone::TemplateCandidate,
    parts: &synth_v1_import::conversion::graph_parts::UnhostedGraphParts,
) -> synth_project_v2::standalone::TemplateCandidate {
    body.graph = parts.graph.clone();
    body.layout.scope = EditorLayoutScope::Graph {
        graph: parts.graph.id,
    };
    body.layout.nodes = parts.positions.clone();
    body.layout.groups[0].members = parts.graph.nodes.iter().map(|node| node.id).collect();
    body.layout.groups[0].inputs.clear();
    body.layout.groups[0].outputs.clear();
    body.resources.sampling = SamplingData::new(vec![], vec![]).unwrap();
    body.resources.tunings.clear();
    body
}
#[test]
fn unhosted_graph_is_single_from_staging_and_reports_actual_template_fields() {
    let text = r#"{"modules":[{"id":"osc-1","type":"oscillator","position":[1,2]},{"id":"amp-1","type":"amplifier","position":[3,4]},{"id":"chr-1","type":"chorus","position":[5,6]}],"connections":[{"from":["osc-1","out"],"to":["amp-1","in"]},{"from":["chr-1","out_l"],"to":["amp-1","in"]}]}"#;
    let catalogue = Catalogue::builtin().unwrap();
    for alteration in 0..5 {
        let (source, conversion, authority, body) = unhosted_graph_case(text);
        let GraphConversionOutcome::Retained { parts, trace } = conversion.outcome else {
            panic!("unhosted graph");
        };
        assert!(parts.bindings.targets().is_none());
        assert_eq!(parts.graph.nodes.len(), 3);
        assert_eq!(parts.graph.edges.len(), 1);
        assert!(parts.graph.output.is_none());
        for key in ["osc-1", "amp-1", "chr-1"] {
            let synth_v1_import::conversion::graph_parts::ModuleResolution::Retained(binding) =
                parts
                    .bindings
                    .resolve(&source, &JsonPointer::root(), key)
                    .unwrap()
            else {
                panic!("binding");
            };
            assert_eq!(binding.graph(), parts.graph.id);
        }
        let mut body = bind_unhosted_body(body, &parts);
        let mut allocation = conversion.allocation;
        match alteration {
            1 => body.graph.nodes[0].description = "changed".into(),
            2 => {
                let id = allocation.allocate().unwrap();
                let mut node = body.graph.nodes[0].clone();
                node.id = id;
                let mut position = body.layout.nodes[0].clone();
                position.node = id;
                body.graph.nodes.push(node);
                body.layout.nodes.push(position);
                body.layout.groups[0].members.push(id);
            }
            3 => {
                body.graph.nodes.reverse();
                body.layout.nodes.reverse();
            }
            4 => {
                let synth_v1_import::conversion::graph_parts::ModuleResolution::Retained(binding) =
                    parts
                        .bindings
                        .resolve(&source, &JsonPointer::root(), "amp-1")
                        .unwrap()
                else {
                    panic!("amp");
                };
                body.graph.output = Some(synth_project_v2::graph::GraphEndpoint {
                    node: binding.node(),
                    port: synth_project_v2::values::PortKey::try_from("out".to_owned()).unwrap(),
                });
            }
            _ => {}
        }
        body.resources.allocation = allocation.candidate_snapshot(&authority).unwrap();
        let package = ValidatedPackage::Template(Box::new(
            body.validate(CanonicalAssets::default()).unwrap(),
        ));
        let mut builder =
            ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
        if matches!(alteration, 1 | 2 | 4) {
            assert!(matches!(
                trace.emit_report(&mut builder),
                Err(ReportError::Destination)
            ));
            assert!(builder.finish().is_err());
        } else {
            trace.emit_report(&mut builder).unwrap();
            let report = builder.finish().unwrap();
            report.verify_package(&package).unwrap();
            let dropped = report
                .entries()
                .find(|row| row.path().as_str() == "/connections/1")
                .unwrap();
            assert!(matches!(
                dropped.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            ));
            assert!(report.export_json().contains("/graph/nodes/"));
            assert!(report.export_json().contains("/layout/nodes/"));
        }
    }
}
#[test]
fn unhosted_script_and_matrix_bindings_preserve_source_roles_inside_one_graph() {
    let source_text = serde_json::json!({"modules":[
        {"id":"scr-1","type":"script","position":[0,0],"parameters":{},"scripts":{"1":"src wrong = chr-1.mix\nsrc good = lfo-1.out\nout = wrong + good"}},
        {"id":"mmx-1","type":"mod_matrix","position":[0,0],"parameters":{"slot_1_source":"chr-1.mix","slot_1_dest":"lfo-1.rate","slot_2_source":"lfo-1.out","slot_2_dest":"chr-1.mix"}},
        {"id":"chr-1","type":"chorus","position":[0,0]},
        {"id":"lfo-1","type":"lfo","position":[0,0]}
    ],"connections":[]}).to_string();
    let (source, conversion, authority, body) = unhosted_graph_case(&source_text);
    let GraphConversionOutcome::Retained { parts, trace } = conversion.outcome else {
        panic!("unhosted graph");
    };
    assert!(parts.bindings.targets().is_none());
    let matrix = parts
        .graph
        .nodes
        .iter()
        .find_map(|node| {
            if let synth_project_v2::graph::NodeDefinition::ModMatrix(matrix) = &node.definition {
                Some(matrix)
            } else {
                None
            }
        })
        .unwrap();
    assert!(matrix.slots()[0].source.is_none());
    assert!(matrix.slots()[1].destination.is_none());
    let mut body = bind_unhosted_body(body, &parts);
    body.resources.allocation = conversion
        .allocation
        .candidate_snapshot(&authority)
        .unwrap();
    let package =
        ValidatedPackage::Template(Box::new(body.validate(CanonicalAssets::default()).unwrap()));
    let catalogue = Catalogue::builtin().unwrap();
    let mut builder =
        ReportBuilder::new_standalone(source, &package, &catalogue, limits()).unwrap();
    trace.emit_report(&mut builder).unwrap();
    let report = builder.finish().unwrap();
    assert!(
        report
            .export_json()
            .contains("v1_matrix_cross_graph_reference")
    );
    assert!(
        report
            .export_json()
            .contains("v1_script_cross_graph_binding")
    );
}

fn template_creation() -> synth_v1_import::conversion::standalone::StandaloneTemplateCreation {
    synth_v1_import::conversion::standalone::StandaloneTemplateCreation {
        position: synth_project_v2::editor::CanvasPosition {
            x: synth_project_v2::values::CanvasCoordinate::try_from(10.0).unwrap(),
            y: synth_project_v2::values::CanvasCoordinate::try_from(20.0).unwrap(),
        },
        collapsed: true,
    }
}
fn standalone_template_limits() -> synth_v1_import::conversion::standalone::StandaloneTemplateLimits
{
    let preset = standalone_preset_limits();
    synth_v1_import::conversion::standalone::StandaloneTemplateLimits {
        fields: preset.fields,
        tags: preset.tags,
        graph: preset.graph,
        ports: preset.groups.ports,
        report: preset.report,
    }
}
fn full_template_source() -> Arc<SourceDocument> {
    metadata_source(
        r##"{"name":"Source template","author":"Unstructured author","description":"Description","category":"effect","color":" #12aBcD80 ","tags":["one",false,"one"],"extra":{"value":true},"modules":[{"id":"amp-1","type":"amplifier","description":"Source amp","position":[1.25,-2.5]},{"id":"chr-1","type":"chorus","position":[3,4]}],"connections":[{"from":["chr-1","out_l"],"to":["amp-1","in"]}],"exposed_inputs":[{"label":"Input","module_id":"amp-1","port":"in"}],"exposed_outputs":[{"label":"Left","module_id":"amp-1","port":"left"},{"label":"Invalid effect port","module_id":"chr-1","port":"out_l"},{"label":"External","module_id":"osc-99","port":"out"}]}"##,
        StandaloneSourceKind::GroupTemplate,
    )
}
#[test]
fn standalone_template_constructor_preserves_metadata_geometry_and_local_interfaces() {
    use synth_project_v2::{
        identity::{EntityKind, ProjectNamespace},
        standalone::{TemplateCategory, TemplateOrigin},
    };
    use synth_v1_import::conversion::standalone::convert_standalone_template;
    let catalogue = Catalogue::builtin().unwrap();
    let converted = convert_standalone_template(
        full_template_source(),
        ProjectNamespace::from_bytes([81; 16]),
        template_creation(),
        &catalogue,
        standalone_template_limits(),
    )
    .unwrap();
    let ValidatedPackage::Template(template) = &converted.package else {
        panic!("template");
    };
    let body = template.body();
    assert_eq!(body.source_context, None);
    assert!(matches!(body.origin, TemplateOrigin::Unhosted {}));
    assert!(body.graph.output.is_none());
    assert!(body.layout.viewport.is_none());
    assert_eq!(body.metadata.name, "Source template");
    assert_eq!(
        body.metadata.author_text.as_deref(),
        Some("Unstructured author")
    );
    assert_eq!(body.metadata.category, Some(TemplateCategory::Effect));
    assert_eq!(body.metadata.tags, ["one", "one"]);
    assert_eq!(
        body.metadata.color.unwrap().as_rgba(),
        [0x12, 0xab, 0xcd, 0x80]
    );
    assert_eq!(body.layout.groups.len(), 1);
    let group = &body.layout.groups[0];
    assert_eq!(group.name, body.metadata.name);
    assert_eq!(group.color, body.metadata.color);
    assert_eq!(group.position, template_creation().position);
    assert!(group.collapsed);
    assert_eq!(group.members.len(), 2);
    assert_eq!(group.inputs.len(), 1);
    assert_eq!(group.outputs.len(), 1);
    assert_eq!(group.outputs[0].port.as_str(), "out_l");
    assert!(body.graph.edges.is_empty());
    assert_eq!(body.layout.nodes[0].position.x.as_f32(), 1.25);
    assert_eq!(body.layout.nodes[0].position.y.as_f32(), -2.5);
    assert!(
        template
            .identity_table()
            .owned_closure([
                synth_project_v2::identity_table::EntityIdentity::of(body.graph.id),
                synth_project_v2::identity_table::EntityIdentity::of(body.layout.id)
            ])
            .unwrap()
            .entities()
            .all(|id| !matches!(
                id.kind(),
                EntityKind::Instrument | EntityKind::Patch | EntityKind::Channel
            ))
    );
    let encoded = converted.package.encode(FormatReadLimits::DEFAULT).unwrap();
    let restored = DecodedPackage::decode(&encoded, FormatReadLimits::DEFAULT)
        .unwrap()
        .validate(CanonicalAssets::default())
        .unwrap();
    assert_eq!(encoded, restored.encode(FormatReadLimits::DEFAULT).unwrap());
    assert_eq!(
        converted.package.semantic_digest().unwrap(),
        restored.semantic_digest().unwrap()
    );
    converted.report.verify_package(&restored).unwrap();
    for (path, expected) in [
        ("/connections/0", Omission::InvalidTopology),
        ("/exposed_outputs/1", Omission::InvalidTopology),
        ("/exposed_outputs/2", Omission::InvalidIdentity),
        ("/tags/1", Omission::InvalidValue),
        ("/extra", Omission::UnknownField),
    ] {
        let row = converted
            .report
            .entries()
            .find(|row| row.path().as_str() == path)
            .unwrap();
        assert!(matches!(
            (row.action(), expected),
            (
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                },
                Omission::InvalidTopology
            ) | (
                ReportAction::Omitted {
                    reason: Omission::InvalidIdentity
                },
                Omission::InvalidIdentity
            ) | (
                ReportAction::Omitted {
                    reason: Omission::InvalidValue
                },
                Omission::InvalidValue
            ) | (
                ReportAction::Omitted {
                    reason: Omission::UnknownField
                },
                Omission::UnknownField
            )
        ));
    }
    let port = converted
        .report
        .entries()
        .find(|row| row.path().as_str() == "/exposed_outputs/0/port")
        .unwrap();
    assert!(
        matches!(port.action(), ReportAction::Normalized { reason: Normalization::SourceType, destination: ReportDestination::SnapshotField { field }, .. } if field.as_str() == "/layout/groups/0/outputs/0/port")
    );
    assert_eq!(port.original(), Some("\"left\""));
    assert_eq!(port.native_json(), Some("\"out_l\""));
    assert!(
        converted
            .report
            .export_json()
            .contains("v1_unhosted_native_first_patch_load_law_not_gui_insertion")
    );
}
#[test]
fn standalone_template_namespaces_refusals_and_limits_do_not_create_empty_packages() {
    use synth_project_v2::identity::ProjectNamespace;
    use synth_v1_import::conversion::standalone::{
        StandaloneTemplateError, convert_standalone_template,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let namespace = ProjectNamespace::from_bytes([82; 16]);
    let source = full_template_source();
    let first = convert_standalone_template(
        source.clone(),
        namespace,
        template_creation(),
        &catalogue,
        standalone_template_limits(),
    )
    .unwrap();
    let again = convert_standalone_template(
        source.clone(),
        namespace,
        template_creation(),
        &catalogue,
        standalone_template_limits(),
    )
    .unwrap();
    assert_eq!(
        first.package.encode(FormatReadLimits::DEFAULT).unwrap(),
        again.package.encode(FormatReadLimits::DEFAULT).unwrap()
    );
    assert_eq!(first.report.export_json(), again.report.export_json());
    let other = convert_standalone_template(
        source.clone(),
        ProjectNamespace::from_bytes([83; 16]),
        template_creation(),
        &catalogue,
        standalone_template_limits(),
    )
    .unwrap();
    assert_ne!(
        first.package.semantic_digest().unwrap(),
        other.package.semantic_digest().unwrap()
    );
    for (text, empty) in [
        (r#"{"modules":[],"connections":[]}"#, true),
        (
            r#"{"modules":[{"id":"a","type":"oscillator","position":[0,0]}],"connections":[]}"#,
            false,
        ),
    ] {
        let result = convert_standalone_template(
            metadata_source(text, StandaloneSourceKind::GroupTemplate),
            namespace,
            template_creation(),
            &catalogue,
            standalone_template_limits(),
        );
        assert!(matches!(
            (result, empty),
            (Err(StandaloneTemplateError::EmptySource), true)
                | (Err(StandaloneTemplateError::NoRetainedModules), false)
        ));
    }
    assert!(matches!(
        convert_standalone_template(
            metadata_source("{}", StandaloneSourceKind::Patch),
            namespace,
            template_creation(),
            &catalogue,
            standalone_template_limits()
        ),
        Err(StandaloneTemplateError::Source)
    ));
    let sampler = metadata_source(
        r#"{"modules":[{"id":"sam-1","type":"sampler","position":[0,0]}],"connections":[]}"#,
        StandaloneSourceKind::GroupTemplate,
    );
    assert!(matches!(
        convert_standalone_template(
            sampler,
            namespace,
            template_creation(),
            &catalogue,
            standalone_template_limits()
        ),
        Err(StandaloneTemplateError::MissingSamplerResources)
    ));
    for kind in 0..4 {
        let mut limited = standalone_template_limits();
        match kind {
            0 => {
                limited.tags =
                    synth_v1_import::authoring::saved_metadata::SavedMetadataTagCount::new(0)
            }
            1 => {
                limited.graph.modules =
                    synth_v1_import::authoring::saved_modules::SavedModuleCount::new(0)
            }
            2 => {
                limited.ports =
                    synth_v1_import::conversion::project::ProjectExposedPortCount::new(0)
            }
            _ => limited.report.entries = ReportEntries::new(0),
        }
        assert!(
            convert_standalone_template(
                source.clone(),
                namespace,
                template_creation(),
                &catalogue,
                limited
            )
            .is_err()
        );
    }
}

#[test]
fn template_metadata_receipts_bind_both_destinations_and_reject_foreign_sources() {
    use synth_project_v2::identity::ProjectNamespace;
    use synth_v1_import::conversion::{
        project::convert_unhosted_template_metadata, standalone::convert_standalone_template,
    };
    let catalogue = Catalogue::builtin().unwrap();
    for alteration in 0..6 {
        let source = full_template_source();
        let metadata = convert_unhosted_template_metadata(
            source.clone(),
            standalone_template_limits().fields,
            standalone_template_limits().tags,
        )
        .unwrap();
        let converted = convert_standalone_template(
            source.clone(),
            ProjectNamespace::from_bytes([84; 16]),
            template_creation(),
            &catalogue,
            standalone_template_limits(),
        )
        .unwrap();
        let ValidatedPackage::Template(template) = converted.package else {
            panic!("template");
        };
        let mut body = template.body().clone();
        match alteration {
            1 => body.metadata.name = "changed".into(),
            2 => body.layout.groups[0].name = "changed".into(),
            3 => body.metadata.color = None,
            4 => body.layout.groups[0].color = None,
            _ => {}
        }
        let package = ValidatedPackage::Template(Box::new(
            body.validate(CanonicalAssets::default()).unwrap(),
        ));
        let report_source = if alteration == 5 {
            metadata_source(source.text(), StandaloneSourceKind::GroupTemplate)
        } else {
            source
        };
        let mut builder =
            ReportBuilder::new_standalone(report_source, &package, &catalogue, limits()).unwrap();
        if alteration == 0 {
            metadata.emit_report(&mut builder).unwrap();
            let report = builder.finish().unwrap();
            for (path, fields) in [
                ("/name", ["/metadata/name", "/layout/groups/0/name"]),
                ("/color", ["/metadata/color", "/layout/groups/0/color"]),
            ] {
                for expected in fields {
                    assert!(report.entries().any(|row| row.path().as_str() == path
                        && match row.action() {
                            ReportAction::Exact {
                                destination: ReportDestination::SnapshotField { field },
                            }
                            | ReportAction::Normalized {
                                destination: ReportDestination::SnapshotField { field },
                                ..
                            } => field.as_str() == expected,
                            _ => false,
                        }));
                }
            }
        } else {
            assert!(matches!(
                metadata.emit_report(&mut builder),
                Err(ReportError::Source | ReportError::Destination)
            ));
            assert!(builder.finish().is_err());
        }
    }
    let wrong = metadata_source(full_template_source().text(), StandaloneSourceKind::Patch);
    assert!(
        convert_unhosted_template_metadata(
            wrong,
            standalone_template_limits().fields,
            standalone_template_limits().tags
        )
        .is_err()
    );
}
#[test]
fn template_metadata_repairs_are_native_repairs_not_source_defaults() {
    use synth_project_v2::identity::ProjectNamespace;
    use synth_v1_import::conversion::standalone::convert_standalone_template;
    let mut value: serde_json::Value = serde_json::from_str(full_template_source().text()).unwrap();
    for (field, replacement) in [
        ("name", serde_json::json!(23)),
        ("author", serde_json::json!(42)),
        ("description", serde_json::json!(false)),
        ("category", serde_json::json!("unknown")),
        ("color", serde_json::json!("red")),
        ("tags", serde_json::json!([true])),
    ] {
        value[field] = replacement;
    }
    let source = metadata_source(&value.to_string(), StandaloneSourceKind::GroupTemplate);
    let converted = convert_standalone_template(
        source,
        ProjectNamespace::from_bytes([85; 16]),
        template_creation(),
        &Catalogue::builtin().unwrap(),
        standalone_template_limits(),
    )
    .unwrap();
    for (path, expected) in [
        ("/name", Normalization::NativeDefault),
        ("/author", Normalization::NativeAbsence),
        ("/description", Normalization::NativeAbsence),
        ("/category", Normalization::NativeAbsence),
        ("/color", Normalization::NativeAbsence),
        ("/tags", Normalization::NativeDefault),
    ] {
        let rows: Vec<_> = converted
            .report
            .entries()
            .filter(|row| {
                row.path().as_str() == path
                    && matches!(row.action(), ReportAction::Normalized { .. })
            })
            .collect();
        assert!(!rows.is_empty());
        assert!(rows.iter().all(|row| matches!(row.action(), ReportAction::Normalized { reason, .. } if *reason == expected)));
        assert!(rows.iter().all(|row| row.original().is_some()));
    }
    let tag = converted
        .report
        .entries()
        .find(|row| row.path().as_str() == "/tags/0")
        .unwrap();
    assert!(matches!(
        tag.action(),
        ReportAction::Omitted {
            reason: Omission::InvalidValue
        }
    ));
}

#[test]
fn unhosted_effect_interfaces_are_refused_even_when_descriptors_have_ports() {
    use synth_project_v2::identity::ProjectNamespace;
    use synth_v1_import::conversion::standalone::convert_standalone_template;
    let catalogue = Catalogue::builtin().unwrap();
    for kind in [
        synth_core::ModuleType::Compressor,
        synth_core::ModuleType::Eq,
    ] {
        let module = catalogue
            .module(synth_project_v2::format::LegacyProjectVersion::V1_1, kind)
            .unwrap();
        for name in ["in_l", "out_l"] {
            assert!(module.ports().any(|port| port.name().as_str() == name));
        }
    }
    let source = metadata_source(
        r#"{"name":"Role control","category":"effect","modules":[{"id":"cmp-1","type":"compressor","position":[0,0]},{"id":"equ-1","type":"eq","position":[1,0]},{"id":"amp-1","type":"amplifier","position":[2,0]}],"connections":[],"exposed_inputs":[{"label":"Compressor","module_id":"cmp-1","port":"in_l"},{"label":"EQ","module_id":"equ-1","port":"in_l"},{"label":"Voice","module_id":"amp-1","port":"in"}],"exposed_outputs":[{"label":"Compressor","module_id":"cmp-1","port":"out_l"},{"label":"EQ","module_id":"equ-1","port":"out_l"},{"label":"Voice","module_id":"amp-1","port":"out"}]}"#,
        StandaloneSourceKind::GroupTemplate,
    );
    let converted = convert_standalone_template(
        source,
        ProjectNamespace::from_bytes([86; 16]),
        template_creation(),
        &catalogue,
        standalone_template_limits(),
    )
    .unwrap();
    let ValidatedPackage::Template(template) = &converted.package else {
        panic!("template");
    };
    assert_eq!(template.body().graph.nodes.len(), 3);
    let group = &template.body().layout.groups[0];
    assert_eq!(group.inputs.len(), 1);
    assert_eq!(group.outputs.len(), 1);
    assert_eq!(group.inputs[0].label, "Voice");
    assert_eq!(group.outputs[0].label, "Voice");
    for field in ["exposed_inputs", "exposed_outputs"] {
        for index in [0, 1] {
            let path = format!("/{field}/{index}");
            let row = converted
                .report
                .entries()
                .find(|row| row.path().as_str() == path)
                .unwrap();
            assert!(matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::InvalidTopology
                }
            ));
            assert!(row.original().is_some());
        }
    }
}
