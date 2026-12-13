//! Programmatic V1 conversion, actual standalone packages and explicit development runtime hosts.
//! ZIP I/O, V1 sound parity and production runtime remain open.
use pertylizer::{
    group_templates::builtin_group_templates,
    patch::{GroupId, GroupTemplate, ModuleGroupState, Patch, Position},
    patches::example_patches,
    project::{GlobalProjectState, ProjectFile, default_instrument_state},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    format::{
        DecodedEnvelope, FormatReadLimits, LegacyProjectVersion, SemanticProjectDigest,
        encode_envelope,
    },
    identity::ProjectNamespace,
    identity_table::EntityIdentity,
    json::CanonicalJsonDepth,
};
use synth_sequencer::Song;
use synth_v1_import::conversion::{
    catalogue::Catalogue,
    project::{ValidatedProjectConversion, prepare_project_conversion},
    report::{Omission, ReportAction, ReportDestination},
    source::{
        CaptureLimits, JsonPointerBytes, JsonValueCount, SourceCapture, SourceMemberCount,
        SourceNameBytes, SourcePayloadBytes,
    },
};

#[path = "../../synth_v1_import/tests/support/project_runtime_conversion_limits.rs"]
mod conversion_limits;
#[path = "support/native_builtin_oracle.rs"]
mod oracle;

fn check_source_dispositions(source: &serde_json::Value, converted: &ValidatedProjectConversion) {
    fn leaves(value: &serde_json::Value, path: String, output: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(fields) if !fields.is_empty() => {
                for (key, value) in fields {
                    let key = key.replace('~', "~0").replace('/', "~1");
                    leaves(value, format!("{path}/{key}"), output);
                }
            }
            serde_json::Value::Array(values) if !values.is_empty() => {
                for (index, value) in values.iter().enumerate() {
                    leaves(value, format!("{path}/{index}"), output);
                }
            }
            _ => output.push(path),
        }
    }
    let mut paths = Vec::new();
    leaves(source, String::new(), &mut paths);
    let rows: Vec<_> = converted.report().entries().collect();
    // key_range is one explicitly transferred compound value. Check its
    // complete native value before counting its child leaves as covered.
    let range = converted.document().data().instruments[0]
        .performance
        .key_range;
    assert_eq!(
        source["instruments"][0]["key_range"],
        serde_json::to_value([range.low().as_u8(), range.high().as_u8()]).unwrap()
    );
    assert!(rows.iter().any(|row| {
        row.path().as_str() == "/instruments/0/key_range"
            && matches!(
                row.action(),
                ReportAction::Exact { .. } | ReportAction::Normalized { .. }
            )
    }));
    let empty_connections =
        source["instruments"][0]["patch"]["connections"] == serde_json::json!([]);
    if empty_connections {
        let instrument = &converted.document().data().instruments[0];
        assert!(instrument.patch.graph.edges.is_empty());
        assert!(instrument.channel.inserts.edges.is_empty());
    }
    let uncovered: Vec<_> = paths
        .iter()
        .filter(|path| {
            !path.starts_with("/instruments/0/key_range/")
                && !(empty_connections && *path == "/instruments/0/patch/connections")
                && !rows.iter().any(|row| {
                    row.path().as_str() == *path
                        || (matches!(row.action(), ReportAction::Omitted { .. })
                            && path.starts_with(&format!("{}/", row.path().as_str())))
                })
        })
        .collect();
    assert!(
        uncovered.is_empty(),
        "source leaves without dispositions: {uncovered:?}"
    );
}

