//! Development-only capture of actual V1 constructor and descriptor knowledge.
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};
use synth_core::{
    ModuleParam,
    params::{AmplifierParam, ModuleType, Param},
};
use synth_project_v2::format::LegacyProjectVersion;
use synth_v1_import::{
    authoring::saved_parameters::LegacyParameterLookup, conversion::catalogue::Catalogue,
};
#[path = "support/legacy_module_oracle.rs"]
mod legacy_module_oracle;
use legacy_module_oracle::{KINDS, Legacy};

fn captured_kinds() -> impl Iterator<Item = ModuleType> {
    KINDS.into_iter().chain([
        ModuleType::Sampler,
        ModuleType::Script,
        ModuleType::AudioScript,
        ModuleType::ModMatrix,
        ModuleType::LevelMeter,
        ModuleType::Oscilloscope,
        ModuleType::SignalMonitor,
        ModuleType::SpectrumAnalyzer,
    ])
}
fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}
fn frozen() -> Value {
    serde_json::from_str(include_str!("../src/conversion/catalogue.json")).unwrap()
}
fn hash(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|byte| format!("{byte:02x}"))
        .collect()
}
// All floating payloads in this table are binary32. Widen them explicitly so
// the development capture has identical JSON bytes under arbitrary_precision.
fn widen_binary32(value: &mut Value) {
    match value {
        Value::Number(number) if number.is_f64() => {
            let narrow: f32 = serde_json::from_value(value.clone()).unwrap();
            assert!(narrow.is_finite());
            *value = json!(f64::from(narrow));
        }
        Value::Array(values) => values.iter_mut().for_each(widen_binary32),
        Value::Object(values) => {
            values.values_mut().for_each(widen_binary32);
            let ordered: BTreeMap<_, _> = std::mem::take(values).into_iter().collect();
            values.extend(ordered);
        }
        _ => {}
    }
}
fn capture(
    paths: impl Iterator<Item = String>,
    build_snapshot_hashes: BTreeMap<String, String>,
) -> Value {
    let root = root();
    let hashes: BTreeMap<_, _> = paths
        .map(|path| {
            let digest = hash(&fs::read(root.join(&path)).unwrap());
            (path, digest)
        })
        .collect();
    let inventory = serde_json::to_vec(&(&hashes, &build_snapshot_hashes)).unwrap();
    let revision = hash(&inventory);
    let modules: Vec<_> = captured_kinds().map(|kind| {
        let mut actual = Legacy::new(kind);
        let descriptor = actual.descriptor();
        let parameters: Vec<_> = descriptor.parameters.iter().map(|parameter| {
            let mut template = serde_json::to_value(parameter.id).unwrap();
            widen_binary32(&mut template);
            json!({
            "type_id": parameter.type_id, "name": parameter.name,
            "template": template,
            "advertised_range_bits": [parameter.range.min.to_bits(), parameter.range.max.to_bits(), parameter.range.default.to_bits()],
            "response_curve": parameter.response_curve,
            "choices": parameter.choices.as_deref().unwrap_or_default().iter().map(|choice| &choice.id).collect::<Vec<_>>()
        })}).collect();
        let ports: Vec<_> = descriptor.ports.iter().map(|port| json!({
            "name": port.name, "port_type": port.port_type, "direction": port.direction,
            "value_domain": port.value_domain
        })).collect();
        let mut constructor = serde_json::to_value(actual.materialize(kind)).unwrap();
        widen_binary32(&mut constructor);
        json!({"kind":kind, "type_id":descriptor.type_id, "constructor":constructor, "parameters":parameters, "ports":ports})
    }).collect();
    // Content-addressed provenance survives squash merges and source checkouts.
    // Build snapshot hashes are historical context, not a repository-wide lock.
    json!({"format_version":2, "source_revision":revision,
        "source_versions":["1.0","1.1"], "source_hashes":hashes, "build_snapshot_hashes":build_snapshot_hashes, "modules":modules})
}
fn bytes(value: &Value) -> String {
    let mut value = value.clone();
    widen_binary32(&mut value);
    format!("{}\n", serde_json::to_string_pretty(&value).unwrap())
}
// Regeneration alone needs Git. Ordinary conformance reads only the committed
// file inventory, works in shallow/source checkouts, and ignores local extras.
fn git(args: &[&str]) -> Vec<u8> {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(root())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    output.stdout
}
#[test]
#[ignore = "explicit deterministic catalogue regeneration; inspect the diff"]
fn regenerate_catalogue() {
    let listing = String::from_utf8(git(&[
        "ls-files",
        "--",
        "crates/synth_core",
        "crates/synth_modules",
        "crates/synth_dsp",
        "crates/synth_sampler",
        "crates/synth_script",
        "crates/synth_engine/src/graph.rs",
        "crates/synth_engine/src/voice.rs",
        "crates/synth_engine/src/commands.rs",
        "crates/synth_engine/src/synth_engine.rs",
        "crates/synth_engine/src/instrument.rs",
        "crates/synth_engine/src/effect_chain.rs",
        "crates/synth_engine/src/visualizers",
        "crates/pertylizer/src/module_factory.rs",
        "crates/pertylizer/src/bundle.rs",
        "crates/pertylizer/src/patch.rs",
        "crates/pertylizer/src/project_apply.rs",
        "crates/pertylizer/src/session.rs",
        "crates/pertylizer/src/gui/patch_bridge.rs",
    ]))
    .unwrap();
    let paths: Vec<_> = listing
        .lines()
        .filter(|path| path.ends_with(".rs") || path.ends_with("Cargo.toml"))
        .map(str::to_owned)
        .collect();
    // The revision describes actual current content, including intentional
    // uncommitted source edits. It never asserts that these bytes belong to HEAD.
    let mut paths = paths;
    let extras = String::from_utf8(git(&[
        "ls-files",
        "--others",
        "--",
        "crates/synth_core",
        "crates/synth_modules",
        "crates/synth_dsp",
        "crates/synth_sampler",
        "crates/synth_script",
        "crates/synth_engine/src/graph.rs",
        "crates/synth_engine/src/voice.rs",
        "crates/synth_engine/src/commands.rs",
        "crates/synth_engine/src/synth_engine.rs",
        "crates/synth_engine/src/instrument.rs",
        "crates/synth_engine/src/effect_chain.rs",
        "crates/synth_engine/src/visualizers",
        "crates/pertylizer/src/module_factory.rs",
        "crates/pertylizer/src/bundle.rs",
        "crates/pertylizer/src/patch.rs",
        "crates/pertylizer/src/project_apply.rs",
        "crates/pertylizer/src/session.rs",
        "crates/pertylizer/src/gui/patch_bridge.rs",
    ]))
    .unwrap();
    assert!(
        !extras
            .lines()
            .any(|path| path.ends_with(".rs") || path.ends_with("Cargo.toml")),
        "stage source files before freezing their provenance"
    );
    paths.sort();
    paths.dedup();
    let snapshot = ["Cargo.lock", "Cargo.toml"]
        .into_iter()
        .map(|path| (path.to_owned(), hash(&fs::read(root().join(path)).unwrap())))
        .collect();
    let value = capture(paths.into_iter(), snapshot);
    fs::write(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("src/conversion/catalogue.json"),
        bytes(&value),
    )
    .unwrap();
}
#[test]
fn frozen_data_matches_actual_constructors_descriptors_and_source_hashes() {
    let frozen = frozen();
    for path in [
        "crates/synth_script/src/compile.rs",
        "crates/synth_script/src/parser.rs",
        "crates/synth_script/src/ast.rs",
        "crates/synth_script/src/symbols.rs",
        "crates/synth_engine/src/graph.rs",
        "crates/synth_engine/src/voice.rs",
        "crates/synth_engine/src/commands.rs",
        "crates/synth_engine/src/synth_engine.rs",
        "crates/synth_engine/src/instrument.rs",
        "crates/synth_engine/src/effect_chain.rs",
        "crates/synth_engine/src/visualizers/level_meter.rs",
        "crates/synth_engine/src/visualizers/oscilloscope.rs",
        "crates/synth_engine/src/visualizers/spectrum_analyzer.rs",
        "crates/pertylizer/src/module_factory.rs",
        "crates/pertylizer/src/bundle.rs",
    ] {
        assert!(
            frozen["source_hashes"]
                .as_object()
                .unwrap()
                .contains_key(path),
            "missing frozen graph/identity source: {path}"
        );
    }
    let captured = capture(
        frozen["source_hashes"].as_object().unwrap().keys().cloned(),
        serde_json::from_value(frozen["build_snapshot_hashes"].clone()).unwrap(),
    );
    assert_eq!(
        bytes(&captured),
        include_str!("../src/conversion/catalogue.json")
    );
    let catalogue = Catalogue::builtin().unwrap();
    for kind in captured_kinds() {
        let mut actual = Legacy::new(kind);
        let descriptor = actual.descriptor();
        for version in [LegacyProjectVersion::V1_0, LegacyProjectVersion::V1_1] {
            let frozen = catalogue.module(version, kind).unwrap();
            let expected = actual.materialize(kind);
            assert_eq!(frozen.constructor().len(), expected.len());
            for (frozen, actual) in frozen.constructor().iter().zip(expected) {
                assert!(frozen.same_kind(&actual));
                assert_eq!(frozen.as_f32().to_bits(), actual.as_f32().to_bits());
            }
            for parameter in &descriptor.parameters {
                let captured = frozen
                    .parameter(&parameter.type_id, LegacyParameterLookup::Patch)
                    .unwrap();
                assert_eq!(captured.response_curve(), parameter.response_curve);
                let range = captured.advertised_range();
                assert_eq!(
                    [
                        range.min.to_bits(),
                        range.max.to_bits(),
                        range.default.to_bits()
                    ],
                    [
                        parameter.range.min.to_bits(),
                        parameter.range.max.to_bits(),
                        parameter.range.default.to_bits()
                    ]
                );
                for spelling in [
                    &parameter.type_id,
                    &parameter.name,
                    &parameter.type_id.to_uppercase(),
                    &format!(" {}", parameter.type_id),
                ] {
                    let expected = descriptor
                        .find_parameter(spelling)
                        .map(|parameter| parameter.type_id.as_str());
                    assert_eq!(
                        frozen
                            .parameter(spelling, LegacyParameterLookup::Patch)
                            .map(|parameter| parameter.type_id()),
                        expected
                    );
                    let exact = descriptor
                        .parameters
                        .iter()
                        .find(|parameter| parameter.type_id == *spelling)
                        .map(|parameter| parameter.type_id.as_str());
                    assert_eq!(
                        frozen
                            .parameter(spelling, LegacyParameterLookup::GlobalEffect)
                            .map(|parameter| parameter.type_id()),
                        exact
                    );
                }
            }
        }
    }
}
#[test]
fn constructors_are_fresh_after_an_instance_is_edited() {
    let mut edited = Legacy::new(synth_core::params::ModuleType::Amplifier);
    let baseline = edited.params();
    edited.set(Param::Amplifier(AmplifierParam::Pan(
        synth_core::BipolarValue::MAX,
    )));
    assert_ne!(
        serde_json::to_value(edited.params()).unwrap(),
        serde_json::to_value(&baseline).unwrap()
    );
    assert_eq!(
        serde_json::to_value(Legacy::new(synth_core::params::ModuleType::Amplifier).params())
            .unwrap(),
        serde_json::to_value(baseline).unwrap()
    );
}

