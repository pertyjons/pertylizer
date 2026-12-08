//! Actual captured producer -> codec -> native import -> Core audio controls.
use super::{
    runtime_protocol::ProbeOutcome, standalone_runtime_probe as preset_host,
    standalone_template_runtime_probe as template_host, template_runtime_protocol::*,
};
use std::{io::Cursor, sync::Arc};
use synth_project_v2::{
    assets::{CanonicalAsset, CanonicalAssets},
    format::{
        FormatReadLimits,
        package::{DecodedPackage, ValidatedPackage},
    },
    graph::{GraphEndpoint, NodeDefinition},
    identity::ProjectNamespace,
    json::CanonicalJsonDepth,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
        },
        legacy_sample_assets::*,
        saved_metadata::SavedMetadataTagCount,
        saved_modules::SavedModuleCount,
    },
    conversion::{
        catalogue::Catalogue, graph_parts::GraphSourceLimits, project::*, report::*,
        sample_library::*, sampler::*, source::*, standalone::*,
    },
};

#[derive(Debug, Clone, Copy)]
enum History {
    Direct,
    Overwritten,
}

fn wave(amplitude: f32) -> Vec<u8> {
    let mut bytes = Cursor::new(Vec::new());
    let mut writer = hound::WavWriter::new(
        &mut bytes,
        hound::WavSpec {
            channels: 1,
            sample_rate: 48000,
            bits_per_sample: 32,
            sample_format: hound::SampleFormat::Float,
        },
    )
    .unwrap();
    for _ in 0..512 {
        writer.write_sample(amplitude).unwrap();
    }
    writer.finalize().unwrap();
    bytes.into_inner()
}