fn check_project(patch: Patch, catalogue: &Arc<Catalogue>) -> ValidatedProjectConversion {
    let name = patch.name.clone();
    let original_patch = patch.clone();
    let mut instrument = default_instrument_state();
    instrument.name.clone_from(&name);
    instrument.patch = patch;
    let source = serde_json::to_vec(&ProjectFile::new(
        vec![instrument],
        0,
        None,
        Song::new(&name),
        GlobalProjectState::default(),
    ))
    .unwrap();
    let capture = Arc::new(
        SourceCapture::plain(
            &source,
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
        .unwrap_or_else(|error| panic!("{name}: source capture: {error}")),
    );
    let converted = prepare_project_conversion(
        capture,
        ProjectNamespace::from_bytes([94; 16]),
        Arc::clone(catalogue),
        conversion_limits::limits(),
    )
    .unwrap_or_else(|error| panic!("{name}: conversion: {error}"))
    .validate()
    .unwrap_or_else(|error| panic!("{name}: validation/report: {error}"));
    let source_value = serde_json::from_slice(&source).unwrap();
    check_source_dispositions(&source_value, &converted);
    oracle::check_graph_dispositions(&original_patch, &source_value, &converted, catalogue);
    assert_eq!(converted.document().data().instruments.len(), 1, "{name}");
    converted
        .report()
        .verify_candidate(converted.document())
        .unwrap_or_else(|error| panic!("{name}: original report: {error}"));
    let encoded = encode_envelope(
        converted.document(),
        converted.assets(),
        synth_project_v2::format::PublicationId::from([7; 32]),
        FormatReadLimits::DEFAULT,
    )
    .unwrap_or_else(|error| panic!("{name}: native encoding: {error}"));
    let restored = DecodedEnvelope::decode(&encoded, FormatReadLimits::DEFAULT)
        .unwrap_or_else(|error| panic!("{name}: native decoding: {error}"))
        .validate(converted.assets())
        .unwrap_or_else(|error| panic!("{name}: native validation: {error}"));
    assert_eq!(&restored, converted.document(), "{name}");
    assert_eq!(
        SemanticProjectDigest::of(&restored).unwrap(),
        SemanticProjectDigest::of(converted.document()).unwrap(),
        "{name}"
    );
    converted
        .report()
        .verify_candidate(&restored)
        .unwrap_or_else(|error| panic!("{name}: round-trip report: {error}"));
    println!(
        "{name}: report_entries={}",
        converted.report().entries().count()
    );
    converted
}

fn template_patch(template: GroupTemplate) -> Patch {
    let mut patch = Patch::new(&template.name);
    // Synthetic project fixture, not the GUI insertion path. Template-only
    // metadata is outside this embedded-group evidence scope.
    patch.groups.push(ModuleGroupState {
        id: GroupId(1),
        name: template.name,
        color: template.color,
        members: template
            .modules
            .iter()
            .map(|module| module.id.clone())
            .collect(),
        collapsed: false,
        position: Position::default(),
        exposed_inputs: template.exposed_inputs,
        exposed_outputs: template.exposed_outputs,
    });
    patch.modules = template.modules;
    patch.connections = template.connections;
    patch
}

#[test]
fn every_programmatic_patch_converts_as_project_and_round_trips_native_json() {
    let patches = example_patches();
    assert_eq!(patches.len(), 68, "update the programmatic patch inventory");
    let catalogue = Arc::new(Catalogue::builtin().unwrap());
    let mut names = BTreeSet::new();
    for patch in patches {
        assert!(names.insert(patch.name.clone()), "duplicate patch name");
        let _validated = check_project(patch, &catalogue);
    }
}

#[test]
fn every_builtin_has_direct_standalone_source_and_root_graph_decomposition() {
    use synth_project_v2::{authoring::AllocationAuthority, identity::AllocationState};
    use synth_v1_import::conversion::{
        graph_parts::{GraphConversionOutcome, InstrumentGraphTargets, convert_graph_parts},
        source::{
            ConversionSourceKind, JsonPointer, SourceDocument, SourceLimits,
            StandaloneSourceKind as Kind,
        },
    };
    let catalogue = Catalogue::builtin().unwrap();
    let mut inputs = Vec::new();
    let patches = example_patches();
    let groups = builtin_group_templates();
    assert_eq!(patches.len(), 68);
    assert_eq!(groups.len(), 12);
    for patch in patches {
        inputs.push((
            patch.name.clone(),
            Kind::Patch,
            serde_json::to_string(&patch).unwrap(),
        ));
    }
    for group in groups {
        inputs.push((
            group.name.clone(),
            Kind::GroupTemplate,
            serde_json::to_string(&group).unwrap(),
        ));
    }
    for (name, kind, text) in inputs {
        let source = Arc::new(
            SourceDocument::decode_standalone(
                Arc::from(text.as_str()),
                kind,
                SourceLimits {
                    envelope: FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100_000),
                    pointer_bytes: JsonPointerBytes::new(5_000_000),
                },
            )
            .unwrap_or_else(|error| panic!("{name}: direct source: {error}")),
        );
        assert_eq!(source.text(), text, "{name}");
        assert_eq!(source.kind(), ConversionSourceKind::Standalone(kind));
        for absent in ["file_type", "format", "instruments", "song", "seed"] {
            assert!(
                source.value(&JsonPointer::root().member(absent)).is_none(),
                "{name}: {absent}"
            );
        }
        assert!(
            source
                .value(&JsonPointer::root().member("modules"))
                .is_some(),
            "{name}"
        );
        let authority =
            AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([95; 16])));
        let mut allocation = authority.begin();
        let targets = InstrumentGraphTargets::new(
            allocation.allocate().unwrap(),
            allocation.allocate().unwrap(),
        )
        .unwrap();
        let conversion = convert_graph_parts(
            source,
            JsonPointer::root(),
            targets,
            &catalogue,
            allocation,
            conversion_limits::limits().instruments.graph,
        )
        .unwrap_or_else(|error| panic!("{name}: direct graph parts: {error}"));
        let GraphConversionOutcome::Retained { parts, .. } = conversion.outcome else {
            panic!("{name}: direct source graph unexpectedly omitted");
        };
        assert_eq!(parts.voice.id, targets.voice());
        assert_eq!(parts.effects.id, targets.effects());
        assert!(
            !parts.voice.nodes.is_empty() || !parts.effects.nodes.is_empty(),
            "{name}"
        );
        // Metadata, settings, group interfaces, final reports, package admission
        // and compile qualification belong to the enclosing standalone converter.
    }
}

