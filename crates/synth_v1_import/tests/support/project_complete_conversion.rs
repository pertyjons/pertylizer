//! Public prepared/validated whole-project conversion boundary.
use super::*;
use serde_json::{Value, json};
use synth_v1_import::{
    authoring::legacy_sample_assets::{
        LegacyMetadataEntryCount, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveLimits,
    },
    conversion::{
        sample_library::{LibraryLimits, LibrarySampleCount, LibraryWaveLimits},
        sampler::{SamplerMapCount, SamplerResourceLimits, SamplerZoneCount},
    },
};
pub(super) fn limits() -> ProjectConversionLimits {
    let fields = SourceRecordFieldCount::new(100);
    ProjectConversionLimits {
        fields,
        census: owner_limits(),
        note_owners: ProjectNoteOwnerLimits {
            fields,
            notes: LegacyNoteCount::new(100),
            notes_per_pattern: LegacyNoteCount::new(100),
        },
        library: LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(100_000),
                    pcm: LegacyPcmBytes::new(100_000),
                },
                total_pcm: LegacyPcmBytes::new(100_000),
                samples: LibrarySampleCount::new(100),
            },
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
        sampler: SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
        instruments: instrument_limits(),
        patterns: pattern_limits(fields),
        arrangement: ProjectArrangementLimits {
            fields,
            placements: LegacyArrangementCount::new(100),
        },
        transport: ProjectTransportLimits {
            fields,
            tempo_changes: ProjectTransportChangeCount::new(100),
            meter_changes: ProjectTransportChangeCount::new(100),
        },
        effects: GlobalEffectLimits {
            fields,
            carriers: GlobalEffectCarrierCount::new(100),
            modules: SavedModuleCount::new(100),
        },
        sends: ProjectSendLimits {
            fields,
            sends: synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::LegacySendCount::new(100),
        },
        mod_grids: external_targets::limits(),
        automation: ProjectAutomationJoinLimits {
            arrangement: ProjectArrangementLimits {
                fields,
                placements: LegacyArrangementCount::new(100),
            },
            clips: ProjectAutomationDerivedCount::new(100),
            tracks: ProjectAutomationDerivedCount::new(100),
            placements: ProjectAutomationDerivedCount::new(100),
        },
        report: report_limits(),
    }
}
fn capture(source: Value) -> Arc<SourceCapture> {
    Arc::new(
        SourceCapture::plain(
            source.to_string().as_bytes(),
            CaptureLimits {
                members: SourceMemberCount::new(1),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(100_000),
                pointers: JsonPointerBytes::new(5_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap(),
    )
}
fn prepare(
    source: Value,
    limits: ProjectConversionLimits,
) -> Result<PreparedProjectConversion, ProjectConversionError> {
    prepare_project_conversion(
        capture(source),
        ProjectNamespace::from_bytes([91; 16]),
        Arc::new(Catalogue::builtin().unwrap()),
        limits,
    )
}
#[test]
fn complete_conversion_returns_one_validated_document_assets_and_mandatory_report() {
    for version in ["1.0", "1.1"] {
        let mut source = source_fixture::project();
        source["version"] = json!(version);
        source["extra/control"] = json!({"kept":"in report"});
        source["song"]["extra/control"] = json!({"also":"reported"});
        source["song"]["patterns"][0]["automation"] = json!([
            {"target":{"Global":"MasterVolume"},"points":[[0,0.5,"Linear"]]},
            {"target":{"Track":{"param":"Volume"}},"points":[]},
            {"target":{"Track":{"param":"Volume"}},"points":[]}
        ]);
        let converted = prepare(source, limits()).unwrap().validate().unwrap();
        let native = converted.document();
        assert_eq!(native.data().automation_clips.len(), 3);
        assert_eq!(native.data().placements.len(), 8);
        assert_eq!(converted.instrument_outputs().len(), 2);
        converted.report().verify_candidate(native).unwrap();
        let decoded: synth_project_v2::document::ProjectCandidate =
            serde_json::from_str(&serde_json::to_string(native.data()).unwrap()).unwrap();
        let decoded = decoded.validate(converted.assets()).unwrap();
        converted.report().verify_candidate(&decoded).unwrap();
        assert!(
            converted
                .report()
                .entries()
                .any(|row| row.path().as_str() == "/extra~1control"
                    && matches!(
                        row.action(),
                        ReportAction::Omitted {
                            reason: Omission::UnknownField
                        }
                    ))
        );
        assert!(converted.report().entries().any(|row| row.path().as_str()
            == "/song/next_pattern_id"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored
                }
            )));
        assert!(native.data().editor.focused_instrument.is_some());
        for path in ["/file_type", "/version"] {
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|row| row.path().as_str() == path
                        && matches!(
                            row.action(),
                            ReportAction::Omitted {
                                reason: Omission::UnsupportedKind
                            }
                        ))
            );
        }
        assert!(converted.report().entries().any(|row| row.path().as_str()
            == "/song/extra~1control"
            && matches!(
                row.action(),
                ReportAction::Omitted {
                    reason: Omission::UnknownField
                }
            )));
    }
}
#[test]
fn saved_focus_uses_real_zero_and_source_first_fallback_without_native_promotion() {
    for version in ["1.0", "1.1"] {
        for mode in 0..4 {
            let (source, expected) = source_fixture::focus_case(version, mode);
            let converted = prepare(source, limits()).unwrap().validate().unwrap();
            let data = converted.document().data();
            let expected_name = expected.map(|id| if id == 7 { "Lead" } else { "Other" });
            assert_eq!(
                data.editor.focused_instrument,
                expected_name.map(|name| data
                    .instruments
                    .iter()
                    .find(|item| item.name == name)
                    .unwrap()
                    .id)
            );
            let repaired = converted.report().entries().any(|row| {
                row.path().as_str() == "/active_instrument_id"
                    && matches!(
                        row.action(),
                        ReportAction::Normalized {
                            reason: Normalization::SourceRepair,
                            ..
                        }
                    )
            });
            assert!(!repaired);
            if mode == 2 {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|row| matches!(row.action(),
                    ReportAction::Normalized { reason: Normalization::SourceType, policy, .. }
                        if policy.as_str() == "v1_project_focus_first_source_fallback_v1"))
                );
            }
            if mode == 3 {
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|row| matches!(row.action(),
                    ReportAction::Normalized {reason: Normalization::SourceType, policy, ..}
                        if policy.as_str() == "v1_project_saved_focus_empty_source_v1"))
                );
            }
        }
        for mode in 0..5 {
            let mut source = source_fixture::project();
            source["version"] = json!(version);
            source["active_instrument_id"] = json!(999);
            if mode == 0 {
                source["instruments"][0]["patch"] = json!(false);
            } else if mode == 1 {
                source
                    .as_object_mut()
                    .unwrap()
                    .remove("active_instrument_id");
            } else if mode == 2 {
                source["active_instrument_id"] = json!("bad");
            } else {
                source["instruments"][0]["id"] = if mode == 3 { json!("bad") } else { json!(9) };
                if mode == 4 {
                    let mut survivor = source["instruments"][1].clone();
                    survivor["id"] = json!(11);
                    survivor["name"] = json!("Survivor");
                    source["instruments"].as_array_mut().unwrap().push(survivor);
                }
            }
            let converted = prepare(source, limits()).unwrap().validate().unwrap();
            if mode == 4 {
                assert_eq!(converted.document().data().instruments.len(), 1);
                assert_eq!(converted.document().data().instruments[0].name, "Survivor");
            }
            assert!(
                converted
                    .document()
                    .data()
                    .editor
                    .focused_instrument
                    .is_none()
            );
            let rows: Vec<_> = converted
                .report()
                .entries()
                .filter(|row| row.path().as_str() == "/active_instrument_id")
                .collect();
            assert_eq!(rows.len(), if mode == 1 { 1 } else { 2 });
            assert!(rows.iter().any(|row| matches!(row.action(), ReportAction::Normalized {reason, policy, ..}
                if matches!((mode, reason), (1, Normalization::NativeDefault) | (0 | 2 | 3 | 4, Normalization::NativeAbsence))
                    && policy.as_str() == if mode == 1 { "native_missing_required_saved_focus_default_v1" } else { "native_unavailable_saved_focus_absence_v1" })));
            if mode != 1 {
                assert!(rows.iter().any(|row| matches!(
                    (mode, row.action()),
                    (
                        0 | 3 | 4,
                        ReportAction::Omitted {
                            reason: Omission::DependentOmission
                        }
                    ) | (
                        2,
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    )
                )));
            }
        }
    }
}

