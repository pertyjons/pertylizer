//! Public prepared/validated whole-project conversion boundary.
use super::*;
use serde_json::{Value, json};
use synth_project_v2::{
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
            sends: synth_project_v2::authoring::copy::legacy_modules::library::instruments::mixer::LegacySendCount::new(100),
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