#[test]
fn every_programmatic_group_converts_with_members_and_explicit_port_dispositions() {
    let templates = builtin_group_templates();
    assert_eq!(
        templates.len(),
        12,
        "update the programmatic group inventory"
    );
    let catalogue = Arc::new(Catalogue::builtin().unwrap());
    let mut names = BTreeSet::new();
    for template in templates {
        assert!(
            names.insert(template.name.clone()),
            "duplicate template name"
        );
        let expected_name = template.name.clone();
        let expected_members = template.modules.len();
        // These built-in effect boundaries name ports absent from the frozen
        // V1 descriptor. Pin their explicit losses rather than claiming parity.
        let omitted: (&[usize], &[usize]) = match expected_name.as_str() {
            "Chorus + Reverb" | "Delay + Reverb" => (&[0, 1], &[0, 1]),
            "Distortion + EQ" => (&[0], &[0]),
            _ => (&[], &[]),
        };
        let expected_inputs: Vec<_> = template
            .exposed_inputs
            .iter()
            .enumerate()
            .filter(|(index, _)| !omitted.0.contains(index))
            .map(|(_, port)| port.label.clone())
            .collect();
        let expected_outputs: Vec<_> = template
            .exposed_outputs
            .iter()
            .enumerate()
            .filter(|(index, _)| !omitted.1.contains(index))
            .map(|(_, port)| port.label.clone())
            .collect();
        let mut expected_losses = BTreeSet::new();
        let mut expected_dependent_losses = BTreeSet::new();
        for (field, ports, indices) in [
            ("exposed_inputs", &template.exposed_inputs, omitted.0),
            ("exposed_outputs", &template.exposed_outputs, omitted.1),
        ] {
            for index in indices {
                let path = format!("/instruments/0/patch/groups/0/{field}/{index}");
                let original = serde_json::to_value(&ports[*index]).unwrap();
                expected_losses.insert((path.clone(), original.to_string()));
                // ExposedPort has three scalar fields. Each is discarded with
                // its invalid parent port and must have its own dependent row.
                for (key, value) in original.as_object().unwrap() {
                    assert!(!value.is_object() && !value.is_array());
                    expected_dependent_losses.insert((format!("{path}/{key}"), value.to_string()));
                }
            }
        }
        let converted = check_project(template_patch(template), &catalogue);
        if expected_name == "AM Synthesis" {
            let member = converted
                .report()
                .entries()
                .find(|row| row.path().as_str() == "/instruments/0/patch/groups/0/members/2")
                .unwrap();
            assert!(!matches!(member.action(), ReportAction::Omitted { .. }));
            assert_eq!(member.original(), Some("\"rng-1\""));
        }
        let mut losses = BTreeSet::new();
        let mut dependent_losses = BTreeSet::new();
        for row in converted
            .report()
            .entries()
            .filter(|row| row.path().as_str().contains("/groups/0/exposed_"))
        {
            if let ReportAction::Omitted { reason } = row.action() {
                let target = match reason {
                    Omission::InvalidTopology => &mut losses,
                    Omission::DependentOmission => &mut dependent_losses,
                    _ => panic!("{expected_name}: unexpected exposed-port loss {reason:?}"),
                };
                let original: serde_json::Value =
                    serde_json::from_str(row.original().unwrap()).unwrap();
                target.insert((row.path().as_str().to_owned(), original.to_string()));
            }
        }
        assert_eq!(losses, expected_losses, "{expected_name}");
        assert_eq!(
            dependent_losses, expected_dependent_losses,
            "{expected_name}"
        );
        let groups: Vec<_> = converted
            .document()
            .data()
            .editor
            .layouts
            .iter()
            .flat_map(|layout| &layout.groups)
            .collect();
        assert_eq!(groups.len(), 1, "{expected_name}");
        let group = groups[0];
        assert_eq!(group.name, expected_name);
        assert_eq!(group.members.len(), expected_members, "{expected_name}");
        oracle::check_group_ports(&converted, group, &expected_name);
        assert_eq!(
            group
                .inputs
                .iter()
                .map(|port| &port.label)
                .collect::<Vec<_>>(),
            expected_inputs.iter().collect::<Vec<_>>(),
            "{expected_name}"
        );
        assert_eq!(
            group
                .outputs
                .iter()
                .map(|port| &port.label)
                .collect::<Vec<_>>(),
            expected_outputs.iter().collect::<Vec<_>>(),
            "{expected_name}"
        );
    }
}

#[test]
fn every_programmatic_patch_constructs_an_actual_standalone_preset() {
    assert_eq!(converted_programmatic_presets().len(), 68);
}
#[path = "support/captured_builtin_conversion.rs"]
mod captured_builtin_conversion;

#[test]
fn every_programmatic_owner_constructs_a_complete_captured_package_and_report() {
    assert_eq!(converted_programmatic_presets_with_capture(true).len(), 68);
    assert_eq!(
        converted_programmatic_templates_with_capture(true).len(),
        12
    );
}