#[test]
fn bundled_assets_survive_complete_conversion_and_asset_limits_fail_before_output() {
    use std::io::Cursor;
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut bytes,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    writer.write_sample(0.25_f32).unwrap();
    writer.finalize().unwrap();
    let mut builder = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(2),
        CaptureLimits {
            members: SourceMemberCount::new(2),
            names: SourceNameBytes::new(100),
            payload: SourcePayloadBytes::new(2_000_000),
            values: JsonValueCount::new(100_000),
            pointers: JsonPointerBytes::new(5_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    builder
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            &serde_json::to_vec(&source_fixture::project()).unwrap(),
        )
        .unwrap();
    builder
        .admit_member(
            &SourceMemberName::parse("samples/17.wav".into()).unwrap(),
            bytes.get_ref(),
        )
        .unwrap();
    let capture = Arc::new(builder.finish().unwrap());
    let convert = |bounds| {
        prepare_project_conversion(
            capture.clone(),
            ProjectNamespace::from_bytes([92; 16]),
            Arc::new(Catalogue::builtin().unwrap()),
            bounds,
        )
    };
    let converted = convert(limits()).unwrap().validate().unwrap();
    assert_eq!(converted.assets().iter().count(), 2);
    assert!(converted.assets().iter().any(|asset| asset.encoding()
        == synth_project_v2::assets::AssetEncoding::SourceBytesV1
        && asset.bytes() == bytes.get_ref()));
    assert!(
        converted
            .assets()
            .iter()
            .any(|asset| asset.encoding() == synth_project_v2::assets::AssetEncoding::PcmF32LeV1)
    );
    converted
        .report()
        .verify_candidate(converted.document())
        .unwrap();
    assert!(
        converted
            .document()
            .data()
            .clone()
            .validate(&CanonicalAssets::default())
            .is_err()
    );
    let mut bounds = limits();
    bounds.library.waves.total_pcm = LegacyPcmBytes::new(0);
    assert_eq!(
        convert(bounds).err().unwrap().stage(),
        ProjectConversionStage::Library
    );
}
#[test]
fn preparation_and_late_report_limits_return_no_validated_conversion_product() {
    let mut bounds = limits();
    bounds.automation.clips = ProjectAutomationDerivedCount::new(0);
    let mut source = source_fixture::project();
    source["song"]["patterns"][0]["automation"] =
        json!([{"target":{"Global":"MasterVolume"},"points":[]}]);
    let error = prepare(source, bounds).err().unwrap();
    assert_eq!(error.stage(), ProjectConversionStage::Automation);
    let mut bounds = limits();
    bounds.report.entries = ReportEntries::new(0);
    let prepared = prepare(source_fixture::project(), bounds).unwrap();
    let error = prepared.validate().err().unwrap();
    assert_eq!(error.stage(), ProjectConversionStage::Report);
}

#[path = "project_file_root.rs"]
mod file_root;

#[test]
fn resource_review_metadata_compound_unknown_fields_have_complete_dispositions() {
    for version in ["1.0", "1.1"] {
        let mut project = source_fixture::project();
        project["version"] = json!(version);
        let mut builder = SourceCaptureBuilder::bundle(
            SourceMemberCount::new(2),
            CaptureLimits {
                members: SourceMemberCount::new(2),
                names: SourceNameBytes::new(100),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(100_000),
                pointers: JsonPointerBytes::new(5_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap();
        builder
            .admit_member(
                &SourceMemberName::parse("project.json".into()).unwrap(),
                &serde_json::to_vec(&project).unwrap(),
            )
            .unwrap();
        builder
            .admit_member(
                &SourceMemberName::parse("metadata.json".into()).unwrap(),
                br#"{"samples":[],"future":{"a":1}}"#,
            )
            .unwrap();
        let converted = prepare_project_conversion(
            Arc::new(builder.finish().unwrap()),
            ProjectNamespace::from_bytes([93; 16]),
            Arc::new(Catalogue::builtin().unwrap()),
            limits(),
        )
        .unwrap()
        .validate()
        .unwrap();
        converted
            .report()
            .verify_candidate(converted.document())
            .unwrap();
        assert!(
            converted
                .report()
                .entries()
                .any(|row| row.path().as_str() == "/future/a")
        );
    }
}

#[test]
fn resource_review_mod_grid_compound_sampler_reference_has_complete_dispositions() {
    for version in ["1.0", "1.1"] {
        let mut project = source_fixture::project();
        project["version"] = json!(version);
        project["song"]["mod_graphs"][0]["nodes"]["13"]["Module"]["params"]["sample_select"] =
            json!({"sample_id":1});
        let converted = prepare(project, limits()).unwrap().validate().unwrap();
        converted
            .report()
            .verify_candidate(converted.document())
            .unwrap();
        assert!(converted.report().entries().any(|row| row.path().as_str()
            == "/song/mod_graphs/0/nodes/13/Module/params/sample_select/sample_id"));
    }
}

fn resource_review_metadata(version: &str, metadata: &Value) -> ValidatedProjectConversion {
    resource_review_metadata_with_wave(version, metadata, true)
}

fn resource_review_metadata_with_wave(
    version: &str,
    metadata: &Value,
    include_wave: bool,
) -> ValidatedProjectConversion {
    let mut project = source_fixture::project();
    project["version"] = json!(version);
    let mut wave = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut wave,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48_000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for value in [0.25f32, -0.25] {
        writer.write_sample(value).unwrap();
    }
    writer.finalize().unwrap();
    let mut builder = SourceCaptureBuilder::bundle(
        SourceMemberCount::new(if include_wave { 3 } else { 2 }),
        CaptureLimits {
            members: SourceMemberCount::new(3),
            names: SourceNameBytes::new(1000),
            payload: SourcePayloadBytes::new(2_000_000),
            values: JsonValueCount::new(100_000),
            pointers: JsonPointerBytes::new(5_000_000),
            depth: CanonicalJsonDepth::MAX,
            primary: FormatReadLimits::DEFAULT,
        },
    )
    .unwrap();
    for (name, bytes) in [
        ("project.json", serde_json::to_vec(&project).unwrap()),
        ("metadata.json", serde_json::to_vec(metadata).unwrap()),
        ("samples/1.wav", wave.into_inner()),
    ] {
        if name == "samples/1.wav" && !include_wave {
            continue;
        }
        builder
            .admit_member(&SourceMemberName::parse(name.into()).unwrap(), &bytes)
            .unwrap();
    }
    let converted = prepare_project_conversion(
        Arc::new(builder.finish().unwrap()),
        ProjectNamespace::from_bytes([94; 16]),
        Arc::new(Catalogue::builtin().unwrap()),
        limits(),
    )
    .unwrap()
    .validate()
    .unwrap();
    converted
        .report()
        .verify_candidate(converted.document())
        .unwrap();
    converted
}

#[test]
fn resource_review_metadata_omissions_keep_native_values_and_exact_child_originals() {
    let row = json!({"id":1,"name":"Selected","sample_rate":48000,"channels":1,
        "frame_count":2,"root_note":60,"crop":null,"loop_region":null});
    for version in ["1.0", "1.1"] {
        let baseline = resource_review_metadata(version, &json!({"samples":[row.clone()]}));
        let mut missing = row.clone();
        missing["id"] = json!(2);
        let mut zero = row.clone();
        zero["id"] = json!(0);
        let mut unknown = row.clone();
        unknown["source"] = json!({"Imported":{"original_path":null}});
        for include_wave in [false, true] {
            for (metadata, path, typed) in [
                (json!({"samples":[]}), "/samples", true),
                (json!([[]]), "/0", true),
                (json!([[], 5]), "/0", false),
            ] {
                let converted =
                    resource_review_metadata_with_wave(version, &metadata, include_wave);
                let rows: Vec<_> = converted
                    .report()
                    .entries()
                    .filter(|entry| {
                        entry.source_document() == Some("metadata.json")
                            && entry.path().as_str() == path
                    })
                    .collect();
                assert!(
                    rows.iter().any(|entry| match entry.action() {
                        ReportAction::Exact { .. } => typed && !include_wave,
                        ReportAction::Normalized { reason, .. } =>
                            *reason
                                == if !typed {
                                    Normalization::SourceRepair
                                } else {
                                    Normalization::SourceType
                                }
                                && (!typed || include_wave),
                        _ => false,
                    }),
                    "{version} {metadata} wave={include_wave}"
                );
                assert!(
                    !rows
                        .iter()
                        .any(|entry| matches!(entry.action(), ReportAction::Exact { .. })
                            && (!typed || include_wave))
                );
                assert!(!rows.iter().any(|entry| matches!(
                    entry.action(),
                    ReportAction::Normalized {
                        reason: Normalization::SourceType,
                        ..
                    }
                ) && !typed));
            }
        }
        for (metadata, path, original) in [
            (
                json!({"samples":[row.clone()],"future":{"a":1}}),
                "/future/a",
                "1",
            ),
            (
                json!({"samples":[row.clone(),missing]}),
                "/samples/1/id",
                "2",
            ),
            (
                json!({"samples":[row.clone(),row.clone()]}),
                "/samples/0/id",
                "1",
            ),
            (json!({"samples":[zero,row.clone()]}), "/samples/0/id", "0"),
            (
                json!({"samples":[unknown]}),
                "/samples/0/source/Imported/original_path",
                "null",
            ),
        ] {
            let converted = resource_review_metadata(version, &metadata);
            assert_eq!(
                serde_json::to_value(converted.document().data()).unwrap(),
                serde_json::to_value(baseline.document().data()).unwrap(),
                "{version} {path}"
            );
            assert_eq!(
                converted
                    .assets()
                    .iter()
                    .map(|asset| asset.bytes())
                    .collect::<Vec<_>>(),
                baseline
                    .assets()
                    .iter()
                    .map(|asset| asset.bytes())
                    .collect::<Vec<_>>()
            );
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.source_document() == Some("metadata.json")
                        && entry.original() == Some(original)
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "{version} {path}"
            );
        }
    }
}

#[test]
fn resource_review_invalid_metadata_compounds_and_empty_tables_have_leaf_dispositions() {
    let row = json!({"id":1,"name":"Selected","sample_rate":48000,"channels":1,
        "frame_count":2,"root_note":60,"crop":null,"loop_region":null});
    for version in ["1.0", "1.1"] {
        for (field, invalid, path, original) in [
            ("name", json!({"a":1}), "/samples/0/name/a", "1"),
            (
                "sample_rate",
                json!([48000]),
                "/samples/0/sample_rate/0",
                "48000",
            ),
            (
                "crop",
                json!({"start":{"x":1},"end":3}),
                "/samples/0/crop/start/x",
                "1",
            ),
        ] {
            let mut invalid_row = row.clone();
            invalid_row[field] = invalid;
            let converted = resource_review_metadata(version, &json!({"samples":[invalid_row]}));
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.original() == Some(original)
                        && matches!(
                            entry.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                "{version} {path}"
            );
        }
        for (metadata, path, original) in [
            (json!({"samples":{"a":1}}), "/samples/a", "1"),
            (json!({"samples":[]}), "/samples", "[]"),
            (json!([[]]), "/0", "[]"),
        ] {
            let converted = resource_review_metadata(version, &metadata);
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && entry.original() == Some(original)
                        && if original == "[]" {
                            matches!(
                                entry.action(),
                                ReportAction::Normalized {
                                    reason: Normalization::SourceType,
                                    ..
                                }
                            )
                        } else {
                            matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            )
                        }),
                "{version} {path}"
            );
        }
    }
}

