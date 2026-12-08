//! Fault controls for producer completeness, independent from native validation.
use super::*;
use crate::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
        },
        legacy_sample_assets::{
            LegacyMetadataEntryCount, LegacyPcmBytes, LegacyWaveBytes, LegacyWaveLimits,
        },
        saved_metadata::SavedMetadataTagCount,
        saved_modules::SavedModuleCount,
    },
    conversion::{
        graph_parts::GraphSourceLimits, project::*, sample_library::*, sampler::*, source::*,
        standalone::*,
    },
};
use synth_project_v2::{
    format::{FormatReadLimits, package::ValidatedPackage},
    json::CanonicalJsonDepth,
};

fn fixture() -> (
    Arc<StandaloneSamplerCapture>,
    ValidatedPackage,
    ConversionReport,
    ReportLimits,
) {
    fixture_source(br#"{"name":"Source","tags":["one"],"modules":[{"id":"amp-1","type":"amplifier","parameters":{}},{"id":"sam-1","type":"sampler","parameters":{"sample_select":{"sample_id":7}}}],"connections":[],"extra":{"leaf":1}}"#)
}
fn fixture_source(
    primary: &[u8],
) -> (
    Arc<StandaloneSamplerCapture>,
    ValidatedPackage,
    ConversionReport,
    ReportLimits,
) {
    let limits = CaptureLimits {
        members: SourceMemberCount::new(10),
        names: SourceNameBytes::new(1000),
        payload: SourcePayloadBytes::new(100000),
        values: JsonValueCount::new(1000),
        pointers: JsonPointerBytes::new(100000),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    };
    let mut export = SourceCaptureBuilder::bundle(SourceMemberCount::new(4), limits).unwrap();
    export
        .admit_member(
            &SourceMemberName::parse("project.json".into()).unwrap(),
            br#"{"file_type":"project","version":"1.0"}"#,
        )
        .unwrap();
    let mut wave = std::io::Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut wave,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    writer.write_sample(0.25_f32).unwrap();
    writer.finalize().unwrap();
    for member in ["samples/7.wav", "samples/8.wav"] {
        export
            .admit_member(
                &SourceMemberName::parse(member.into()).unwrap(),
                wave.get_ref(),
            )
            .unwrap();
    }
    export
        .admit_member(
            &SourceMemberName::parse("metadata.json".into()).unwrap(),
            br#"{"samples":[{"id":7,"name":"Retained sample"}]}"#,
        )
        .unwrap();
    let pair = Arc::new(
        StandaloneSamplerCapture::from_library_export(
            StandaloneSourceKind::Patch,
            primary,
            Arc::new(export.finish().unwrap()),
            limits,
        )
        .unwrap(),
    );
    let report_limits = ReportLimits {
        entries: ReportEntries::new(1000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    };
    let creation = StandalonePresetCreation { description: String::new(), category: serde_json::from_str("\"keys\"").unwrap(), color: None,
        performance: serde_json::from_str(r#"{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,
            "max_voices":8,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,
            "unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},
            "preview_octave":0,"glide_override":null,"sidechain":null}"#).unwrap(),
        mix: serde_json::from_str(r#"{"volume":1.0,"pan":0.0,"mute":false}"#).unwrap(),
        trim: serde_json::from_str("1.0").unwrap(), output_trim: serde_json::from_str("1.0").unwrap() };
    let result = convert_captured_standalone_preset(
        Arc::clone(&pair),
        ProjectNamespace::from_bytes([187; 16]),
        creation,
        &Catalogue::builtin().unwrap(),
        CapturedPresetLimits {
            owner: StandalonePresetLimits {
                fields: SourceRecordFieldCount::new(100),
                tags: SavedMetadataTagCount::new(100),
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
                report: report_limits,
            },
            library: LibraryLimits {
                waves: LibraryWaveLimits {
                    wave: LegacyWaveLimits {
                        source: LegacyWaveBytes::new(10000),
                        pcm: LegacyPcmBytes::new(10000),
                    },
                    total_pcm: LegacyPcmBytes::new(10000),
                    samples: LibrarySampleCount::new(2),
                },
                metadata_rows: LegacyMetadataEntryCount::new(1),
            },
            sampler: SamplerResourceLimits {
                maps: SamplerMapCount::new(3),
                zones: SamplerZoneCount::new(2),
            },
        },
    )
    .unwrap();
    (pair, result.package, result.report, report_limits)
}
fn replay(
    report: &mut ReportBuilder<'_>,
    original: &ConversionReport,
    omit: Option<&str>,
    keep_origins: bool,
) {
    report
        .bind_sample_mappings(
            SampleMappings::new(
                Arc::clone(original.standalone_capture().unwrap().library_export()),
                report.target().namespace(),
                original.rows.iter().filter_map(|row| match &row.action {
                    ReportAction::DecodedSample { sample, evidence } => {
                        Some((evidence.source_sample(), *sample))
                    }
                    _ => None,
                }),
            )
            .unwrap(),
        )
        .unwrap();
    for row in &original.rows {
        if omit == Some(row.path.as_str()) {
            continue;
        }
        let coordinate = row.coordinate.as_ref().unwrap().clone();
        if keep_origins && let Some(origin) = row.origin {
            report
                .with_captured_origin(origin, |report| {
                    report.record_at(coordinate, row.action.clone())
                })
                .unwrap();
        } else {
            report.record_at(coordinate, row.action.clone()).unwrap();
        }
    }
}
fn stages(report: &mut ReportBuilder<'_>, omit: Option<Stage>) {
    for stage in [
        Stage::Library,
        Stage::Graph,
        Stage::Metadata,
        Stage::Settings,
        Stage::Groups,
        Stage::Outputs,
        Stage::Creation,
    ] {
        if Some(stage) != omit {
            report.complete_captured_stage(stage).unwrap();
        }
    }
}

#[test]
fn dropping_a_required_trace_or_real_leaf_never_completes_despite_root_anchors() {
    let (pair, package, original, limits) = fixture();
    let catalogue = Catalogue::builtin().unwrap();
    let mut complete =
        ReportBuilder::new_captured_standalone(Arc::clone(&pair), &package, &catalogue, limits)
            .unwrap();
    replay(&mut complete, &original, None, true);
    stages(&mut complete, None);
    complete.finish().unwrap().verify_package(&package).unwrap();
    for (omit_leaf, omit_stage) in [
        (Some("/tags/0"), None),
        // Sample 8 has constructor anchors at metadata root but no real record.
        // Those anchors must not cover a dropped leaf of retained sample 7.
        (Some("/samples/0/name"), None),
        (None, Some(Stage::Graph)),
        (None, Some(Stage::Library)),
    ] {
        let mut report =
            ReportBuilder::new_captured_standalone(Arc::clone(&pair), &package, &catalogue, limits)
                .unwrap();
        replay(&mut report, &original, omit_leaf, true);
        stages(&mut report, omit_stage);
        assert!(matches!(report.finish(), Err(ReportError::Coverage)));
    }
    let mut generic =
        ReportBuilder::new_captured_standalone(Arc::clone(&pair), &package, &catalogue, limits)
            .unwrap();
    replay(&mut generic, &original, Some("/samples/0/name"), true);
    let coordinate = pair
        .library_export()
        .coordinate(
            &SourceMemberName::parse("metadata.json".into()).unwrap(),
            JsonPointer::parse("/samples/0".into()).unwrap(),
        )
        .unwrap();
    generic
        .with_captured_origin(Origin::Library, |report| {
            report.record_at(
                coordinate,
                ReportAction::Omitted {
                    reason: Omission::InvalidValue,
                },
            )
        })
        .unwrap();
    stages(&mut generic, None);
    assert!(
        matches!(generic.finish(), Err(ReportError::Coverage)),
        "a generic omission inside an interpreter origin cannot cover a missing descendant"
    );
}

#[test]
fn foreign_capture_and_old_profiles_refuse_captured_actions_and_poison_completion() {
    let (pair, package, original, limits) = fixture();
    let (foreign, _, _, _) = fixture();
    let action = original
        .rows
        .iter()
        .find(|row| matches!(row.action, ReportAction::Captured { .. }))
        .unwrap();
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_captured_standalone(foreign, &package, &catalogue, limits).unwrap();
    assert!(matches!(
        report.record_at(
            action.coordinate.as_ref().unwrap().clone(),
            action.action.clone()
        ),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
    let mut plain = ReportBuilder::new_standalone(
        Arc::clone(pair.source().primary()),
        &package,
        &catalogue,
        limits,
    )
    .unwrap();
    assert!(matches!(
        plain.record(JsonPointer::root(), action.action.clone()),
        Err(ReportError::Version)
    ));
    assert!(matches!(plain.finish(), Err(ReportError::Failed)));
}

#[test]
fn captured_final_reference_refuses_changed_packaged_map_or_sample_in_the_same_namespace() {
    let (pair, package, original, limits) = fixture();
    let catalogue = Catalogue::builtin().unwrap();
    let reference = original
        .rows
        .iter()
        .find(|row| {
            matches!(
                &row.action,
                ReportAction::Captured {
                    evidence: CapturedEvidence {
                        kind: Kind::Reference {
                            assignment: Assignment::Final,
                            ..
                        },
                        ..
                    }
                }
            )
        })
        .unwrap();
    let encoded = package.encode(FormatReadLimits::DEFAULT).unwrap();
    for pointer in [
        "/body/resources/sampling/maps/0/name",
        "/body/resources/sampling/samples/0/name",
    ] {
        let mut value: serde_json::Value = serde_json::from_str(&encoded).unwrap();
        let field = value.pointer_mut(pointer).unwrap();
        assert!(field.is_string());
        *field = serde_json::json!("Changed native resource");
        let changed = synth_project_v2::format::package::DecodedPackage::decode(
            &value.to_string(),
            FormatReadLimits::DEFAULT,
        )
        .unwrap()
        .validate(package.assets().clone())
        .unwrap();
        assert!(original.verify_package(&changed).is_err());
        let mut report =
            ReportBuilder::new_captured_standalone(Arc::clone(&pair), &changed, &catalogue, limits)
                .unwrap();
        assert!(
            matches!(
                report.record_at(
                    reference.coordinate.as_ref().unwrap().clone(),
                    reference.action.clone()
                ),
                Err(ReportError::Destination)
            ),
            "{pointer}"
        );
        assert!(matches!(report.finish(), Err(ReportError::Failed)));
    }
}

#[test]
fn unused_wave_evidence_cannot_be_relabelled_as_a_retained_metadata_record() {
    let (pair, package, original, limits) = fixture();
    let mut evidence = original
        .rows
        .iter()
        .find_map(|row| match &row.action {
            ReportAction::Captured { evidence }
                if matches!(
                    evidence.kind,
                    Kind::Unused {
                        metadata: false,
                        ..
                    }
                ) =>
            {
                Some(evidence.clone())
            }
            _ => None,
        })
        .unwrap();
    evidence.coordinate = pair
        .library_export()
        .coordinate(
            &SourceMemberName::parse("metadata.json".into()).unwrap(),
            JsonPointer::parse("/samples/0".into()).unwrap(),
        )
        .unwrap();
    let Kind::Unused { metadata, .. } = &mut evidence.kind else {
        unreachable!()
    };
    *metadata = true;
    let catalogue = Catalogue::builtin().unwrap();
    let mut report =
        ReportBuilder::new_captured_standalone(pair, &package, &catalogue, limits).unwrap();
    assert!(matches!(
        report.record_captured(evidence),
        Err(ReportError::Source)
    ));
    assert!(matches!(report.finish(), Err(ReportError::Failed)));
}

#[test]
fn missing_positional_sampler_parameters_never_cover_its_real_module_fields() {
    let (pair, package, original, limits) = fixture_source(br#"{"name":"Source","tags":["one"],"modules":[{"id":"amp-1","type":"amplifier","parameters":{}},["sam-1","sampler",[0,0],""],{"id":"sam-2","type":"sampler","parameters":{"sample_select":{"sample_id":7}}}],"connections":[],"extra":{"leaf":1}}"#);
    assert!(
        !original
            .rows
            .iter()
            .any(|row| row.path.as_str().starts_with("/modules/1/")
                && matches!(row.action, ReportAction::Omitted { .. }))
    );
    let catalogue = Catalogue::builtin().unwrap();
    for leaf in ["/modules/1/0", "/modules/1/1", "/modules/1/2/0"] {
        let mut report =
            ReportBuilder::new_captured_standalone(Arc::clone(&pair), &package, &catalogue, limits)
                .unwrap();
        replay(&mut report, &original, Some(leaf), true);
        stages(&mut report, None);
        assert!(
            matches!(report.finish(), Err(ReportError::Coverage)),
            "{leaf}"
        );
    }
}