fn converted_programmatic_presets() -> Vec<(
    String,
    Arc<synth_project_v2::format::package::ValidatedPackage>,
)> {
    converted_programmatic_presets_with_capture(false)
}
fn converted_programmatic_presets_with_capture(
    captured: bool,
) -> Vec<(
    String,
    Arc<synth_project_v2::format::package::ValidatedPackage>,
)> {
    use synth_project_v2::{
        document::{ChannelMix, InstrumentCategory, PerformanceSettings},
        format::package::ValidatedPackage,
        standalone::PresetContent,
        values::LinearGain,
    };
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::{
                connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
            },
            saved_metadata::SavedMetadataTagCount,
            saved_modules::SavedModuleCount,
        },
        conversion::{
            graph_parts::GraphSourceLimits,
            project::*,
            report::*,
            source::{SourceDocument, SourceLimits, StandaloneSourceKind},
            standalone::*,
        },
    };
    fn creation() -> StandalonePresetCreation {
        let performance: PerformanceSettings = serde_json::from_value(serde_json::json!({
            "midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":8,
            "allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,
            "unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,
            "tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null
        })).unwrap();
        let mix: ChannelMix =
            serde_json::from_str(r#"{"volume":1.0,"pan":0.0,"mute":false}"#).unwrap();
        let unity = LinearGain::try_from(synth_core_v2::Gain::UNITY).unwrap();
        StandalonePresetCreation {
            description: String::new(),
            category: InstrumentCategory::Uncategorized,
            color: None,
            performance,
            mix,
            trim: unity,
            output_trim: unity,
        }
    }
    let fields = SourceRecordFieldCount::new(100);
    let limits = StandalonePresetLimits {
        fields,
        tags: SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(1000),
            connections: LegacyConnectionCount::new(5000),
        },
        effect_order: LegacyEffectOrderCount::new(1000),
        groups: ProjectGroupLimits {
            fields,
            groups: ProjectGroupCount::new(1000),
            members: ProjectGroupMemberCount::new(1000),
            ports: ProjectExposedPortCount::new(1000),
        },
        report: ReportLimits {
            entries: ReportEntries::new(100_000),
            encoded_bytes: ReportBytes::new(20_000_000),
            native_capture_bytes: ReportBytes::new(20_000_000),
            native_index_values: JsonValueCount::new(1_000_000),
            native_index_pointer_bytes: JsonPointerBytes::new(20_000_000),
        },
    };
    let patches = example_patches();
    assert_eq!(patches.len(), 68);
    let catalogue = Catalogue::builtin().unwrap();
    let mut packages = Vec::new();
    for patch in patches {
        let text = serde_json::to_string(&patch).unwrap();
        let source_value: serde_json::Value = serde_json::from_str(&text).unwrap();
        let source = Arc::new(
            SourceDocument::decode_standalone(
                Arc::from(text),
                StandaloneSourceKind::Patch,
                SourceLimits {
                    envelope: FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100_000),
                    pointer_bytes: JsonPointerBytes::new(5_000_000),
                },
            )
            .unwrap(),
        );
        let converted = if captured {
            convert_captured_standalone_preset(
                captured_builtin_conversion::capture(
                    StandaloneSourceKind::Patch,
                    source.text().as_bytes(),
                ),
                ProjectNamespace::from_bytes([98; 16]),
                creation(),
                &catalogue,
                CapturedPresetLimits {
                    owner: limits,
                    library: captured_builtin_conversion::library_limits(),
                    sampler: captured_builtin_conversion::sampler_limits(),
                },
            )
        } else {
            convert_standalone_preset(
                source,
                ProjectNamespace::from_bytes([98; 16]),
                creation(),
                &catalogue,
                limits,
            )
        }
        .unwrap_or_else(|error| panic!("{} (captured={captured}): {error}", patch.name));
        let ValidatedPackage::Preset(preset) = &converted.package else {
            panic!("preset");
        };
        let PresetContent::Instrument(instrument) = &preset.body().content else {
            panic!("instrument");
        };
        assert_eq!(instrument.name, patch.name);
        assert_eq!(instrument.patch.metadata.name, patch.name);
        assert_eq!(preset.body().source_context, None);
        assert_eq!(preset.assets().iter().count(), 0);
        let encoded = converted.package.encode(FormatReadLimits::DEFAULT).unwrap();
        let restored = archive_round_trip(&converted.package);
        assert_eq!(encoded, restored.encode(FormatReadLimits::DEFAULT).unwrap());
        converted.report.verify_package(&restored).unwrap();
        check_standalone_dispositions(&source_value, &converted.report, &patch.name);
        packages.push((patch.name, Arc::new(restored)));
    }
    packages
}

fn archive_round_trip(
    package: &synth_project_v2::format::package::ValidatedPackage,
) -> synth_project_v2::format::package::ValidatedPackage {
    use synth_project_v2::archive::{ArchiveLimits, decode_package, encode_package};
    let mut archive = std::io::Cursor::new(Vec::new());
    encode_package(&mut archive, package, ArchiveLimits::DEFAULT).unwrap();
    decode_package(&mut archive, ArchiveLimits::DEFAULT).unwrap()
}

fn check_standalone_dispositions(
    source_value: &serde_json::Value,
    report: &synth_v1_import::conversion::report::ConversionReport,
    name: &str,
) {
    fn leaves(value: &serde_json::Value, path: String, result: &mut Vec<String>) {
        match value {
            serde_json::Value::Object(fields) if !fields.is_empty() => {
                for (key, child) in fields {
                    leaves(
                        child,
                        format!("{path}/{}", key.replace('~', "~0").replace('/', "~1")),
                        result,
                    );
                }
            }
            serde_json::Value::Array(values) if !values.is_empty() => {
                for (index, child) in values.iter().enumerate() {
                    leaves(child, format!("{path}/{index}"), result);
                }
            }
            _ => result.push(path),
        }
    }

    let mut paths = Vec::new();
    leaves(source_value, String::new(), &mut paths);
    let rows: Vec<_> = report.entries().collect();
    let uncovered: Vec<_> = paths
        .iter()
        .filter(|path| {
            !rows.iter().any(|row| {
                row.path().as_str() == *path
                    || (matches!(row.action(), ReportAction::Omitted { .. })
                        && path.starts_with(&format!("{}/", row.path().as_str())))
            })
        })
        .collect();
    assert!(
        uncovered.is_empty(),
        "{name}: standalone leaves without dispositions: {uncovered:?}"
    );
}

#[test]
fn every_programmatic_group_constructs_an_actual_unhosted_template() {
    assert_eq!(converted_programmatic_templates().len(), 12);
}