#[test]
fn resource_review_invalid_root_and_grid_sampler_compounds_preserve_fallback_and_originals() {
    for version in ["1.0", "1.1"] {
        for root in [false, true] {
            let mut source = source_fixture::project();
            source["version"] = json!(version);
            let path = if root {
                source["instruments"][0]["patch"]["modules"].as_array_mut().unwrap().push(json!({
                    "id":format!("{}-99",synth_core::ModuleType::Sampler.prefix()),
                    "type":synth_core::ModuleType::Sampler,"position":[0,0],"parameters":{"sample_select":0}
                }));
                "/instruments/0/patch/modules/4/parameters/sample_select"
            } else {
                "/song/mod_graphs/0/nodes/13/Module/params/sample_select"
            };
            let baseline = prepare(source.clone(), limits())
                .unwrap()
                .validate()
                .unwrap();
            for (invalid, suffix, original) in [
                (json!({"sample_id":"7"}), "/sample_id", "\"7\""),
                (json!({"sample_id":-1}), "/sample_id", "-1"),
                (json!({"sample_id":1.5}), "/sample_id", "1.5"),
                (json!({"x":1}), "/x", "1"),
                (json!([1]), "/0", "1"),
            ] {
                let mut changed = source.clone();
                *changed.pointer_mut(path).unwrap() = invalid;
                let converted = prepare(changed, limits()).unwrap().validate().unwrap();
                converted
                    .report()
                    .verify_candidate(converted.document())
                    .unwrap();
                assert_eq!(
                    serde_json::to_value(converted.document().data()).unwrap(),
                    serde_json::to_value(baseline.document().data()).unwrap()
                );
                let leaf = format!("{path}{suffix}");
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == leaf
                            && entry.original() == Some(original)
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::DependentOmission
                                }
                            )),
                    "{version} {leaf}"
                );
                assert!(
                    converted
                        .report()
                        .entries()
                        .any(|entry| entry.path().as_str() == path
                            && matches!(
                                entry.action(),
                                ReportAction::Omitted {
                                    reason: Omission::InvalidValue
                                }
                            ))
                );
            }
        }
    }
}