fn capture(
    kind: StandaloneSourceKind,
    history: History,
    unused: f32,
    selected: f32,
) -> Arc<StandaloneSamplerCapture> {
    let limits = CaptureLimits {
        members: SourceMemberCount::new(5),
        names: SourceNameBytes::new(1000),
        payload: SourcePayloadBytes::new(100_000),
        values: JsonValueCount::new(10000),
        pointers: JsonPointerBytes::new(100_000),
        depth: CanonicalJsonDepth::MAX,
        primary: FormatReadLimits::DEFAULT,
    };
    let mut export = SourceCaptureBuilder::bundle(SourceMemberCount::new(4), limits).unwrap();
    let member = |name: &str| SourceMemberName::parse(name.to_owned()).unwrap();
    export
        .admit_member(
            &member("project.json"),
            br#"{"file_type":"project","version":"1.0","seed":999}"#,
        )
        .unwrap();
    export
        .admit_member(&member("samples/7.wav"), &wave(unused))
        .unwrap();
    export
        .admit_member(&member("samples/8.wav"), &wave(selected))
        .unwrap();
    export.admit_member(&member("metadata.json"), br#"{"samples":[{"id":7,"name":"Historical","sample_rate":48000,"channels":1,"frame_count":512,"root_note":69,"crop":null,"loop_region":null},{"id":8,"name":"Selected","sample_rate":48000,"channels":1,"frame_count":512,"root_note":69,"crop":null,"loop_region":null}]}"#).unwrap();
    let parameters = match history {
        History::Direct => serde_json::json!({"sample_select":{"sample_id":8}}),
        History::Overwritten => {
            serde_json::json!({"sample_select":{"sample_id":7},"velocity_sensitivity":{"sample_id":8}})
        }
    };
    let source = serde_json::json!({"name":"Captured Sampler runtime", "tags":[],
        "modules":[{"id":"sam-1","type":"sampler","position":[0,0],"parameters":parameters},
            {"id":"amp-1","type":"amplifier","position":[100,0],"parameters":{"level":1.0}}],
        "connections":[{"from":["sam-1","out"],"to":["amp-1","in"]}]});
    Arc::new(
        StandaloneSamplerCapture::from_library_export(
            kind,
            &serde_json::to_vec(&source).unwrap(),
            Arc::new(export.finish().unwrap()),
            limits,
        )
        .unwrap(),
    )
}

fn limits() -> CapturedPresetLimits {
    let fields = SourceRecordFieldCount::new(100);
    CapturedPresetLimits {
        owner: StandalonePresetLimits {
            fields,
            tags: SavedMetadataTagCount::new(100),
            graph: GraphSourceLimits {
                modules: SavedModuleCount::new(100),
                connections: LegacyConnectionCount::new(100),
            },
            effect_order: LegacyEffectOrderCount::new(100),
            groups: ProjectGroupLimits {
                fields,
                groups: ProjectGroupCount::new(100),
                members: ProjectGroupMemberCount::new(100),
                ports: ProjectExposedPortCount::new(100),
            },
            report: ReportLimits {
                entries: ReportEntries::new(10000),
                encoded_bytes: ReportBytes::new(1_000_000),
                native_capture_bytes: ReportBytes::new(1_000_000),
                native_index_values: JsonValueCount::new(100000),
                native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
            },
        },
        library: LibraryLimits {
            waves: LibraryWaveLimits {
                wave: LegacyWaveLimits {
                    source: LegacyWaveBytes::new(100000),
                    pcm: LegacyPcmBytes::new(100000),
                },
                total_pcm: LegacyPcmBytes::new(1_000_000),
                samples: LibrarySampleCount::new(100),
            },
            metadata_rows: LegacyMetadataEntryCount::new(100),
        },
        sampler: SamplerResourceLimits {
            maps: SamplerMapCount::new(100),
            zones: SamplerZoneCount::new(100),
        },
    }
}

fn creation() -> StandalonePresetCreation {
    StandalonePresetCreation {
        description: String::new(), category: serde_json::from_str("\"uncategorized\"").unwrap(), color: None,
        performance: serde_json::from_str(r#"{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":8,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null}"#).unwrap(),
        mix: serde_json::from_str(r#"{"volume":1.0,"pan":0.0,"mute":false}"#).unwrap(),
        trim: serde_json::from_str("1.0").unwrap(), output_trim: serde_json::from_str("1.0").unwrap(),
    }
}

fn converted(
    kind: StandaloneSourceKind,
    history: History,
    unused: f32,
    selected: f32,
) -> (Arc<ValidatedPackage>, ConversionReport) {
    let capture = capture(kind, history, unused, selected);
    let catalogue = Catalogue::builtin().unwrap();
    let namespace = ProjectNamespace::from_bytes([229; 16]);
    let limits = limits();
    let (package, report) = match kind {
        StandaloneSourceKind::Patch => {
            let result = convert_captured_standalone_preset(
                Arc::clone(&capture),
                namespace,
                creation(),
                &catalogue,
                limits,
            )
            .unwrap();
            (result.package, result.report)
        }
        StandaloneSourceKind::GroupTemplate => {
            let result = convert_captured_standalone_template(
                Arc::clone(&capture),
                namespace,
                StandaloneTemplateCreation {
                    position: serde_json::from_str(r#"{"x":0.0,"y":0.0}"#).unwrap(),
                    collapsed: false,
                },
                &catalogue,
                CapturedTemplateLimits {
                    owner: StandaloneTemplateLimits {
                        fields: limits.owner.fields,
                        tags: limits.owner.tags,
                        graph: limits.owner.graph,
                        ports: limits.owner.groups.ports,
                        report: limits.owner.report,
                    },
                    library: limits.library,
                    sampler: limits.sampler,
                },
            )
            .unwrap();
            (result.package, result.report)
        }
    };
    report.verify_package(&package).unwrap();
    let encoded = package.encode(FormatReadLimits::DEFAULT).unwrap();
    let mut detached_assets = CanonicalAssets::default();
    for asset in package.assets().iter() {
        let detached =
            CanonicalAsset::from_bytes(asset.encoding(), asset.bytes().to_vec().into_boxed_slice())
                .unwrap();
        let id = detached_assets.insert(detached).unwrap();
        assert_eq!(id, asset.id());
        let detached = detached_assets.get(id, asset.encoding()).unwrap();
        assert_eq!(detached.bytes(), asset.bytes());
        assert_ne!(
            detached.bytes().as_ptr(),
            asset.bytes().as_ptr(),
            "reopened assets must own fresh byte allocations"
        );
    }
    let reopened = DecodedPackage::decode(&encoded, FormatReadLimits::DEFAULT)
        .unwrap()
        .validate(detached_assets)
        .unwrap();
    assert_eq!(encoded, reopened.encode(FormatReadLimits::DEFAULT).unwrap());
    drop(package);
    drop(capture);
    report.verify_package(&reopened).unwrap();
    let resources = match &reopened {
        ValidatedPackage::Preset(preset) => &preset.body().resources,
        ValidatedPackage::Template(template) => &template.body().resources,
    };
    assert_eq!(resources.sampling.maps().len(), 1);
    assert_eq!(resources.sampling.samples().len(), 1);
    assert_eq!(resources.sampling.samples()[0].name(), "Selected");
    assert_eq!(reopened.assets().iter().count(), 2);
    check_report(&report, kind, history);
    (Arc::new(reopened), report)
}

fn check_report(report: &ConversionReport, kind: StandaloneSourceKind, history: History) {
    let wire: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
    assert_eq!(wire["header"]["version"], 2);
    let inventories = wire["header"]["source_captures"].as_array().unwrap();
    assert_eq!(inventories.len(), 2);
    assert_eq!(inventories[0]["scope"], "standalone");
    assert_eq!(inventories[1]["scope"], "library_export");
    for scope in [
        CapturedSourceScope::Standalone,
        CapturedSourceScope::LibraryExport,
    ] {
        assert!(
            report
                .entries()
                .any(|entry| entry.source_scope() == Some(scope))
        );
    }
    let pair = report.standalone_capture().unwrap();
    assert!(!Arc::ptr_eq(pair.source(), pair.library_export()));
    assert_eq!(
        pair.source().primary().kind(),
        ConversionSourceKind::Standalone(kind)
    );
    assert_eq!(
        pair.library_export().primary().kind(),
        ConversionSourceKind::Project
    );
    let references: Vec<_> = wire["entries"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["action"]["kind"] == "standalone_sampler_reference")
        .collect();
    let expected = match history {
        History::Direct => vec![("sample_select", 8, "final")],
        History::Overwritten => vec![
            ("sample_select", 7, "superseded"),
            ("velocity_sensitivity", 8, "final"),
        ],
    };
    assert_eq!(references.len(), expected.len());
    for (entry, (parameter, sample, assignment)) in references.iter().zip(expected) {
        assert_eq!(entry["source_scope"], "standalone");
        assert_eq!(
            entry["source_path"],
            format!("/modules/0/parameters/{parameter}/sample_id")
        );
        assert_eq!(entry["action"]["source_sample"], sample);
        assert_eq!(entry["action"]["assignment"], assignment);
        assert_eq!(entry["action"]["resolution"], "available");
        assert_eq!(
            !entry["action"]["final_binding"].is_null(),
            assignment == "final"
        );
    }
}

#[derive(Debug, PartialEq)]
struct AudioObservation {
    peak: f32,
    frames: usize,
}

fn render(package: Arc<ValidatedPackage>) -> AudioObservation {
    let observation = match package.as_ref() {
        ValidatedPackage::Preset(_) => {
            let ProbeOutcome::Compiled(result) = preset_host::run_package(package) else {
                panic!("captured Sampler preset must compile");
            };
            assert_eq!(result.authored_nodes, 2);
            AudioObservation {
                peak: result.maximum_absolute_sample,
                frames: result.rendered_frames,
            }
        }
        ValidatedPackage::Template(template) => {
            let nodes = &template.body().graph.nodes;
            assert_eq!(nodes.len(), 2);
            assert_eq!(
                nodes
                    .iter()
                    .filter(|node| matches!(node.definition, NodeDefinition::Sampler(_)))
                    .count(),
                1
            );
            let amplifiers: Vec<_> = nodes
                .iter()
                .filter(|node| matches!(node.definition, NodeDefinition::Amplifier(_)))
                .collect();
            let [amplifier] = amplifiers.as_slice() else {
                panic!("fixture declares exactly one Amplifier");
            };
            let host = TemplateRuntimeHost::PatchOutput {
                output: GraphEndpoint {
                    node: amplifier.id,
                    port: "out".to_owned().try_into().unwrap(),
                },
            };
            let TemplateRuntimeOutcome::Compiled(result) =
                template_host::run_package(package, &host)
            else {
                panic!("captured Sampler template must compile");
            };
            assert_eq!(result.authored_template_nodes, 2);
            AudioObservation {
                peak: result.maximum_absolute_sample,
                frames: result.rendered_frames,
            }
        }
    };
    assert!(observation.frames > 0);
    assert!(observation.peak.is_finite() && observation.peak > 0.0);
    observation
}

#[test]
fn captured_sampler_packages_reopen_import_and_render_only_the_selected_wave() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let (baseline, report) = converted(kind, History::Overwritten, 0.25, 0.5);
        let encoded = baseline.encode(FormatReadLimits::DEFAULT).unwrap();
        let observed = render(Arc::clone(&baseline));
        report.verify_package(&baseline).unwrap();
        let (unused_changed, unused_report) = converted(kind, History::Overwritten, 0.875, 0.5);
        assert_eq!(
            encoded,
            unused_changed.encode(FormatReadLimits::DEFAULT).unwrap()
        );
        assert_ne!(report.export_json(), unused_report.export_json());
        assert_eq!(observed, render(unused_changed));
        let (direct, direct_report) = converted(kind, History::Direct, 0.25, 0.5);
        assert_eq!(encoded, direct.encode(FormatReadLimits::DEFAULT).unwrap());
        assert_ne!(report.export_json(), direct_report.export_json());
        assert_eq!(observed, render(direct));
        let (selected_changed, _) = converted(kind, History::Overwritten, 0.25, 0.25);
        let changed = render(selected_changed);
        assert_eq!(observed.frames, changed.frames);
        assert!((observed.peak - changed.peak).abs() > 0.000001);
        eprintln!(
            "{kind:?}: unchanged history/direct {observed:?}; changed selected PCM {changed:?}"
        );
        drop(baseline);
        assert_eq!(
            report
                .standalone_capture()
                .unwrap()
                .source()
                .primary()
                .kind(),
            ConversionSourceKind::Standalone(kind)
        );
        check_report(&report, kind, History::Overwritten);
    }
}