fn converted_programmatic_templates() -> Vec<(
    String,
    Arc<synth_project_v2::format::package::ValidatedPackage>,
)> {
    converted_programmatic_templates_with_capture(false)
}
fn converted_programmatic_templates_with_capture(
    captured: bool,
) -> Vec<(
    String,
    Arc<synth_project_v2::format::package::ValidatedPackage>,
)> {
    use synth_project_v2::{
        editor::CanvasPosition, format::package::ValidatedPackage, standalone::TemplateOrigin,
        values::CanvasCoordinate,
    };
    use synth_v1_import::{
        authoring::{
            copy::legacy_modules::connections::LegacyConnectionCount,
            saved_metadata::SavedMetadataTagCount, saved_modules::SavedModuleCount,
        },
        conversion::{
            graph_parts::GraphSourceLimits,
            project::{ProjectExposedPortCount, SourceRecordFieldCount},
            report::*,
            source::{SourceDocument, SourceLimits, StandaloneSourceKind},
            standalone::*,
        },
    };
    let templates = builtin_group_templates();
    assert_eq!(templates.len(), 12);
    let catalogue = Catalogue::builtin().unwrap();
    let creation = StandaloneTemplateCreation {
        position: CanvasPosition {
            x: CanvasCoordinate::try_from(0.0).unwrap(),
            y: CanvasCoordinate::try_from(0.0).unwrap(),
        },
        collapsed: false,
    };
    let limits = StandaloneTemplateLimits {
        fields: SourceRecordFieldCount::new(100),
        tags: SavedMetadataTagCount::new(100),
        graph: GraphSourceLimits {
            modules: SavedModuleCount::new(1000),
            connections: LegacyConnectionCount::new(5000),
        },
        ports: ProjectExposedPortCount::new(1000),
        report: ReportLimits {
            entries: ReportEntries::new(100_000),
            encoded_bytes: ReportBytes::new(20_000_000),
            native_capture_bytes: ReportBytes::new(20_000_000),
            native_index_values: JsonValueCount::new(1_000_000),
            native_index_pointer_bytes: JsonPointerBytes::new(20_000_000),
        },
    };
    let mut packages = Vec::new();
    for original in templates {
        let text = serde_json::to_string(&original).unwrap();
        let source_value = serde_json::from_str(&text).unwrap();
        let source = Arc::new(
            SourceDocument::decode_standalone(
                Arc::from(text),
                StandaloneSourceKind::GroupTemplate,
                SourceLimits {
                    envelope: FormatReadLimits::DEFAULT,
                    values: JsonValueCount::new(100_000),
                    pointer_bytes: JsonPointerBytes::new(5_000_000),
                },
            )
            .unwrap(),
        );
        let converted = if captured {
            convert_captured_standalone_template(
                captured_builtin_conversion::capture(
                    StandaloneSourceKind::GroupTemplate,
                    source.text().as_bytes(),
                ),
                ProjectNamespace::from_bytes([99; 16]),
                creation,
                &catalogue,
                CapturedTemplateLimits {
                    owner: limits,
                    library: captured_builtin_conversion::library_limits(),
                    sampler: captured_builtin_conversion::sampler_limits(),
                },
            )
        } else {
            convert_standalone_template(
                source,
                ProjectNamespace::from_bytes([99; 16]),
                creation,
                &catalogue,
                limits,
            )
        }
        .unwrap_or_else(|error| panic!("{} (captured={captured}): {error}", original.name));
        let ValidatedPackage::Template(template) = &converted.package else {
            panic!("template");
        };
        let body = template.body();
        assert_eq!(body.source_context, None);
        assert!(matches!(body.origin, TemplateOrigin::Unhosted {}));
        assert!(body.graph.output.is_none());
        assert!(body.layout.viewport.is_none());
        assert_eq!(body.metadata.name, original.name);
        assert_eq!(body.metadata.author_text, original.author);
        assert_eq!(body.metadata.description, original.description);
        assert_eq!(
            serde_json::to_value(body.metadata.category).unwrap(),
            serde_json::to_value(original.category).unwrap()
        );
        assert_eq!(body.metadata.tags, original.tags);
        assert_eq!(body.layout.groups.len(), 1);
        assert_eq!(body.layout.groups[0].members.len(), body.graph.nodes.len());
        assert_eq!(body.layout.groups[0].name, body.metadata.name);
        assert_eq!(body.layout.groups[0].color, body.metadata.color);
        let encoded = converted.package.encode(FormatReadLimits::DEFAULT).unwrap();
        let restored = archive_round_trip(&converted.package);
        assert_eq!(encoded, restored.encode(FormatReadLimits::DEFAULT).unwrap());
        assert_eq!(
            converted.package.semantic_digest().unwrap(),
            restored.semantic_digest().unwrap()
        );
        converted.report.verify_package(&restored).unwrap();
        check_standalone_dispositions(&source_value, &converted.report, &original.name);
        packages.push((original.name, Arc::new(restored)));
    }
    packages
}

#[path = "../../synth_project_v2/tests/support/native_package_runtime_protocol.rs"]
mod runtime_protocol;

