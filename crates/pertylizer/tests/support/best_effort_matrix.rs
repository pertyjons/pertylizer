//! Actual V1 root Matrix routing and Script knob controls for the converter.
use pertylizer::{
    patch::{ModuleBuilder, ParamValue, Patch},
    session::SynthSession,
};
use std::sync::Arc;
use synth_core::{
    Describable, DestAddr, ModuleParam, ModuleType, Param, SrcAddr, params::ModMatrixParam,
};
use synth_engine::SynthEngine;

fn routing(
    declarations: &[(ModuleType, &str)],
    source_key: &str,
    source: &str,
    destination: &str,
) -> (Option<SrcAddr>, Option<DestAddr>) {
    routing_with_rejections(declarations, source_key, source, destination, 0)
}
fn routing_with_rejections(
    declarations: &[(ModuleType, &str)],
    source_key: &str,
    source: &str,
    destination: &str,
    invalid_ids: usize,
) -> (Option<SrcAddr>, Option<DestAddr>) {
    routing_values(
        declarations,
        source_key,
        ParamValue::Choice(source.into()),
        ParamValue::Choice(destination.into()),
        invalid_ids,
    )
}
fn routing_values(
    declarations: &[(ModuleType, &str)],
    source_key: &str,
    source: ParamValue,
    destination: ParamValue,
    invalid_ids: usize,
) -> (Option<SrcAddr>, Option<DestAddr>) {
    let (_engine, handle) = SynthEngine::new();
    let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
    let instrument = synth_core::InstrumentId::new(1);
    session
        .add_instrument_with_id(instrument, "Matrix source control")
        .unwrap();
    let mut patch = Patch::new("Matrix prepass");
    for (kind, id) in declarations {
        let mut module = ModuleBuilder::new(1, *kind).build();
        module.id = (*id).into();
        module.parameters.clear();
        patch.add_module(module);
    }
    let mut matrix = ModuleBuilder::new(1, ModuleType::ModMatrix).build();
    matrix.parameters.clear();
    matrix.parameters.insert(source_key.into(), source);
    matrix.parameters.insert("slot_1_dest".into(), destination);
    patch.add_module(matrix);
    let result = session.apply_patch(instrument, &patch);
    assert_eq!(result.errors.len(), invalid_ids, "{:?}", result.errors);
    assert!(result.errors.iter().all(
        |error| error.code == pertylizer::project_diagnostics::DiagnosticCode::InvalidModuleId
    ));
    let modules = session
        .state()
        .shared_graph
        .get_modules_for_instrument(instrument);
    let matrix = modules
        .iter()
        .find(|m| m.module_type == ModuleType::ModMatrix)
        .unwrap();
    let source = matrix
        .parameters
        .iter()
        .find_map(|p| match p {
            Param::ModMatrix(ModMatrixParam::SlotSource(0, source)) => Some(*source),
            _ => None,
        })
        .unwrap();
    let destination = matrix
        .parameters
        .iter()
        .find_map(|p| match p {
            Param::ModMatrix(ModMatrixParam::SlotDestination(0, destination)) => Some(*destination),
            _ => None,
        })
        .unwrap();
    (source, destination)
}
fn addresses(pair: (Option<SrcAddr>, Option<DestAddr>)) -> (Option<String>, Option<String>) {
    (
        pair.0.as_ref().map(SrcAddr::to_address_string),
        pair.1.as_ref().map(DestAddr::to_address_string),
    )
}