fn assert_state(
    actual: &mut Legacy,
    kind: synth_core::params::ModuleType,
    state: &synth_v1_import::conversion::parameters::ModuleValues,
) {
    let expected = actual.materialize(kind);
    assert_eq!(expected.len(), state.values().len());
    for expected in expected {
        let observed = state
            .values()
            .iter()
            .find(|value| value.same_kind(&expected))
            .unwrap();
        assert_eq!(
            observed.as_f32().to_bits(),
            expected.as_f32().to_bits(),
            "{kind:?} {expected:?} != {observed:?}"
        );
    }
}
#[test]
fn effective_setter_state_matches_actual_v1_after_every_assignment() {
    use synth_v1_import::conversion::parameters::ModuleValues;
    let catalogue = Catalogue::builtin().unwrap();
    for kind in KINDS {
        let module = catalogue.module(LegacyProjectVersion::V1_1, kind).unwrap();
        let mut actual = Legacy::new(kind);
        let mut state = ModuleValues::new(module);
        assert_state(&mut actual, kind, &state);
        for descriptor in actual.descriptor().parameters {
            let r = descriptor.range;
            let mut probes = vec![
                -f32::MAX,
                -10000.0,
                -1.0,
                -0.0,
                0.0,
                0.1,
                0.5,
                1.0,
                2.0,
                16.0,
                10000.0,
                f32::MAX,
                r.min,
                r.max,
                r.default,
            ];
            for endpoint in [r.min, r.max] {
                probes.extend([endpoint.next_down(), endpoint.next_up()]);
            }
            if let Some(choices) = &descriptor.choices {
                probes.extend(
                    (0..=choices.len()).map(|index| f32::from(u16::try_from(index).unwrap())),
                );
            }
            for raw in probes {
                let request = descriptor.id.with_f32(raw);
                actual.set(request);
                let result = state.apply(request).unwrap();
                assert_eq!(
                    result.requested().as_f32().to_bits(),
                    request.as_f32().to_bits()
                );
                assert_state(&mut actual, kind, &state);
            }
        }
    }
}