#[test]
fn actual_native_preset_packages_compile_or_name_their_development_host_exclusion() {
    use runtime_protocol::*;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let task = tempfile::Builder::new()
        .prefix("pertylizer-native-preset-runtime-")
        .tempdir()
        .unwrap();
    let input_path = task.path().join("input.json");
    let output_path = task.path().join("outcomes.json");
    let packages = converted_programmatic_presets();
    let input = ProbeInput {
        format: ProbeFormat::NativeInstrumentsV2,
        host: ProbeHost::Native12TetStereo44100A4,
        cases: packages
            .iter()
            .map(|(name, package)| ProbeCase {
                name: name.clone(),
                native_json: package.encode(FormatReadLimits::DEFAULT).unwrap(),
            })
            .collect(),
    };
    std::fs::write(&input_path, serde_json::to_vec(&input).unwrap()).unwrap();
    let parent_target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "test",
            "--locked",
            "--offline",
            "-p",
            "synth_project_v2",
            "--test",
            "sampler_runtime_bridge",
            "standalone_runtime_probe::qualify_actual_native_instrument_packages",
            "--",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env(
            "CARGO_TARGET_DIR",
            parent_target.join("standalone-runtime-qualification"),
        )
        .env("PERTYLIZER_NATIVE_PRESET_PROBE_INPUT", &input_path)
        .env("PERTYLIZER_NATIVE_PRESET_PROBE_OUTPUT", &output_path)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "native runtime probe failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("test result: ok. 1 passed; 0 failed; 0 ignored")
    );
    let result: ProbeOutput =
        serde_json::from_slice(&std::fs::read(&output_path).unwrap()).unwrap();
    assert_eq!(result.format, input.format);
    assert_eq!(result.host, input.host);
    assert!(result.positive_control.maximum_absolute_sample > 0.0);
    assert_eq!(result.cases.len(), 68);
    let mut names = BTreeSet::new();
    for row in &result.cases {
        assert!(names.insert(row.name.clone()));
        let (_, package) = packages.iter().find(|(name, _)| name == &row.name).unwrap();
        assert_eq!(
            row.package_digest,
            package.semantic_digest().unwrap().bytes()
        );
        if let ProbeOutcome::Compiled(compiled) = &row.outcome {
            use synth_project_v2::{
                document::StealingStrategy, format::package::ValidatedPackage,
                standalone::PresetContent,
            };
            let ValidatedPackage::Preset(preset) = package.as_ref() else {
                panic!("expected instrument preset")
            };
            let PresetContent::Instrument(instrument) = &preset.body().content else {
                panic!("expected source instrument")
            };
            let expected = match instrument.performance.stealing_strategy {
                StealingStrategy::Quietest => Some(OldestEligibleChoice::Quietest),
                StealingStrategy::LowestPriority => Some(OldestEligibleChoice::LowestPriority),
                StealingStrategy::None | StealingStrategy::Oldest | StealingStrategy::SameNote => {
                    None
                }
            }
            .map(|choice| (instrument.id, choice));
            let reported = compiled.dispositions.iter().find_map(|entry| match entry {
                RuntimeDisposition::OldestEligibleStealing { source, authored } => {
                    Some((*source, *authored))
                }
                _ => None,
            });
            assert_eq!(
                reported, expected,
                "source stealing policy for {}",
                row.name
            );
        }
        println!("{}: {:?}", row.name, row.outcome);
    }
    let expected: ProbeOutput = serde_json::from_str(include_str!(
        "fixtures/native_preset_runtime_inventory.json"
    ))
    .unwrap();
    assert_eq!(
        runtime_qualification_scope(&result),
        runtime_qualification_scope(&expected),
        "native preset runtime scope changed; investigate and independently review the inventory"
    );
}

/// Audio peaks are observations, not V1 parity or cross-platform golden values.
/// Every identity, digest, refusal and normalized disposition remains compared.
fn runtime_qualification_scope(result: &runtime_protocol::ProbeOutput) -> serde_json::Value {
    let mut scope = serde_json::to_value(result).unwrap();
    scope["positive_control"]["maximum_absolute_sample"] = serde_json::json!(0.0);
    for case in scope["cases"].as_array_mut().unwrap() {
        if case["outcome"]["status"] == "compiled" {
            case["outcome"]["maximum_absolute_sample"] = serde_json::json!(0.0);
        }
    }
    scope
}

#[path = "../../synth_project_v2/tests/support/native_template_runtime_protocol.rs"]
mod template_runtime_protocol;

/// Curated host policy, never inferred from category, display order or topology.
/// Decimal strings are serialization input to the actual typed package-local IDs.
fn explicit_template_runtime_host(name: &str) -> template_runtime_protocol::TemplateRuntimeHost {
    use serde_json::json;
    let endpoint = |node: &str, port: &str| json!({"node":node,"port":port});
    let host = match name {
        "Basic Synth Voice" | "FM Pair" | "Subtractive 101" => {
            json!({"kind":"patch_output","output":endpoint("6","out")})
        }
        "Dual Oscillator Voice" => json!({"kind":"patch_output","output":endpoint("8","out")}),
        "AM Synthesis" => json!({"kind":"patch_output","output":endpoint("8","out")}),
        "Chorus + Reverb" | "Delay + Reverb" | "Distortion + EQ" => {
            json!({"kind":"channel_end","order":["4","5"]})
        }
        "Filter Sweep" => {
            json!({"kind":"filter_input","input":endpoint("4","in"),"output":endpoint("4","out")})
        }
        "Vibrato LFO" | "Slow Modulation" => {
            json!({"kind":"modulated_filter","source":endpoint("4","out")})
        }
        "Dual Envelope" => {
            json!({"kind":"dual_envelope","first":endpoint("4","out"),"second":endpoint("5","out")})
        }
        _ => {
            panic!("template needs an independently reviewed explicit native runtime host: {name}")
        }
    };
    serde_json::from_value(host).unwrap()
}