#[test]
fn root_matrix_legacy_positions_use_sorted_raw_instances_and_plain_parse_fallback() {
    for (source, destination, expected_source, expected_destination) in [
        ("env1", "flt1_cutoff", "env-2.out", "flt-2.cutoff"),
        ("env2", "flt2_cutoff", "env-9.out", "flt-5.cutoff"),
        ("env-1.out", "flt-1.cutoff", "env-1.out", "flt-1.cutoff"),
    ] {
        let result = addresses(routing(
            &[
                (ModuleType::Envelope, "env-9"),
                (ModuleType::Envelope, "env-2"),
                (ModuleType::Filter, "flt-5"),
                (ModuleType::Filter, "flt-2"),
            ],
            "slot_1_source",
            source,
            destination,
        ));
        assert_eq!(
            result,
            (
                Some(expected_source.into()),
                Some(expected_destination.into())
            )
        );
    }
    // A missing ordinal is left unchanged by the prepass, then parsed normally.
    for source in ["env1", "env2"] {
        let result = addresses(routing(
            &[
                (ModuleType::Envelope, "env-2"),
                (ModuleType::Filter, "flt-2"),
            ],
            "slot_1_source",
            source,
            "flt2_cutoff",
        ));
        assert_eq!(
            result,
            (Some("env-2.out".into()), Some("flt-2.cutoff".into()))
        );
    }
}

#[test]
fn root_matrix_prepass_counts_duplicate_visualizer_ids_and_stale_prefixes() {
    let result = addresses(routing(
        &[
            (ModuleType::Oscilloscope, "env-2"),
            (ModuleType::Oscilloscope, "env-2"),
            (ModuleType::Envelope, "env-9"),
            (ModuleType::Filter, "flt-3"),
        ],
        "slot_1_source",
        "env2",
        "flt1_cutoff",
    ));
    assert_eq!(
        result,
        (Some("env-2.out".into()), Some("flt-3.cutoff".into()))
    );
    let result = addresses(routing_with_rejections(
        &[
            (ModuleType::Noise, "env-9"),
            (ModuleType::Envelope, "env-12"),
            (ModuleType::Filter, "flt-3"),
        ],
        "slot_1_source",
        "env1",
        "flt1_cutoff",
        1,
    ));
    assert_eq!(result.0, Some("env-9.out".into()));
}

#[test]
fn root_matrix_display_alias_is_parsed_without_the_type_id_suffix_upgrade() {
    let descriptor = synth_modules::ModMatrix::new().descriptor();
    let alias = &descriptor
        .parameters
        .iter()
        .find(|p| matches!(p.id, Param::ModMatrix(ModMatrixParam::SlotSource(0, _))))
        .unwrap()
        .name;
    assert!(!alias.ends_with("_source"));
    let result = addresses(routing(
        &[
            (ModuleType::Envelope, "env-9"),
            (ModuleType::Filter, "flt-3"),
        ],
        alias,
        "env1",
        "flt1_cutoff",
    ));
    assert_eq!(
        result,
        (Some("env-1.out".into()), Some("flt-3.cutoff".into()))
    );
}

#[test]
fn static_voice_parameter_getters_used_by_v1_sources_exclude_overrides_and_modulation() {
    let mut checked = 0;
    let mut changed_by_base_write = 0;
    let mut monitor_fields = 0;
    for kind in [
        ModuleType::Amplifier,
        ModuleType::AudioInput,
        ModuleType::Envelope,
        ModuleType::Filter,
        ModuleType::Lfo,
        ModuleType::Mixer,
        ModuleType::Mseg,
        ModuleType::Noise,
        ModuleType::Oscillator,
        ModuleType::StereoOutput,
        ModuleType::WavetableOsc,
        ModuleType::Sampler,
        ModuleType::ModMatrix,
        ModuleType::SignalMonitor,
    ] {
        let (_, descriptor) = pertylizer::module_factory::create_voice_module(kind).unwrap();
        for parameter in &descriptor.parameters {
            let (module, _) = pertylizer::module_factory::create_voice_module(kind).unwrap();
            let mut graph = synth_engine::ModuleGraph::new();
            let id = synth_engine::ModuleId::new(kind, 1);
            graph.add_module_with_id(id, module);
            let module = graph.get_module_mut(id).unwrap();
            let Some(before) = module.get_param(&parameter.id) else {
                continue;
            };
            let replacement = if before.to_bits() == parameter.range.max.to_bits() {
                parameter.range.min
            } else {
                parameter.range.max
            };
            let request = parameter.id.with_f32(replacement);
            module.set_param_override(request);
            assert_eq!(
                module.get_param(&parameter.id).unwrap().to_bits(),
                before.to_bits(),
                "{kind:?} {}",
                parameter.type_id
            );
            module.set_mod_offset(&parameter.type_id, 0.5);
            assert_eq!(
                module.get_param(&parameter.id).unwrap().to_bits(),
                before.to_bits(),
                "{kind:?} {}",
                parameter.type_id
            );
            module.clear_mod_offsets();
            module.clear_param_overrides();
            assert_eq!(
                module.get_param(&parameter.id).unwrap().to_bits(),
                before.to_bits()
            );
            module.set_param(request);
            let after = module.get_param(&parameter.id).unwrap();
            if after.to_bits() != before.to_bits() {
                changed_by_base_write += 1;
            }
            assert_eq!(
                graph.get_param(id, &parameter.id).unwrap().to_bits(),
                after.to_bits()
            );
            checked += 1;
            if kind == ModuleType::SignalMonitor {
                monitor_fields += 1;
            }
        }
    }
    assert!(checked > 30);
    assert!(changed_by_base_write > 30);
    assert_eq!(monitor_fields, 4);
}