#[test]
fn refused_assignments_preserve_the_entire_effective_state() {
    use synth_core::{
        Gain, Seconds,
        params::{EnvelopeParam, ModuleType},
    };
    use synth_v1_import::conversion::parameters::{
        InterpretedParameter, ModuleValues, ParameterError,
    };
    let catalogue = Catalogue::builtin().unwrap();
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Envelope)
        .unwrap();
    let mut state = ModuleValues::new(module);
    let before = serde_json::to_string(state.values()).unwrap();
    assert!(matches!(
        state.apply(Param::Envelope(EnvelopeParam::Attack(Seconds::new(
            f32::INFINITY
        )))),
        Err(ParameterError::Nonfinite)
    ));
    assert_eq!(serde_json::to_string(state.values()).unwrap(), before);
    assert!(matches!(
        state.apply(Param::Amplifier(AmplifierParam::Level(Gain::UNITY))),
        Err(ParameterError::Unknown)
    ));
    assert_eq!(serde_json::to_string(state.values()).unwrap(), before);
    let parameter = module
        .parameter("attack", LegacyParameterLookup::Patch)
        .unwrap();
    for source in ["null", "[]", "{}", "\"unterminated"] {
        assert!(
            InterpretedParameter::decode(parameter, source).is_err(),
            "{source}"
        );
    }
    let foreign =
        InterpretedParameter::decode(parameter, "{\"sample_id\":18446744073709551615}").unwrap();
    assert!(foreign.scalar().is_none());
    let ignored = state.apply(*foreign.requested()).unwrap();
    assert_eq!(
        ignored.disposition(),
        synth_v1_import::conversion::parameters::ParameterDisposition::IgnoredForeignSampleIdentity
    );
    assert!(ignored.changes().is_empty());
    assert_eq!(serde_json::to_string(state.values()).unwrap(), before);
}