#[test]
fn resource_review_v1_typed_unrepresentable_regions_are_normalized_not_invalid() {
    let row = json!({"id":1,"name":"Selected","sample_rate":48000,"channels":1,"frame_count":2,
        "root_note":60,"crop":null,"loop_region":null});
    for version in ["1.0", "1.1"] {
        for (crop, looping, field) in [
            (json!({"start":5,"end":3}), Value::Null, "crop"),
            (json!([5, 3, 9]), Value::Null, "crop"),
            (json!([0, 1]), json!([1, 2, 0, 7]), "loop_region"),
            (json!({"start":3,"end":3}), Value::Null, "crop"),
            (json!({"start":10,"end":20}), Value::Null, "crop"),
            (
                json!({"start":0,"end":1}),
                json!({"start":1,"end":2,"crossfade":0}),
                "loop_region",
            ),
        ] {
            let mut metadata_row = row.clone();
            metadata_row["crop"] = crop;
            metadata_row["loop_region"] = looping;
            let mut expected = metadata_row.clone();
            expected[field] = Value::Null;
            let baseline = resource_review_metadata(version, &json!({"samples":[expected]}));
            let converted = resource_review_metadata(version, &json!({"samples":[metadata_row]}));
            assert_eq!(
                serde_json::to_value(converted.document().data()).unwrap(),
                serde_json::to_value(baseline.document().data()).unwrap()
            );
            let path = format!("/samples/0/{field}");
            assert!(
                converted
                    .report()
                    .entries()
                    .any(|entry| entry.path().as_str() == path
                        && matches!(
                            entry.action(),
                            ReportAction::Normalized {
                                reason: Normalization::NativeDefault,
                                ..
                            }
                        ))
            );
            assert!(!converted.report().entries().any(|entry| {
                entry.path().as_str().starts_with(&path)
                    && matches!(
                        entry.action(),
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue
                        }
                    )
            }));
        }
    }
}