#[test]
fn actual_native_template_packages_compile_or_name_their_explicit_host_exclusion() {
    use template_runtime_protocol::*;
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .parent()
        .unwrap();
    let task = tempfile::Builder::new()
        .prefix("pertylizer-native-template-runtime-")
        .tempdir()
        .unwrap();
    let input_path = task.path().join("input.json");
    let output_path = task.path().join("outcomes.json");
    let packages = converted_programmatic_templates();
    let input = TemplateProbeInput {
        format: TemplateProbeFormat::NativeTemplatesV2,
        host: TemplateBaseHost::Native12TetStereo44100A4,
        cases: packages
            .iter()
            .map(|(name, package)| TemplateProbeCase {
                name: name.clone(),
                host: explicit_template_runtime_host(name),
                native_json: package.encode(FormatReadLimits::DEFAULT).unwrap(),
            })
            .collect(),
    };
    std::fs::write(&input_path, serde_json::to_vec(&input).unwrap()).unwrap();
    let parent_target = std::env::var_os("CARGO_TARGET_DIR")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| root.join("target"));
    let output = std::process::Command::new(env!("CARGO"))
        .args([
            "test",
            "--locked",
            "--offline",
            "-p",
            "synth_project_v2",
            "--test",
            "sampler_runtime_bridge",
            "standalone_template_runtime_probe::qualify_actual_native_template_packages",
            "--",
            "--exact",
            "--ignored",
            "--nocapture",
        ])
        .env(
            "CARGO_TARGET_DIR",
            parent_target.join("standalone-runtime-qualification"),
        )
        .env("PERTYLIZER_NATIVE_TEMPLATE_PROBE_INPUT", &input_path)
        .env("PERTYLIZER_NATIVE_TEMPLATE_PROBE_OUTPUT", &output_path)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "native template runtime probe failed:\n{}\n{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(
        String::from_utf8_lossy(&output.stdout)
            .contains("test result: ok. 1 passed; 0 failed; 0 ignored")
    );
    let result: TemplateProbeOutput =
        serde_json::from_slice(&std::fs::read(&output_path).unwrap()).unwrap();
    assert_eq!(result.format, input.format);
    assert_eq!(result.host, input.host);
    assert_eq!(result.controls.len(), 5);
    assert_eq!(result.cases.len(), 12);
    for control in &result.controls {
        assert!(control.compiled.maximum_absolute_sample > 0.0);
        check_template_compiled_observations(&control.compiled, &control.host);
    }
    let mut names = BTreeSet::new();
    for row in &result.cases {
        assert!(names.insert(row.name.clone()));
        let (_, package) = packages.iter().find(|(name, _)| name == &row.name).unwrap();
        assert_eq!(
            row.package_digest,
            package.semantic_digest().unwrap().bytes()
        );
        assert_eq!(row.host, explicit_template_runtime_host(&row.name));
        if let TemplateRuntimeOutcome::Compiled(compiled) = &row.outcome {
            check_template_compiled_observations(compiled, &row.host);
        }
        println!("{}: {:?}", row.name, row.outcome);
    }
    let expected: TemplateProbeOutput = serde_json::from_str(include_str!(
        "fixtures/native_template_runtime_inventory.json"
    ))
    .unwrap();
    assert_eq!(
        template_runtime_qualification_scope(&result),
        template_runtime_qualification_scope(&expected),
        "native template host/runtime scope changed; investigate and independently review the inventory"
    );
}

fn template_runtime_qualification_scope(
    result: &template_runtime_protocol::TemplateProbeOutput,
) -> serde_json::Value {
    fn observations(scope: &mut serde_json::Value) {
        scope["maximum_absolute_sample"] = serde_json::json!(0.0);
        if let Some(influence) = scope["influence"].get_mut("filter_modulation") {
            influence["maximum_absolute_difference"] = serde_json::json!(0.0);
        }
    }
    let mut scope = serde_json::to_value(result).unwrap();
    for control in scope["controls"].as_array_mut().unwrap() {
        observations(&mut control["compiled"]);
    }
    for case in scope["cases"].as_array_mut().unwrap() {
        if let Some(compiled) = case["outcome"].get_mut("compiled") {
            observations(compiled);
        }
    }
    scope
}

fn check_template_compiled_observations(
    compiled: &template_runtime_protocol::TemplateCompiled,
    host: &template_runtime_protocol::TemplateRuntimeHost,
) {
    use template_runtime_protocol::{TemplateInfluence as I, TemplateRuntimeHost as H};
    assert!(compiled.authored_template_nodes > 0 && compiled.rendered_frames > 0);
    assert!(
        compiled.maximum_absolute_sample.is_finite() && compiled.maximum_absolute_sample >= 0.0
    );
    match (&compiled.influence, host) {
        (
            I::FilterModulation {
                slot_amount,
                depth_semitones,
                compared_frames,
                maximum_absolute_difference,
                ..
            },
            H::ModulatedFilter { .. },
        ) => {
            assert_eq!(
                *slot_amount,
                synth_project_v2::values::BipolarAmount::try_from(0.25).unwrap()
            );
            assert_eq!(*depth_semitones, 12.0);
            assert_eq!(*compared_frames, compiled.rendered_frames);
            assert!(
                maximum_absolute_difference.is_finite() && *maximum_absolute_difference > 0.000001
            );
        }
        (I::NotCompared, H::ModulatedFilter { .. }) | (I::FilterModulation { .. }, _) => {
            panic!("host and actual modulation influence disagree")
        }
        (I::NotCompared, _) => {}
    }
}