#[test]
fn script_knob_source_getters_keep_base_values_with_dynamic_descriptors() {
    use synth_core::{
        PortName, ScriptParam,
        script::{BoundScript, ScriptInput},
    };
    use synth_script::compile::{CompileOptions, SourceInput, compile};
    for kind in [ModuleType::Script, ModuleType::AudioScript] {
        let text = if kind == ModuleType::Script {
            "param drive = 3 [2, 10]\nout1 = drive"
        } else {
            "param drive = 3 [2, 10]\nout = drive"
        };
        let (program, diagnostics) = compile(
            text,
            &CompileOptions {
                control_ports: kind == ModuleType::Script,
                audio_rate: kind == ModuleType::AudioScript,
                ..Default::default()
            },
        );
        assert!(diagnostics.is_empty(), "{diagnostics:?}");
        let program = program.unwrap();
        let inputs = program
            .inputs
            .iter()
            .map(|input| match input {
                SourceInput::LocalParam(name) => ScriptInput::LocalParam(*name),
                _ => panic!("unexpected input {input:?}"),
            })
            .collect();
        let script = Arc::new(
            BoundScript::new(program.script, inputs, text.into()).with_params(program.params),
        );
        let (module, _) = pertylizer::module_factory::create_voice_module(kind).unwrap();
        let mut graph = synth_engine::ModuleGraph::new();
        let id = synth_engine::ModuleId::new(kind, 1);
        graph.add_module_with_id(id, module);
        let knob = PortName::intern("drive");
        let request = |value| Param::Script(ScriptParam::Knob(knob, value));
        assert!(graph.get_param(id, &request(0.0)).is_none());
        assert!(graph.set_script(id, 0, Some(script)).is_none());
        // Installation and off-thread descriptor refresh are separate commands
        // in the actual engine. A newly installed knob is not in the old cache.
        assert!(graph.module_descriptor(id).unwrap().parameters.is_empty());
        let refreshed = Arc::new(graph.get_module(id).unwrap().descriptor());
        assert!(graph.set_node_descriptor(id, refreshed).is_some());
        let descriptor = graph.module_descriptor(id).unwrap();
        let parameter = descriptor
            .parameters
            .iter()
            .find(|p| p.type_id == "drive")
            .unwrap()
            .clone();
        let curve = parameter.response_curve;
        let range = parameter.range;
        let normalize = |value| curve.normalize(value, range);
        assert_eq!(
            normalize(graph.get_param(id, &request(0.0)).unwrap()),
            0.125
        );
        let module = graph.get_module_mut(id).unwrap();
        module.set_param(request(6.0));
        module.set_param_override(request(9.0));
        module.set_mod_offset("drive", 0.5);
        assert_ne!(module.effective_param(knob), Some(6.0));
        assert_eq!(module.get_param(&request(0.0)), Some(6.0));
        assert_eq!(normalize(graph.get_param(id, &request(0.0)).unwrap()), 0.5);
        // The V1 setter does not clamp a saved value to its declaration range.
        graph.get_module_mut(id).unwrap().set_param(request(-4.0));
        assert_eq!(graph.get_param(id, &request(0.0)), Some(-4.0));
        for (value, expected) in [
            (ParamValue::Bool(true), 1.0),
            (ParamValue::Int(17), 17.0),
            (ParamValue::Float(-4.0), -4.0),
            (ParamValue::Choice("unknown".into()), 0.0),
            (
                ParamValue::SampleId {
                    sample_id: u64::MAX,
                },
                0.0,
            ),
            (ParamValue::Float(f32::INFINITY), f32::INFINITY),
        ] {
            graph
                .get_module_mut(id)
                .unwrap()
                .set_param(value.to_param(&parameter));
            assert_eq!(graph.get_param(id, &request(0.0)), Some(expected));
        }
    }
}