#[test]
fn corrupt_and_aliased_waves_dispose_root_and_grid_samplers_through_complete_conversion() {
    fn convert(version: &str, root_sample: u32, grid_sample: u32) -> ValidatedProjectConversion {
        let mut source = source_fixture::project();
        source["version"] = json!(version);
        let patch = &mut source["instruments"][0]["patch"];
        let sampler = format!("{}-99", synth_core::ModuleType::Sampler.prefix());
        patch["modules"].as_array_mut().unwrap().push(json!({
            "id":sampler, "type":synth_core::ModuleType::Sampler, "position":[0,0],
            "parameters":{"sample_select":root_sample}
        }));
        patch["connections"]
            .as_array_mut()
            .unwrap()
            .push(json!({"from":[sampler,"out"],"to":["amp-1","in"]}));
        source["song"]["mod_graphs"][0]["nodes"]["13"]["Module"]["params"]["sample_select"] =
            json!(grid_sample);
        let mut builder = SourceCaptureBuilder::bundle(
            SourceMemberCount::new(4),
            CaptureLimits {
                members: SourceMemberCount::new(4),
                names: SourceNameBytes::new(1000),
                payload: SourcePayloadBytes::new(2_000_000),
                values: JsonValueCount::new(100_000),
                pointers: JsonPointerBytes::new(5_000_000),
                depth: CanonicalJsonDepth::MAX,
                primary: FormatReadLimits::DEFAULT,
            },
        )
        .unwrap();
        let primary = serde_json::to_vec(&source).unwrap();
        let mut wave = std::io::Cursor::new(Vec::new());
        let mut writer = hound::WavWriter::new(
            &mut wave,
            hound::WavSpec {
                channels: 1,
                sample_rate: 48000,
                bits_per_sample: 16,
                sample_format: hound::SampleFormat::Int,
            },
        )
        .unwrap();
        writer.write_sample(100_i16).unwrap();
        writer.finalize().unwrap();
        for (name, bytes) in [
            ("project.json", primary.as_slice()),
            ("samples/2.wav", b"corrupt".as_slice()),
            ("samples/1.wav", wave.get_ref()),
            ("samples/01.wav", wave.get_ref()),
        ] {
            builder
                .admit_member(&SourceMemberName::parse(name.into()).unwrap(), bytes)
                .unwrap();
        }
        prepare_project_conversion(
            Arc::new(builder.finish().unwrap()),
            ProjectNamespace::from_bytes([95; 16]),
            Arc::new(Catalogue::builtin().unwrap()),
            limits(),
        )
        .unwrap()
        .validate()
        .unwrap()
    }
    for version in ["1.0", "1.1"] {
        let baseline = convert(version, 999, 999);
        for (root_id, grid_id) in [(1, 2), (2, 1)] {
            let converted = convert(version, root_id, grid_id);
            assert_eq!(converted.document(), baseline.document());
            assert_eq!(converted.document().data().instruments.len(), 2);
            assert!(converted.assets().iter().next().is_none());
            let report = converted.report();
            report.verify_candidate(converted.document()).unwrap();
            for member in ["samples/2.wav", "samples/1.wav", "samples/01.wav"] {
                assert!(
                    report.entries().any(|r| r.source_document() == Some(member)
                        && matches!(
                            r.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidAsset
                            }
                        )),
                    "{member}"
                );
            }
            for path in [
                "/instruments/0/patch/modules/4",
                "/instruments/0/patch/modules/4/parameters/sample_select",
                "/song/mod_graphs/0/nodes/13/Module/params/sample_select",
            ] {
                assert!(
                    report.entries().any(|r| r.path().as_str() == path
                        && matches!(
                            r.action(),
                            ReportAction::Omitted {
                                reason: Omission::DependentOmission
                            }
                        )),
                    "{path}"
                );
            }
            for path in [
                "/instruments/0/patch/connections/1",
                "/song/mod_graphs/0/connections/11",
                "/song/mod_graphs/0/connections/12",
            ] {
                assert!(
                    report.entries().any(|r| r.path().as_str() == path
                        && matches!(
                            r.action(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidTopology | Omission::DependentOmission
                            }
                        )),
                    "{path}"
                );
            }
        }
    }
}