#[test]
fn native_template_runtime_receipt_preserves_closed_typed_amounts() {
    use template_runtime_protocol::TemplateProbeOutput;
    let text = include_str!("fixtures/native_template_runtime_inventory.json");
    let decoded: TemplateProbeOutput = serde_json::from_str(text).unwrap();
    let round_trip: TemplateProbeOutput =
        serde_json::from_str(&serde_json::to_string(&decoded).unwrap()).unwrap();
    assert_eq!(
        template_runtime_qualification_scope(&decoded),
        template_runtime_qualification_scope(&round_trip)
    );
    let invalid = text.replace(
        "\"slot_amount\":0.25",
        "\"slot_amount\":1.0000000000000000000001",
    );
    assert_ne!(invalid, text);
    assert!(
        serde_json::from_str::<TemplateProbeOutput>(&invalid).is_err(),
        "exact out-of-domain token must not round into an accepted native bipolar amount"
    );
    let mut unknown: serde_json::Value = serde_json::from_str(text).unwrap();
    unknown["controls"][3]["compiled"]["influence"]["filter_modulation"]["unreported"] =
        serde_json::json!(true);
    assert!(serde_json::from_str::<TemplateProbeOutput>(&unknown.to_string()).is_err());
    let mut missing: serde_json::Value = serde_json::from_str(text).unwrap();
    missing["controls"][3]["compiled"]["influence"]["filter_modulation"]
        .as_object_mut()
        .unwrap()
        .remove("slot_amount")
        .unwrap();
    assert!(serde_json::from_str::<TemplateProbeOutput>(&missing.to_string()).is_err());
}

#[test]
fn v2_probe_receipts_preserve_only_qualified_stealing_choices() {
    use runtime_protocol::{ProbeInput, ProbeOutput, RuntimeDisposition};
    use serde_json::{Value, json};
    use template_runtime_protocol::{
        TemplateProbeInput, TemplateProbeOutput, TemplateRuntimeDisposition,
    };

    let quiet = json!({"kind":"oldest_eligible_stealing","source":"7","authored":"quietest"});
    let mut priority = quiet.clone();
    priority["authored"] = json!("lowest_priority");
    // The same scope is nested inside the template compiler disposition.
    let wrapper = |scope: &Value| json!({"kind":"compiler","scope":scope});
    let mut preset: Vec<RuntimeDisposition> =
        serde_json::from_value(json!([priority, quiet])).unwrap();
    let mut template: Vec<TemplateRuntimeDisposition> =
        serde_json::from_value(json!([wrapper(&priority), wrapper(&quiet)])).unwrap();
    preset.sort();
    template.sort();
    assert_eq!(
        serde_json::to_value(preset).unwrap(),
        json!([quiet, priority])
    );
    assert_eq!(
        serde_json::to_value(template).unwrap(),
        json!([wrapper(&quiet), wrapper(&priority)])
    );

    for bad in [
        json!({"kind":"oldest_eligible_stealing","authored":"quietest"}),
        json!({"kind":"oldest_eligible_stealing","source":"7"}),
        json!({"kind":"oldest_eligible_stealing","source":"7","authored":"oldest"}),
        json!({"kind":"quietest_eligible_stealing","source":"7","authored":"quietest"}),
        json!({"kind":"oldest_eligible_stealing","source":"7","authored":"quietest","extra":0}),
    ] {
        assert!(serde_json::from_value::<RuntimeDisposition>(bad.clone()).is_err());
        assert!(serde_json::from_value::<TemplateRuntimeDisposition>(wrapper(&bad)).is_err());
    }
    let input = |format| json!({"format":format,"host":"native_12tet_120bpm_seed42_unity_master_stereo_44100_a4","cases":[]});
    assert!(
        serde_json::from_value::<ProbeInput>(input(
            "pertylizer.native_instrument_runtime_probe.v1"
        ))
        .is_err()
    );
    assert!(
        serde_json::from_value::<TemplateProbeInput>(input(
            "pertylizer.native_template_runtime_probe.v1"
        ))
        .is_err()
    );
    let mut duplicate: Value = serde_json::from_str(include_str!(
        "fixtures/native_preset_runtime_inventory.json"
    ))
    .unwrap();
    duplicate["positive_control"]["dispositions"] = json!([quiet, priority]);
    let error = serde_json::from_value::<ProbeOutput>(duplicate).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("preset has only one instrument stealing choice")
    );
    let mut forged: Value = serde_json::from_str(include_str!(
        "fixtures/native_template_runtime_inventory.json"
    ))
    .unwrap();
    forged["controls"][0]["compiled"]["dispositions"] = json!([wrapper(&quiet)]);
    let error = serde_json::from_value::<TemplateProbeOutput>(forged).unwrap_err();
    assert!(
        error
            .to_string()
            .contains("unhosted template owns no source instrument")
    );
    let preset = include_str!("fixtures/native_preset_runtime_inventory.json");
    let template = include_str!("fixtures/native_template_runtime_inventory.json");
    assert!(
        serde_json::from_str::<ProbeOutput>(
            &preset.replace("runtime_probe.v2", "runtime_probe.v1")
        )
        .is_err()
    );
    assert!(
        serde_json::from_str::<TemplateProbeOutput>(
            &template.replace("runtime_probe.v2", "runtime_probe.v1")
        )
        .is_err()
    );
}