#[test]
fn root_script_saved_aliases_are_applied_after_knob_declarations_in_source_key_order() {
    for (kind, slot_key) in [ModuleType::Script, ModuleType::AudioScript]
        .into_iter()
        .flat_map(|kind| ["1", "01", "+1"].map(|slot_key| (kind, slot_key)))
    {
        let (_engine, handle) = SynthEngine::new();
        let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
        let instrument = synth_core::InstrumentId::new(1);
        session
            .add_instrument_with_id(instrument, "Script source control")
            .unwrap();
        let mut module = ModuleBuilder::new(1, kind).build();
        module.parameters.clear();
        module.scripts.insert(
            slot_key.into(),
            "param cutoff = 3 [2, 10] \"Drive Value\"\nout = cutoff".into(),
        );
        for (key, value) in [("cutoff", 9), ("Drive Value", 7), ("CUTOFF", 5)] {
            module.parameters.insert(key.into(), ParamValue::Int(value));
        }
        let mut patch = Patch::new("Script aliases");
        patch.add_module(module);
        let result = session.apply_patch(instrument, &patch);
        assert!(result.errors.is_empty(), "{:?}", result.errors);
        let modules = session
            .state()
            .shared_graph
            .get_modules_for_instrument(instrument);
        let module = modules
            .iter()
            .find(|module| module.module_type == kind)
            .unwrap();
        let values = module
            .parameters
            .iter()
            .filter_map(|parameter| match parameter {
                Param::Script(synth_core::ScriptParam::Knob(name, value)) => {
                    Some((name.as_str(), *value))
                }
                _ => None,
            })
            .collect::<Vec<_>>();
        assert_eq!(values, [("cutoff", 9.0)]);
    }
}

