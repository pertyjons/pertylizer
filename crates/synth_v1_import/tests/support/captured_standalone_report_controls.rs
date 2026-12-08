//! End-to-end captured source/package/report controls, not synthetic projects.
use super::*;
use synth_project_v2::format::package::{DecodedPackage, ValidatedPackage};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::{
            connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
        },
        saved_metadata::SavedMetadataTagCount,
        saved_modules::SavedModuleCount,
    },
    conversion::{graph_parts::GraphSourceLimits, project::*, report::*, standalone::*},
};

fn report_limits() -> ReportLimits {
    ReportLimits {
        entries: ReportEntries::new(10000),
        encoded_bytes: ReportBytes::new(1_000_000),
        native_capture_bytes: ReportBytes::new(1_000_000),
        native_index_values: JsonValueCount::new(100000),
        native_index_pointer_bytes: JsonPointerBytes::new(1_000_000),
    }
}
fn preset_limits() -> CapturedPresetLimits {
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
            report: report_limits(),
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
fn template_limits() -> CapturedTemplateLimits {
    let limits = preset_limits();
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
    }
}
fn creation() -> StandalonePresetCreation {
    StandalonePresetCreation { description: "Caller creation input".into(), category: serde_json::from_str("\"keys\"").unwrap(), color: None,
        performance: serde_json::from_str(r#"{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,
            "max_voices":8,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,
            "unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},
            "preview_octave":0,"glide_override":null,"sidechain":null}"#).unwrap(),
        mix: serde_json::from_str(r#"{"volume":1.0,"pan":0.0,"mute":false}"#).unwrap(),
        trim: serde_json::from_str("1.0").unwrap(), output_trim: serde_json::from_str("1.0").unwrap() }
}
fn root(selected: u64) -> serde_json::Value {
    serde_json::json!({"name":"Captured source", "description":"Source description", "tags":["one"],
        "modules":[{"id":"sam-1","type":"sampler","position":{"x":1.0,"y":2.0},
            "parameters":{"sample_select":{"sample_id":7,"extra":{"nested":true}},
                "velocity_sensitivity":{"sample_id":selected},"level":0.25}},
            {"id":"amp-1","type":"amplifier","position":{"x":3.0,"y":4.0},"parameters":{}}],
        "connections":[{"from":["sam-1","out"],"to":["amp-1","in"]}],
        "extra":{"nested":[1,2]}})
}
fn pair(kind: StandaloneSourceKind, source: &serde_json::Value) -> Arc<StandaloneSamplerCapture> {
    let (capture, library, authority) = fixture_source(kind, source,
        &[("metadata.json", br#"{"samples":[{"id":7,"name":"Declared resource","sample_rate":48000,"channels":1,"frame_count":2,"root_note":48,"crop":null,"loop_region":null}]}"#)]);
    drop(library);
    drop(authority);
    capture
}
fn converted(
    kind: StandaloneSourceKind,
    capture: Arc<StandaloneSamplerCapture>,
) -> (ValidatedPackage, ConversionReport) {
    let catalogue = Catalogue::builtin().unwrap();
    let namespace = ProjectNamespace::from_bytes([186; 16]);
    match kind {
        StandaloneSourceKind::Patch => {
            let result = convert_captured_standalone_preset(
                capture,
                namespace,
                creation(),
                &catalogue,
                preset_limits(),
            )
            .unwrap();
            (result.package, result.report)
        }
        StandaloneSourceKind::GroupTemplate => {
            let result = convert_captured_standalone_template(
                capture,
                namespace,
                StandaloneTemplateCreation {
                    position: serde_json::from_str(r#"{"x":0.0,"y":0.0}"#).unwrap(),
                    collapsed: false,
                },
                &catalogue,
                template_limits(),
            )
            .unwrap();
            (result.package, result.report)
        }
    }
}

#[test]
fn captured_producers_return_exact_packages_and_two_scope_complete_reports() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        for selected in [0, 7, 8, 333] {
            let capture = pair(kind, &root(selected));
            let bytes = capture.source().primary().text().to_owned();
            let (package, report) = converted(kind, Arc::clone(&capture));
            report.verify_package(&package).unwrap();
            assert!(Arc::ptr_eq(report.standalone_capture().unwrap(), &capture));
            let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
            let exported = report.export_json().to_owned();
            assert_eq!(json["header"]["version"], 2);
            assert_eq!(json["header"]["source_captures"][0]["scope"], "standalone");
            assert_eq!(
                json["header"]["source_captures"][1]["scope"],
                "library_export"
            );
            assert_eq!(
                json["header"]["source_captures"][1]["source_version"],
                "1.0"
            );
            let rows = json["entries"].as_array().unwrap();
            assert!(rows.iter().all(|row| row["source_scope"].is_string()));
            let references: Vec<_> = rows
                .iter()
                .filter(|row| row["action"]["kind"] == "standalone_sampler_reference")
                .collect();
            assert_eq!(references.len(), 2);
            assert_eq!(
                references[0]["source_path"],
                "/modules/0/parameters/sample_select/sample_id"
            );
            assert_eq!(references[0]["source_scope"], "standalone");
            assert!(references[0]["action"]["final_binding"].is_null());
            assert_eq!(
                !references[1]["action"]["final_binding"].is_null(),
                selected != 333
            );
            if selected == 333 {
                assert!(
                    references
                        .iter()
                        .all(|row| row["action"]["assignment"] == "owner_omitted")
                );
            }
            let export = rows
                .iter()
                .find(|row| row["action"]["kind"] == "export_project_excluded")
                .unwrap();
            assert_eq!(export["source_scope"], "library_export");
            assert_eq!(export["source"]["kind"], "captured_document");
            assert!(export["source"].get("json").is_none());
            let maps = match &package {
                ValidatedPackage::Preset(preset) => preset.body().resources.sampling.maps(),
                ValidatedPackage::Template(template) => template.body().resources.sampling.maps(),
            };
            assert_eq!(maps.len(), usize::from(selected != 333));
            let encoded = package.encode(FormatReadLimits::DEFAULT).unwrap();
            let reopened = DecodedPackage::decode(&encoded, FormatReadLimits::DEFAULT)
                .unwrap()
                .validate(package.assets().clone())
                .unwrap();
            report.verify_package(&reopened).unwrap();
            assert_eq!(capture.source().primary().text(), bytes);
            drop(package);
            drop(reopened);
            drop(capture);
            assert_eq!(
                report
                    .standalone_capture()
                    .unwrap()
                    .source()
                    .primary()
                    .text(),
                bytes
            );
            assert_eq!(report.export_json(), exported);
        }
    }
}

#[test]
fn captured_report_byte_budget_refuses_one_below_its_exact_success_size() {
    let capture = pair(StandaloneSourceKind::Patch, &root(8));
    let (_, report) = converted(StandaloneSourceKind::Patch, Arc::clone(&capture));
    let mut limits = preset_limits();
    limits.owner.report.encoded_bytes = ReportBytes::new(report.export_json().len() - 1);
    let result = convert_captured_standalone_preset(
        capture,
        ProjectNamespace::from_bytes([186; 16]),
        creation(),
        &Catalogue::builtin().unwrap(),
        limits,
    );
    assert!(matches!(
        result,
        Err(StandalonePresetError::Report(ReportError::Budget))
    ));
}

#[test]
fn compound_repairs_ignored_fields_and_empty_values_have_explicit_dispositions() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        for case in 0..23 {
            eprintln!("compound control {kind:?} case {case}");
            let mut source = root(8);
            match case {
                0 => source["tags"] = serde_json::json!({"nested":[1]}),
                1 => source["modules"][0]["parameters"] = serde_json::json!([{"bad":1}]),
                2 => {
                    source["modules"][0]["parameters"] =
                        serde_json::json!({"sample_select":{"sample_id":{"bad":1}}})
                }
                3 => {
                    source["modules"][0]["parameters"] = serde_json::json!({"sample_select":{"sample_id":8},"unknown":{"nested":[1]}})
                }
                4 => {
                    source["modules"][1]["scripts"] =
                        serde_json::json!({"ignored":{"program":"out=1","nested":[1]}})
                }
                5 => source["modules"][1]["parameters"] = serde_json::json!({"level":{"bad":[1]}}),
                6 => source["tags"] = serde_json::json!([]),
                7 => source["name"] = serde_json::json!({"bad":[1]}),
                8 => source["tags"] = serde_json::json!("lead"),
                9 => source["tags"] = serde_json::json!(5),
                10 => source["modules"][1]["description"] = serde_json::json!({"a":1}),
                11 => source["modules"][1]["position"] = serde_json::json!({"x":[1],"y":2}),
                12 => source["modules"][0]["parameters"] = serde_json::json!({}),
                13 => {
                    source["settings"] = serde_json::json!({"octave_offset":{"bad":[1]},"effect_chain_order":{"bad":[1]}})
                }
                14 => {
                    source["groups"] = serde_json::json!([{"id":0,"name":{"bad":[1]},"color":"#12345678","members":["sam-1","amp-1"],"collapsed":{"bad":[1]},"position":{"x":0,"y":0},"exposed_inputs":[],"exposed_outputs":[]}])
                }
                15 => {
                    source["exposed_outputs"] =
                        serde_json::json!([{"module_id":"amp-1","port":"left","label":{"bad":[1]}}])
                }
                16 => source["groups"] = serde_json::json!({"bad":[1]}),
                17 => {
                    source["groups"] = serde_json::json!([{"id":0,"name":"Group","color":"#12345678","members":{"bad":[1]},"collapsed":false,"position":{"x":0,"y":0},"exposed_inputs":[],"exposed_outputs":[]}])
                }
                18 => source["exposed_outputs"] = serde_json::json!({"bad":[1]}),
                19 => source["modules"][0] = serde_json::json!(["sam-1", "sampler", [0, 0], ""]),
                20 => source["modules"].as_array_mut().unwrap().push(
                    serde_json::json!({"id":"mmx-1","type":"mod_matrix","parameters":[{"bad":1}]}),
                ),
                21 => source["tags"] = serde_json::json!([1]),
                22 => source["tags"] = serde_json::json!([{"a":1}]),
                _ => unreachable!(),
            }
            let capture = pair(kind, &source);
            let (package, report) = converted(kind, capture);
            report.verify_package(&package).unwrap();
            let json: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
            let rows = json["entries"].as_array().unwrap();
            if matches!(case, 0 | 8 | 9) {
                assert_eq!(
                    rows.iter()
                        .filter(|row| row["source_path"] == "/tags"
                            && row["action"]["kind"] == "omitted"
                            && row["action"]["reason"] == "invalid_value")
                        .count(),
                    1
                );
            }
            if case == 1 {
                assert_eq!(
                    rows.iter()
                        .filter(|row| row["source_path"] == "/modules/0/parameters"
                            && row["action"]["kind"] == "omitted"
                            && row["action"]["reason"] == "invalid_value")
                        .count(),
                    1
                );
            }
            if case == 12 {
                assert_eq!(
                    rows.iter()
                        .filter(|row| row["source_path"] == "/modules/0/parameters"
                            && row["action"]["kind"] == "empty_source_container")
                        .count(),
                    1
                );
            }
            if case == 19 {
                assert!(!rows.iter().any(|row| {
                    row["source_path"]
                        .as_str()
                        .unwrap()
                        .starts_with("/modules/0/")
                        && row["action"]["kind"] == "omitted"
                }));
            }
            if case == 20 {
                for path in ["/modules/2/parameters", "/modules/2/parameters/0/bad"] {
                    assert_eq!(
                        rows.iter()
                            .filter(|row| row["source_path"] == path
                                && row["action"]["kind"] == "omitted")
                            .count(),
                        1,
                        "{path}"
                    );
                }
            }
            if matches!(case, 21 | 22) {
                let path = if case == 21 { "/tags/0" } else { "/tags/0/a" };
                assert_eq!(
                    rows.iter()
                        .filter(
                            |row| row["source_path"] == path && row["action"]["kind"] == "omitted"
                        )
                        .count(),
                    1
                );
            }
            if case == 6 {
                assert!(
                    !json["entries"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|row| row["source_path"] == "/tags"
                            && row["action"]["kind"] == "omitted")
                );
            }
        }
    }
}

#[test]
fn metadata_defaults_never_mask_retained_salvaged_or_failed_resource_records() {
    let wav = wave();
    for (case, metadata) in [
        br#"{"samples":[{"id":8,"name":"kept","channels":[2],"root_note":48,"crop":{"start":0,"end":2},"loop_region":null}]}"#.as_slice(),
        br#"{"samples":[{"id":333,"name":"missing","crop":{"start":0,"end":2}},{"id":8,"name":"kept"}]}"#,
        br#"{"samples":[{"id":0,"name":"invalid","crop":{"start":0,"end":2}},{"id":8,"name":"kept"}]}"#,
        br#"{"samples":[[8,"positional",48000,1,2,48,null,null]]}"#,
        br#"{"samples":[]}"#,
        br#"{"samples":null}"#,
        br#"null"#,
        br#"{"samples":[{"id":9999,"name":"undeclared"},{"id":8,"name":"kept"}]}"#,
        br#"{"samples":[{"id":16777216,"name":"unused"},{"id":8,"name":"kept"}]}"#,
    ].into_iter().enumerate() {
        for kind in [StandaloneSourceKind::Patch, StandaloneSourceKind::GroupTemplate] {
            let (capture, library, authority) = fixture_source(kind, &root(8), &[("metadata.json", metadata),
                ("samples/333.wav", b"broken wave"), ("samples/+7.wav", &wav)]);
            drop(library); drop(authority);
            let (package, report) = converted(kind, capture);
            report.verify_package(&package).unwrap();
            let rows: serde_json::Value = serde_json::from_str(report.export_json()).unwrap();
            if case == 1 || case == 7 {
                let reason = if case == 1 { "dependent_omission" } else { "missing_asset" };
                assert!(rows["entries"].as_array().unwrap().iter().any(|row| row["source_document"] == "metadata.json" && row["source_path"] == "/samples/0" && row["action"]["reason"] == reason), "missing {reason} census disposition");
            }
            if case == 8 {
                assert!(rows["entries"].as_array().unwrap().iter().any(|row| row["source_document"] == "metadata.json" && row["source_path"] == "/samples/0" && row["action"]["kind"] == "resource_not_selected" && row["action"]["resource_kind"] == "metadata_record"));
            }
            assert!(!rows["entries"].as_array().unwrap().iter().any(|row|
                row["source_document"] == "metadata.json" && row["source_path"] == "" && row["action"]["kind"] == "resource_not_selected"));
        }
    }
}

#[test]
fn captured_owner_groups_interfaces_scripts_and_matrix_are_not_lost() {
    for kind in [
        StandaloneSourceKind::Patch,
        StandaloneSourceKind::GroupTemplate,
    ] {
        let mut source = root(8);
        source["modules"].as_array_mut().unwrap().extend([
            serde_json::json!({"id":"scr-1","type":"script","position":[5,6],"parameters":{},"scripts":{"1":"out = 0.5"}}),
            serde_json::json!({"id":"mmx-1","type":"mod_matrix","position":[7,8],"parameters":{"slot_1_source":"lfo-1.out","slot_1_dest":"sam-1.level"}}),
            serde_json::json!({"id":"lfo-1","type":"lfo","position":[9,10],"parameters":{}}),
        ]);
        match kind {
            StandaloneSourceKind::Patch => {
                source["groups"] = serde_json::json!([{"id":0,"name":"Source group","color":"#12345678",
                    "members":["sam-1","amp-1"],"collapsed":true,"position":[2,-3],"exposed_inputs":[],
                    "exposed_outputs":[{"label":"Output","module_id":"amp-1","port":"out"}]}]);
                source["settings"] = serde_json::json!({"octave_offset":-2,"master_volume":0.2,"glide_time":3,"bpm":132,"effect_chain_order":[]});
            }
            StandaloneSourceKind::GroupTemplate => {
                source["exposed_inputs"] = serde_json::json!([]);
                source["exposed_outputs"] =
                    serde_json::json!([{"label":"Output","module_id":"amp-1","port":"left"}]);
            }
        }
        let capture = pair(kind, &source);
        let (package, report) = converted(kind, capture);
        report.verify_package(&package).unwrap();
        let graph = match &package {
            ValidatedPackage::Preset(preset) => match &preset.body().content {
                synth_project_v2::standalone::PresetContent::Instrument(instrument) => {
                    &instrument.patch.graph
                }
                _ => panic!("instrument package"),
            },
            ValidatedPackage::Template(template) => &template.body().graph,
        };
        assert!(
            graph
                .nodes
                .iter()
                .any(|node| matches!(node.definition, NodeDefinition::Script(_)))
        );
        assert!(
            graph
                .nodes
                .iter()
                .any(|node| matches!(node.definition, NodeDefinition::ModMatrix(_)))
        );
        assert!(
            report
                .entries()
                .any(|entry| entry.path().as_str().starts_with("/modules/2/scripts"))
        );
        assert!(
            report
                .entries()
                .any(|entry| entry.path().as_str().starts_with("/modules/3/parameters"))
        );
    }
}

#[test]
fn every_report_resource_quota_has_an_exact_success_and_one_below_refusal() {
    let capture = pair(StandaloneSourceKind::Patch, &root(8));
    let catalogue = Catalogue::builtin().unwrap();
    for dimension in 0..5 {
        let attempt = |bound| {
            let mut limits = preset_limits();
            match dimension {
                0 => limits.owner.report.entries = ReportEntries::new(bound),
                1 => limits.owner.report.encoded_bytes = ReportBytes::new(bound),
                2 => limits.owner.report.native_capture_bytes = ReportBytes::new(bound),
                3 => limits.owner.report.native_index_values = JsonValueCount::new(bound),
                4 => limits.owner.report.native_index_pointer_bytes = JsonPointerBytes::new(bound),
                _ => unreachable!(),
            }
            convert_captured_standalone_preset(
                Arc::clone(&capture),
                ProjectNamespace::from_bytes([186; 16]),
                creation(),
                &catalogue,
                limits,
            )
        };
        let mut low = 0;
        let mut high = 1_000_000;
        assert!(attempt(high).is_ok());
        while low < high {
            let middle = low + (high - low) / 2;
            match attempt(middle) {
                Ok(_) => high = middle,
                Err(StandalonePresetError::Report(ReportError::Budget)) => low = middle + 1,
                Err(error) => panic!("unexpected quota error in dimension {dimension}: {error:?}"),
            }
        }
        assert!(low > 0, "quota dimension {dimension} must be charged");
        let exact = attempt(low).unwrap();
        exact.report.verify_package(&exact.package).unwrap();
        assert!(matches!(
            attempt(low - 1),
            Err(StandalonePresetError::Report(ReportError::Budget))
        ));
    }
}