#[test]
fn overflow_rounding_foreign_ids_and_alias_reports_follow_source_laws() {
    use synth_core::params::{DelayParam, ModuleType, MsegParam};
    use synth_v1_import::conversion::parameters::{InterpretedParameter, ModuleValues};
    let catalogue = Catalogue::builtin().unwrap();
    let delay = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Delay)
        .unwrap();
    let mut values = ModuleValues::new(delay);
    let time = delay
        .parameter("time", LegacyParameterLookup::Patch)
        .unwrap();
    let overflow = InterpretedParameter::decode(time, "1e100").unwrap();
    assert!(overflow.scalar().unwrap().is_infinite());
    assert!(overflow.source_numeric_changed_value());
    let applied = values.apply(*overflow.requested()).unwrap();
    assert_eq!(applied.effective().unwrap().as_f32(), 2.0);
    assert!(applied.setter_changed_value());
    assert_eq!(applied.changes().len(), 2);
    assert!(matches!(
        applied.changes()[0].after(),
        Param::Delay(DelayParam::TimeLeft(_))
    ));
    assert!(matches!(
        applied.changes()[1].after(),
        Param::Delay(DelayParam::TimeRight(_))
    ));
    for (source, changed) in [
        ("0.5", false),
        ("5e-1", false),
        ("16777217", true),
        ("1e-100", true),
        ("-1e-100", true),
        ("0.1", true),
        ("-0", false),
        ("-0e999999999999999999999999", false),
    ] {
        let interpreted = InterpretedParameter::decode(time, source).unwrap();
        assert_eq!(
            interpreted.source_numeric_changed_value(),
            changed,
            "{source}"
        );
    }
    let module = catalogue
        .module(LegacyProjectVersion::V1_1, ModuleType::Mseg)
        .unwrap();
    let mut actual = Legacy::new(ModuleType::Mseg);
    let mut state = ModuleValues::new(module);
    let request = Param::Mseg(MsegParam::SegmentTime(255, synth_core::Seconds::new(-1.0)));
    actual.set(request);
    let applied = state.apply(request).unwrap();
    assert!(applied.setter_changed_value());
    assert_state(&mut actual, ModuleType::Mseg, &state);
}