#[test]
fn root_script_slot_alias_sequence_preserves_successful_programs_and_surviving_defaults() {
    const FIRST: &str = "param drive = 2\nout = drive";
    const SECOND: &str = "param drive = 7\nout = drive";
    const INVALID: &str = "out = (";
    const REMOVED: &str = "param other = 3\nout = other";
    for kind in [ModuleType::Script, ModuleType::AudioScript] {
        for (entries, expected_source, expected_values, errors) in [
            (
                vec![("01", FIRST), ("1", SECOND)],
                Some(SECOND),
                vec![("drive", 2.0)],
                0,
            ),
            (
                vec![("01", FIRST), ("1", INVALID)],
                Some(FIRST),
                vec![("drive", 2.0)],
                1,
            ),
            (
                vec![("01", INVALID), ("1", SECOND)],
                Some(SECOND),
                vec![("drive", 7.0)],
                1,
            ),
            (vec![("01", INVALID), ("1", INVALID)], None, vec![], 2),
            (
                vec![("01", "param drive = 1e39\nout = drive"), ("1", SECOND)],
                Some(SECOND),
                vec![("drive", f32::INFINITY)],
                0,
            ),
            (
                vec![("+1", FIRST), ("01", REMOVED), ("1", SECOND)],
                Some(SECOND),
                vec![("drive", 7.0)],
                0,
            ),
            (
                vec![
                    ("01", "param a = 2\nparam b = 3\nout = a+b"),
                    ("1", "param b = 8\nparam a = 9\nout = a+b"),
                ],
                Some("param b = 8\nparam a = 9\nout = a+b"),
                vec![("a", 2.0), ("b", 3.0)],
                0,
            ),
        ] {
            let (_engine, handle) = SynthEngine::new();
            let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
            let instrument = synth_core::InstrumentId::new(1);
            session
                .add_instrument_with_id(instrument, "Script sequence control")
                .unwrap();
            let mut module = ModuleBuilder::new(1, kind).build();
            module.parameters.clear();
            module.scripts = entries
                .into_iter()
                .map(|(key, text)| (key.into(), text.into()))
                .collect();
            let (mut actual, _) = pertylizer::module_factory::create_voice_module(kind).unwrap();
            for text in module.scripts.values() {
                let (program, _) = synth_script::compile(
                    text,
                    &synth_script::CompileOptions {
                        audio_rate: kind == ModuleType::AudioScript,
                        control_ports: kind == ModuleType::Script,
                        ..Default::default()
                    },
                );
                if let Some(program) = program {
                    let replaced =
                        actual.set_script(0, Some(Arc::new(program.into_bound(text.clone()))));
                    drop(replaced);
                }
            }
            let mut patch = Patch::new("Script sequence");
            patch.add_module(module);
            let result = session.apply_patch(instrument, &patch);
            assert_eq!(result.errors.len(), errors, "{:?}", result.errors);
            assert!(result.errors.iter().all(|error| error.code
                == pertylizer::project_diagnostics::DiagnosticCode::ScriptRejected));
            let modules = session
                .state()
                .shared_graph
                .get_modules_for_instrument(instrument);
            let snapshot = modules
                .iter()
                .find(|module| module.module_type == kind)
                .unwrap();
            assert_eq!(
                snapshot.scripts.get("1").map(String::as_str),
                expected_source
            );
            assert_eq!(
                actual
                    .scripts()
                    .and_then(|scripts| scripts.first())
                    .and_then(Option::as_ref)
                    .map(|script| script.source.as_str()),
                expected_source
            );
            let read = |params: &[Param]| {
                let mut values: Vec<_> = params
                    .iter()
                    .filter_map(|parameter| match parameter {
                        Param::Script(synth_core::ScriptParam::Knob(name, value)) => {
                            Some((name.as_str(), *value))
                        }
                        _ => None,
                    })
                    .collect();
                values.sort_by_key(|(name, _)| *name);
                values
            };
            assert_eq!(read(&snapshot.parameters), expected_values);
            assert_eq!(read(&actual.get_params()), expected_values);
            let descriptor = actual.descriptor();
            if let Some(parameter) = descriptor.find_parameter("DRIVE") {
                let before = actual.get_param(&parameter.id).unwrap();
                for (request, expected) in [
                    (
                        ParamValue::SampleId {
                            sample_id: u64::MAX,
                        },
                        before,
                    ),
                    (ParamValue::Int(11), 11.0),
                ] {
                    session
                        .set_parameter(
                            instrument,
                            synth_engine::ModuleId::new(kind, 1),
                            "DRIVE",
                            &request,
                        )
                        .unwrap();
                    actual.set_param(request.to_param(parameter));
                    assert_eq!(actual.get_param(&parameter.id), Some(expected));
                    let modules = session
                        .state()
                        .shared_graph
                        .get_modules_for_instrument(instrument);
                    let snapshot = modules
                        .iter()
                        .find(|module| module.module_type == kind)
                        .unwrap();
                    assert_eq!(read(&snapshot.parameters), [("drive", expected)]);
                }
            }
        }
    }
}

#[test]
fn root_project_loading_skips_all_observation_kinds_before_installing_nodes() {
    let (_engine, handle) = SynthEngine::new();
    let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
    let instrument = synth_core::InstrumentId::new(1);
    session
        .add_instrument_with_id(instrument, "Observation source control")
        .unwrap();
    let mut patch = Patch::new("Observation source");
    for kind in [
        ModuleType::LevelMeter,
        ModuleType::Oscilloscope,
        ModuleType::SpectrumAnalyzer,
        ModuleType::SignalMonitor,
    ] {
        patch.add_module(ModuleBuilder::new(1, kind).build());
    }
    let result = session.apply_patch(instrument, &patch);
    assert!(result.errors.is_empty(), "{:?}", result.errors);
    assert_eq!(result.module_count, 0);
    assert_eq!(result.module_ids, [None, None, None, None]);
    assert!(
        session
            .state()
            .shared_graph
            .get_modules_for_instrument(instrument)
            .is_empty()
    );
}

#[test]
fn matrix_slot_programs_use_single_output_control_dialect_and_independent_aliases() {
    let (_engine, handle) = SynthEngine::new();
    let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
    let instrument = synth_core::InstrumentId::new(1);
    session
        .add_instrument_with_id(instrument, "Matrix dialect control")
        .unwrap();
    let mut matrix = ModuleBuilder::new(1, ModuleType::ModMatrix).build();
    matrix.scripts = [
        ("016", "out = 0.25"),
        ("16", "out = missing"),
        ("1", "out1 = in1"),
        ("2", "param drive = 1\nout = drive"),
        ("3", "out = 0.5"),
    ]
    .into_iter()
    .map(|(key, text)| (key.into(), text.into()))
    .collect();
    let mut patch = Patch::new("Matrix dialect");
    patch.add_module(matrix);
    let result = session.apply_patch(instrument, &patch);
    assert_eq!(result.errors.len(), 3, "{:?}", result.errors);
    assert!(
        result
            .errors
            .iter()
            .all(|error| error.code
                == pertylizer::project_diagnostics::DiagnosticCode::ScriptRejected)
    );
    let modules = session
        .state()
        .shared_graph
        .get_modules_for_instrument(instrument);
    let matrix = modules
        .iter()
        .find(|module| module.module_type == ModuleType::ModMatrix)
        .unwrap();
    assert_eq!(matrix.scripts.len(), 2);
    assert_eq!(
        matrix.scripts.get("16").map(String::as_str),
        Some("out = 0.25")
    );
    assert_eq!(
        matrix.scripts.get("3").map(String::as_str),
        Some("out = 0.5")
    );
}

#[test]
fn root_matrix_numeric_bool_and_foreign_sample_objects_do_not_use_string_upgrade() {
    let declarations = [
        (ModuleType::Envelope, "env-5"),
        (ModuleType::Envelope, "env-6"),
        (ModuleType::Filter, "flt-5"),
        (ModuleType::Filter, "flt-6"),
    ];
    for (source, destination, expected_source, expected_destination) in [
        ("4", "11", Some("env-2.out"), Some("flt-2.cutoff")),
        ("4.75", "11.75", Some("env-2.out"), Some("flt-2.cutoff")),
        ("true", "true", Some("lfo-1.out"), Some("osc-1.pitch")),
        ("false", "false", None, None),
        ("-1", "-1", None, None),
        ("1000000000", "1000000000", None, None),
        ("1e39", "1e39", None, None),
        (r#"{"sample_id":4}"#, r#"{"sample_id":11}"#, None, None),
    ] {
        let result = addresses(routing_values(
            &declarations,
            "slot_1_source",
            serde_json::from_str(source).unwrap(),
            serde_json::from_str(destination).unwrap(),
            0,
        ));
        assert_eq!(
            result,
            (
                expected_source.map(str::to_owned),
                expected_destination.map(str::to_owned)
            ),
            "{source} {destination}"
        );
    }
    assert_eq!(
        addresses(routing(
            &declarations,
            "slot_1_source",
            "env2",
            "flt2_cutoff"
        )),
        (Some("env-6.out".into()), Some("flt-6.cutoff".into()))
    );
}
