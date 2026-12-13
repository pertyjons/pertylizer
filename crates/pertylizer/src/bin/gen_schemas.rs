//! Generator for JSON Schema documents describing Pertylizer's save/load
//! formats. Run with `cargo run -p pertylizer --bin gen_schemas`.
//!
//! Emits schema and fixture files under `schemas/`:
//! - `project.schema.json` — full project (`file_type: "project"`)
//! - `fixtures/native-project-v3.json` — project.json for a fresh native archive
//! - `patch.schema.json` — single instrument patch
//! - `bundle-metadata.schema.json` — metadata.json inside `.zip` bundles
//! - `descriptors.json` — machine-readable module, port, compatibility, and
//!   parameter metadata for every module type, so a headless file exporter can
//!   validate graphs and replicate the engine's normalization
//!   (`ResponseCurve::normalize`) without a running synth or MCP round-trip.
//!
//! Per-module parameter validation: after the base schema is emitted via
//! `schemars` derive, the `$defs.ModuleState` definition is replaced with a
//! `oneOf` over every entry in `ALL_MODULE_TYPES`. Each branch lists that
//! module's parameters with their range (or choice enum) sourced from the
//! `ModuleDescriptor`.
//!
//! Top-level `file_type` is tightened to a `const` discriminator so the
//! schema can be used to pick a format. The nested `Song` is fully derived
//! via `JsonSchema`.

use std::collections::BTreeMap;
use std::path::PathBuf;
use std::sync::OnceLock;

use pertylizer::bundle::BundleMetadata;
use pertylizer::module_factory::{ALL_MODULE_TYPES, get_descriptor};
use pertylizer::patch::Patch;
use pertylizer::project::ProjectFile;
use schemars::SchemaGenerator;
use schemars::generate::SchemaSettings;
use serde_json::{Value, json};
use synth_core::params::{MacroSource, ModMatrixParam, Param, SamplerParam};
use synth_core::{ModuleDescriptor, ModuleType, ParameterDescriptor, PortDescriptor, PortType};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let out_dir = match std::env::args().nth(1) {
        Some(arg) => PathBuf::from(arg),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR"))
            .parent()
            .and_then(|p| p.parent())
            .ok_or("cannot locate workspace root")?
            .join("schemas"),
    };
    std::fs::create_dir_all(&out_dir)?;

    write_schema::<ProjectFile>(&out_dir, "project.schema.json", true, Some("project"))?;
    write_schema::<Patch>(&out_dir, "patch.schema.json", true, None)?;
    write_schema::<BundleMetadata>(&out_dir, "bundle-metadata.schema.json", false, None)?;
    write_descriptors(&out_dir)?;
    write_native_fixture(&out_dir)?;

    println!("Wrote schemas to {}", out_dir.display());
    Ok(())
}

/// Generate a reproducible project.json member using the native writer.
fn write_native_fixture(out_dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    use synth_project_v2::{
        assets::CanonicalAssets,
        authoring::save::prepare_fresh_project_root,
        format::{FormatReadLimits, PublicationId, encode_envelope},
        identity::ProjectNamespace,
    };
    let assets = CanonicalAssets::default();
    let namespace = ProjectNamespace::from_bytes(*b"schema fixture 3");
    let root = prepare_fresh_project_root(namespace)?;
    let document = root.candidate.validate(&assets)?;
    let envelope = encode_envelope(
        &document,
        &assets,
        PublicationId::from([3; 32]),
        FormatReadLimits::DEFAULT,
    )?;
    let fixtures = out_dir.join("fixtures");
    std::fs::create_dir_all(&fixtures)?;
    std::fs::write(fixtures.join("native-project-v3.json"), envelope)?;
    Ok(())
}

/// Emit `descriptors.json`: the offline module-capability catalog.
///
/// The on-disk schema validates parameter *values* but exposes neither the
/// `response_curve` nor (for automation lanes) the normalization range. A
/// headless exporter writing normalized `0..1` automation values therefore had
/// to hard-code the engine's `min`/`max`/curve formulas. This table is the
/// authoritative, version-pinned source for those, keyed by the same `type`
/// discriminator and parameter keys used in saved `.ptz` files.
fn write_descriptors(out_dir: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut modules = serde_json::Map::new();
    for &mt in ALL_MODULE_TYPES.iter() {
        let Some(desc) = get_descriptor(mt) else {
            continue;
        };
        let mut params = serde_json::Map::new();
        for param in &desc.parameters {
            params.insert(param.type_id.clone(), parameter_descriptor(param));
        }
        let ports: Vec<Value> = desc.ports.iter().map(port_descriptor).collect();
        modules.insert(
            serde_plain_snake_case(mt),
            json!({
                "name": desc.name,
                "description": desc.description,
                "category": desc.category.id(),
                "tags": desc.tags,
                "gui_only": mt.is_visualizer(),
                "ports": ports,
                "parameters": Value::Object(params),
            }),
        );
    }

    // Kept flat and self-contained (no `$defs`/`$ref`): only ~33 of ~390 params
    // are byte-identical, so promotion saved ~2% while forcing every consumer to
    // resolve JSON pointers. An explicit table is simpler for the headless
    // exporter this exists for.
    let doc = json!({
        "$comment": "Machine-readable capability descriptors for every module type. \
            NOTE: this is NOT a JSON Schema — it is a bespoke parameter-capability catalog \
            (a discovery manifest for the app and MCP/AI clients), describing each module's \
            classification, ports, compatible connections, and parameters. The real JSON \
            Schemas live alongside it: \
            project.schema.json / patch.schema.json / \
            bundle-metadata.schema.json (generated by schemars) validate file structure; this \
            file instead carries discovery semantics JSON Schema has no vocabulary for. Port \
            `direction`, `signal_type`, and `value_domain.id` ids are lowercase. A port's \
            `value_domain` distinguishes exact accepted values from its optional nominal range \
            and unit; the nominal range is descriptive and not an engine clamp. \
            `connection_compatibility` maps each output signal type to the input signal types it \
            can drive. Parameter `type` borrows JSON Schema's primitive names \
            (number/integer/boolean) only as a hint for which JSON primitive to send. \
            Generated by `cargo run -p pertylizer --bin gen_schemas` — do not edit by hand. \
            Keys match the `type` discriminator and parameter keys in saved `.ptz` files. \
            Numeric params carry {min, max, default, unit, response_curve}; choice params carry \
            {choices, default}; reference params (sample id / mod-matrix address) carry a \
            {reference} object with a discovery tool and value shape instead of a numeric range. \
            Automation-lane values are normalized 0..1 through `response_curve` over [min, max] \
            (see synth_core ResponseCurve::normalize / denormalize).",
        "format_version": ProjectFile::FORMAT_VERSION,
        "connection_compatibility": connection_compatibility(),
        "modules": Value::Object(modules),
    });

    let json = serde_json::to_string_pretty(&doc)?;
    let path = out_dir.join("descriptors.json");
    std::fs::write(&path, json + "\n")?;
    println!("  {}", path.display());
    Ok(())
}

/// Build one stable, lowercase port catalog entry from its source descriptor.
fn port_descriptor(port: &PortDescriptor) -> Value {
    json!({
        "name": port.name,
        "label": port.label,
        "description": port.description,
        "direction": port.direction.id(),
        "signal_type": port.port_type.id(),
        "value_domain": port_value_domain(port.value_domain),
    })
}

/// Build the accepted-value contract for one port.
fn port_value_domain(domain: synth_core::PortValueDomain) -> Value {
    let mut value = serde_json::Map::new();
    value.insert("id".to_owned(), json!(domain.id()));
    value.insert(
        "accepted_values".to_owned(),
        json!(domain.accepted_values()),
    );
    if let Some(range) = domain.nominal_range() {
        value.insert("nominal_min".to_owned(), json!(range.min()));
        value.insert("nominal_max".to_owned(), json!(range.max()));
    }
    if let Some(unit) = domain.unit() {
        value.insert("unit".to_owned(), json!(unit));
    }
    Value::Object(value)
}

/// Map each output signal type to the input signal types it may drive.
///
/// This is derived from [`PortType::can_drive`] so the offline catalog cannot
/// drift from graph, GUI, or MCP validation.
fn connection_compatibility() -> Value {
    let mut compatibility = serde_json::Map::new();
    for source in PortType::ALL {
        let destinations: Vec<&str> = PortType::ALL
            .into_iter()
            .filter(|destination| source.can_drive(*destination))
            .map(PortType::id)
            .collect();
        compatibility.insert(source.id().to_owned(), json!(destinations));
    }
    Value::Object(compatibility)
}

/// Build the descriptor-table entry for a single parameter. Choice params get
/// `{choices: [{id, name}], default}` (string id); numeric params get
/// `{min, max, default, unit, response_curve}`.
fn parameter_descriptor(param: &ParameterDescriptor) -> Value {
    let mut obj = serde_json::Map::new();
    obj.insert("name".to_string(), json!(param.name));
    if !param.description.is_empty() {
        obj.insert("description".to_string(), json!(param.description));
    }
    obj.insert("unit".to_string(), json!(unit_id(param.unit)));
    obj.insert("modulatable".to_string(), json!(param.modulatable));
    // Authoritative value-kind classifier (Phase 5). Lets a client know whether to
    // send an integer / boolean / number / choice id, alongside the JSON `type`.
    obj.insert("value_kind".to_string(), json!(kind_id(param.kind)));

    // Reference params (a sample id, a mod-matrix address) are neither numbers on
    // a scale nor a fixed choice set, so the numeric/choice branches below would
    // lie: a meaningless `min`/`max`/`default` (sample id) or a stale static
    // `choices` enum (the address grammar is free-form). Emit an honest discovery
    // + value-shape descriptor instead and stop here (TODO §4.2).
    if matches!(param.kind, synth_core::ParamKind::Reference) {
        obj.insert("reference".to_string(), reference_shape(&param.id));
        return Value::Object(obj);
    }

    if let Some(choices) = &param.choices {
        let options: Vec<Value> = choices
            .iter()
            .map(|c| {
                let mut opt = serde_json::Map::new();
                opt.insert("id".to_string(), json!(c.id));
                opt.insert("name".to_string(), json!(c.name));
                if let Some(desc) = &c.description {
                    opt.insert("description".to_string(), json!(desc));
                }
                Value::Object(opt)
            })
            .collect();
        // `range.default` holds the default choice index; map it to the id.
        #[allow(clippy::cast_sign_loss, clippy::cast_possible_truncation)]
        let default_idx = param.range.default.round().max(0.0) as usize;
        if let Some(default) = choices.get(default_idx) {
            obj.insert("default".to_string(), json!(default.id));
        }
        obj.insert("choices".to_string(), json!(options));
    } else {
        obj.insert("min".to_string(), json!(param.range.min));
        obj.insert("max".to_string(), json!(param.range.max));
        obj.insert("default".to_string(), json!(param.range.default));
        // First-class JSON type so an LLM/MCP client sends `4` not `4.0`, `true`
        // not `1.0` (Phase 5). Enum is handled in the `choices` branch; Reference
        // (sample id) carries its own object shape elsewhere, so no plain `type`.
        if let Some(ty) = json_type(param.kind) {
            obj.insert("type".to_string(), json!(ty));
        }
        obj.insert(
            "response_curve".to_string(),
            json!(response_curve_id(param.response_curve)),
        );
    }
    Value::Object(obj)
}

/// Describe a `Reference`-kind parameter honestly: which discovery tool finds
/// valid values, and the value's wire shape. Replaces the misleading numeric
/// range (sample id) or stale static `choices` list (mod-matrix address) that the
/// generic numeric/choice branches would otherwise emit (TODO §4.2). The macro
/// id list is derived from `MacroSource::ALL`, so it can never drift from the
/// engine's accepted sources.
fn reference_shape(id: &Param) -> Value {
    match id {
        // Imported-sample reference: the value is `{"sample_id": <u64>}`, not a
        // number on a 0..1 scale. Discover ids with `list_samples`.
        Param::Sampler(SamplerParam::SampleSelect(_)) => json!({
            "target": "sample",
            "value_type": "object",
            "value_shape": { "sample_id": "integer" },
            "discover_with": "list_samples",
            "note": "An imported-sample reference. Set { \"sample_id\": <id> }; call \
                     list_samples to discover valid ids (or import_sample to add one).",
        }),
        // Mod-matrix source: a free-form address string — `none`, a per-voice macro
        // id, or `<module>-<instance>.<port-or-param>` (e.g. `lfo-1.out`,
        // `flt-3.cutoff`). Discover module ids with `list_modules`.
        Param::ModMatrix(ModMatrixParam::SlotSource(_, _)) => {
            let macros: Vec<&str> = MacroSource::ALL.iter().map(|m| m.id()).collect();
            json!({
                "target": "mod_source",
                "value_type": "string",
                "none_value": "none",
                "macros": macros,
                "address_pattern": r"^[a-z0-9_]+-[0-9]+\.[a-zA-Z0-9_]+$",
                "discover_with": "list_modules",
                "note": "A modulation source address: 'none', a macro id (see `macros`), \
                         or '<module>-<instance>.<port-or-param>' (e.g. 'lfo-1.out'). Call \
                         list_modules for valid module ids and get_module_info for their \
                         ports/params.",
            })
        }
        // Mod-matrix destination: a free-form address string — `none`, or
        // `<module>-<instance>.<param>` (e.g. `flt-3.cutoff`). Destinations are
        // never macros.
        Param::ModMatrix(ModMatrixParam::SlotDestination(_, _)) => json!({
            "target": "mod_destination",
            "value_type": "string",
            "none_value": "none",
            "address_pattern": r"^[a-z0-9_]+-[0-9]+\.[a-zA-Z0-9_]+$",
            "discover_with": "list_modules",
            "note": "A modulation destination address: 'none', or \
                     '<module>-<instance>.<param>' (e.g. 'flt-3.cutoff'). Call \
                     list_modules for valid module ids and get_module_info for their \
                     modulatable params.",
        }),
        // Any future `Reference` param: an honest stub beats a misleading numeric
        // range. If this fires, give the new reference its own arm above.
        _ => json!({
            "target": "unknown",
            "note": "Opaque reference; see the tool documentation for its value shape.",
        }),
    }
}

/// Stable lowercase id for a response curve, matching the `ResponseCurve`
/// variants the exporter must replicate.
/// Stable lowercase id for a value-kind (the `value_kind` field).
fn kind_id(kind: synth_core::ParamKind) -> &'static str {
    use synth_core::ParamKind as K;
    match kind {
        K::Continuous => "continuous",
        K::Integer => "integer",
        K::Bool => "bool",
        K::Enum => "enum",
        K::Reference => "reference",
    }
}

/// JSON Schema `type` for a numeric (non-choice) param, or `None` when the param
/// is not a plain number (`Enum` uses `choices`; `Reference` has its own shape).
fn json_type(kind: synth_core::ParamKind) -> Option<&'static str> {
    use synth_core::ParamKind as K;
    match kind {
        K::Continuous => Some("number"),
        K::Integer => Some("integer"),
        K::Bool => Some("boolean"),
        K::Enum | K::Reference => None,
    }
}

fn response_curve_id(curve: synth_core::ResponseCurve) -> &'static str {
    use synth_core::ResponseCurve as Rc;
    match curve {
        Rc::Linear => "linear",
        Rc::Logarithmic => "logarithmic",
        Rc::Exponential => "exponential",
        Rc::SCurve => "s_curve",
        Rc::Squared => "squared",
    }
}

/// Stable lowercase id for a parameter unit (unambiguous machine token, unlike
/// the display suffix where `None` is `""` and `Ratio` is `":1"`).
fn unit_id(unit: synth_core::ParameterUnit) -> &'static str {
    use synth_core::ParameterUnit as U;
    match unit {
        U::None => "none",
        U::Hertz => "hertz",
        U::Decibels => "decibels",
        U::Percent => "percent",
        U::Milliseconds => "milliseconds",
        U::Seconds => "seconds",
        U::Semitones => "semitones",
        U::Cents => "cents",
        U::Octaves => "octaves",
        U::Beats => "beats",
        U::BeatsPerMinute => "beats_per_minute",
        U::Samples => "samples",
        U::Ratio => "ratio",
    }
}

fn write_schema<T: schemars::JsonSchema>(
    out_dir: &std::path::Path,
    filename: &str,
    tighten_modules: bool,
    file_type: Option<&str>,
) -> Result<(), Box<dyn std::error::Error>> {
    let mut generator = SchemaGenerator::new(SchemaSettings::draft2020_12());
    let schema = generator.root_schema_for::<T>();
    let mut value: Value = serde_json::to_value(&schema)?;

    if tighten_modules {
        tighten_module_state(&mut value);
    }

    if let Some(ft) = file_type {
        tighten_file_type(&mut value, ft);
    }

    embed_examples(&mut value);

    let json = serde_json::to_string_pretty(&value)?;
    let path = out_dir.join(filename);
    std::fs::write(&path, json + "\n")?;
    println!("  {}", path.display());
    Ok(())
}

/// Insert `examples` arrays on key `$defs` so schema readers can see real
/// snippets without opening `assets/examples/`. Examples are JSON-Schema
/// `examples` (Draft 2020-12), which tooling renders inline.
fn embed_examples(root: &mut Value) {
    let Some(defs) = root.get_mut("$defs").and_then(Value::as_object_mut) else {
        return;
    };

    let examples: &[(&str, Value)] = &[
        (
            "Note",
            json!([{
                "id": 0,
                "start": 0,
                "duration": 480,
                "pitch": 60,
                "velocity": 0.8
            }]),
        ),
        (
            "Pattern",
            json!([{
                "id": 0,
                "name": "Verse",
                "length": 3840,
                "notes": [
                    {"id": 0, "start": 0, "duration": 960, "pitch": 60, "velocity": 0.8},
                    {"id": 1, "start": 960, "duration": 960, "pitch": 64, "velocity": 0.8}
                ],
                "automation": [],
                "next_note_id": 2
            }]),
        ),
        (
            "Author",
            json!([{
                "name": "Per Jonsson",
                "email": "",
                "website": "",
                "license": "CC BY 4.0"
            }]),
        ),
        (
            "ConnectionState",
            json!([{"from": ["osc-1", "out"], "to": ["flt-1", "in"]}]),
        ),
    ];

    for (name, ex) in examples {
        if let Some(def) = defs.get_mut(*name).and_then(Value::as_object_mut) {
            def.insert("examples".to_string(), ex.clone());
        }
    }

    // Examples on the per-module-type branches: pick a few representative
    // modules so readers see a real patch fragment.
    if let Some(branches) = defs
        .get_mut("ModuleState")
        .and_then(|ms| ms.get_mut("oneOf"))
        .and_then(Value::as_array_mut)
    {
        let module_examples: &[(&str, Value)] = &[
            (
                "oscillator",
                json!({
                    "id": "osc-1",
                    "type": "oscillator",
                    "position": {"x": 32.0, "y": 32.0},
                    "parameters": {
                        "waveform": "sawtooth",
                        "frequency": 440.0,
                        "detune": 0.0,
                        "level": 1.0
                    }
                }),
            ),
            (
                "filter",
                json!({
                    "id": "flt-1",
                    "type": "filter",
                    "position": {"x": 224.0, "y": 32.0},
                    "parameters": {
                        "type": "lowpass",
                        "cutoff": 0.5,
                        "resonance": 0.3
                    }
                }),
            ),
            (
                "reverb",
                json!({
                    "id": "rev-1",
                    "type": "reverb",
                    "position": {"x": 1760.0, "y": 32.0},
                    "parameters": {
                        "decay": 2.0,
                        "damping": 0.6,
                        "mix": 0.3
                    }
                }),
            ),
        ];
        for branch in branches.iter_mut() {
            let Some(branch_obj) = branch.as_object_mut() else {
                continue;
            };
            let Some(branch_type) = branch_obj
                .get("properties")
                .and_then(|p| p.get("type"))
                .and_then(|t| t.get("const"))
                .and_then(Value::as_str)
            else {
                continue;
            };
            if let Some((_, ex)) = module_examples.iter().find(|(t, _)| *t == branch_type) {
                branch_obj.insert("examples".to_string(), json!([ex]));
            }
        }
    }
}

/// Replace the generic `string` schema on `properties.file_type` with a
/// `const` discriminator. Lets the schema actually identify the file format.
fn tighten_file_type(root: &mut Value, value: &str) {
    let Some(props) = root.get_mut("properties").and_then(Value::as_object_mut) else {
        return;
    };
    let Some(field) = props.get_mut("file_type").and_then(Value::as_object_mut) else {
        return;
    };
    field.insert("const".to_string(), json!(value));
    field.insert("type".to_string(), json!("string"));
}

/// Shared definitions injected into any schema that references `ModuleState`.
struct ModuleStateDefs {
    module_state: Value,
    shared_enums: BTreeMap<String, Value>,
}

/// Cache the (ModuleState, shared-enum) defs since they're identical across
/// project and patch schemas and building them instantiates every module.
fn module_state_defs() -> &'static ModuleStateDefs {
    static CELL: OnceLock<ModuleStateDefs> = OnceLock::new();
    CELL.get_or_init(build_module_state_defs)
}

fn build_module_state_defs() -> ModuleStateDefs {
    let mut branches: Vec<Value> = ALL_MODULE_TYPES
        .iter()
        .filter_map(|&mt| get_descriptor(mt).map(|desc| module_branch(mt, &desc)))
        .collect();

    let mut counts: BTreeMap<Vec<String>, usize> = BTreeMap::new();
    for branch in &branches {
        walk_enums(branch, &mut |arr| {
            *counts.entry(arr.to_vec()).or_insert(0) += 1;
        });
    }

    let promoted: BTreeMap<Vec<String>, String> = counts
        .iter()
        .filter(|(_, c)| **c >= 3)
        .enumerate()
        .map(|(idx, (key, _))| (key.clone(), format!("SharedEnum{}", idx + 1)))
        .collect();

    for branch in &mut branches {
        rewrite_enums(branch, &promoted);
    }

    let shared_enums: BTreeMap<String, Value> = promoted
        .into_iter()
        .map(|(enum_arr, name)| {
            let hint = enum_arr
                .iter()
                .take(3)
                .cloned()
                .collect::<Vec<_>>()
                .join(", ");
            let suffix = if enum_arr.len() > 3 { ", …" } else { "" };
            let def = json!({
                "description": format!("Shared enum ({} entries): {hint}{suffix}", enum_arr.len()),
                "type": "string",
                "enum": enum_arr,
            });
            (name, def)
        })
        .collect();

    let module_state = json!({
        "description": "State of a single module. The `type` discriminator selects which parameter set is valid.",
        "oneOf": branches
    });

    ModuleStateDefs {
        module_state,
        shared_enums,
    }
}

/// Replace the generic `$defs.ModuleState` with a `oneOf` over every entry in
/// `ALL_MODULE_TYPES`, and inject the shared choice-enum defs that branches
/// reference via `$ref`. Also strips the auto-derived `ParamValue` def: it
/// becomes orphan once the strict `additionalProperties: false` is in place
/// on module `parameters`.
fn tighten_module_state(root: &mut Value) {
    let Some(defs) = root.get_mut("$defs").and_then(Value::as_object_mut) else {
        return;
    };

    let cached = module_state_defs();
    defs.insert("ModuleState".to_string(), cached.module_state.clone());
    for (name, def) in &cached.shared_enums {
        defs.insert(name.clone(), def.clone());
    }
    defs.remove("ParamValue");
}

/// Extract the string-enum tuple from a schema fragment, if any.
fn read_string_enum(map: &serde_json::Map<String, Value>) -> Option<Vec<String>> {
    let t = map.get("type")?.as_str()?;
    if t != "string" {
        return None;
    }
    let arr = map.get("enum")?.as_array()?;
    arr.iter().map(|v| v.as_str().map(String::from)).collect()
}

/// Visit every `{"type": "string", "enum": [strings]}` fragment and call `f`
/// with the enum string list.
fn walk_enums<F: FnMut(&[String])>(value: &Value, f: &mut F) {
    match value {
        Value::Object(map) => {
            if let Some(strings) = read_string_enum(map) {
                f(&strings);
            }
            for v in map.values() {
                walk_enums(v, f);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                walk_enums(v, f);
            }
        }
        _ => {}
    }
}

/// Replace every inline `{"type": "string", "enum": [...]}` fragment whose
/// content matches a key in `promoted` with `{"$ref": "#/$defs/<name>"}`.
fn rewrite_enums(value: &mut Value, promoted: &std::collections::BTreeMap<Vec<String>, String>) {
    match value {
        Value::Object(map) => {
            let replace_with: Option<String> =
                read_string_enum(map).and_then(|s| promoted.get(&s).cloned());
            if let Some(name) = replace_with {
                map.clear();
                map.insert("$ref".to_string(), Value::String(format!("#/$defs/{name}")));
                return;
            }
            for v in map.values_mut() {
                rewrite_enums(v, promoted);
            }
        }
        Value::Array(arr) => {
            for v in arr {
                rewrite_enums(v, promoted);
            }
        }
        _ => {}
    }
}

/// Build the `oneOf` branch schema for a single module type.
fn module_branch(mt: ModuleType, desc: &ModuleDescriptor) -> Value {
    let type_id = serde_plain_snake_case(mt);
    let id_pattern = format!("^{}-\\d+$", mt.prefix());

    let mut param_props = serde_json::Map::new();
    for param in &desc.parameters {
        param_props.insert(param.type_id.clone(), parameter_schema(param));
    }

    let mut header = format!("{} ({})", desc.name, type_id);
    if !desc.description.is_empty() {
        header.push_str(" — ");
        header.push_str(&desc.description);
    }

    json!({
        "title": desc.name,
        "description": header,
        "type": "object",
        "properties": {
            "id": {
                "description": format!("Module instance ID, e.g. `{}-1`.", mt.prefix()),
                "type": "string",
                "pattern": id_pattern
            },
            "type": {
                "description": "Module type discriminator.",
                "const": type_id
            },
            "position": { "$ref": "#/$defs/Position" },
            "description": {
                "description": "Free-text per-instance note (distinct from the module *type* description above). Omitted when empty.",
                "type": "string"
            },
            "parameters": {
                "description": "Parameter values for this module.",
                "type": "object",
                "properties": param_props,
                "additionalProperties": false,
                "default": {}
            },
            "scripts": {
                "description": "Per-slot YAMS control scripts (Step 2), keyed by 1-based slot number as a string (e.g. `\"1\"`). Held separate from `parameters` because a script is canonical source text compiled on load, not a descriptor-driven value. Omitted when empty.",
                "type": "object",
                "additionalProperties": { "type": "string" },
                "default": {}
            }
        },
        "required": ["id", "type", "position"]
    })
}

/// Build a JSON Schema fragment for a single parameter.
///
/// - Choice parameters accept the choice ID string (canonical).
/// - The sample-id object form (`{"sample_id": N}`) is only valid on
///   `Sampler::SampleSelect`. Other numeric params get a plain number with
///   the descriptor's `min`/`max`/`default` applied (the four formerly
///   normalized-then-remapped params now wrap dedicated semantic newtypes,
///   so on-disk values match the descriptor range directly).
fn parameter_schema(param: &ParameterDescriptor) -> Value {
    let mut description = param.description.clone();
    let unit_suffix = param.unit.suffix();
    if !unit_suffix.trim().is_empty() {
        if !description.is_empty() {
            description.push_str(" — ");
        }
        description.push_str(&format!("unit: {}", unit_suffix.trim()));
    }

    // Mod-matrix source/destination are free-form address strings ("flt-1.cutoff",
    // "lfo-1.out", or a macro id), not the legacy enum — so both old enum ids and
    // new addresses validate (S1.2 / S1.3).
    if matches!(
        param.id,
        Param::ModMatrix(
            synth_core::params::ModMatrixParam::SlotDestination(..)
                | synth_core::params::ModMatrixParam::SlotSource(..)
        )
    ) {
        let mut schema = json!({ "title": param.name, "type": "string" });
        if !description.is_empty() {
            schema["description"] = json!(description);
        }
        return schema;
    }

    if let Some(choices) = &param.choices {
        let ids: Vec<Value> = choices.iter().map(|c| json!(c.id)).collect();
        let mut schema = json!({
            "title": param.name,
            "type": "string",
            "enum": ids,
        });
        if !description.is_empty() {
            schema["description"] = json!(description);
        }
        return schema;
    }

    if matches!(param.id, Param::Sampler(SamplerParam::SampleSelect(_))) {
        let mut schema = json!({
            "title": param.name,
            "type": "object",
            "properties": {
                "sample_id": { "type": "integer", "minimum": 0 }
            },
            "required": ["sample_id"]
        });
        if !description.is_empty() {
            schema["description"] = json!(description);
        }
        return schema;
    }

    // Bool-kind params are serialized by `save_project` as JSON booleans
    // (`ParamValue::Bool`), but older/canonical projects store them as the numeric
    // `0.0`/`1.0` form. Accept both so a binary-saved project (booleans) and a
    // legacy/hand-authored one (numbers) both validate. `minimum`/`maximum` apply
    // only to the numeric form (JSON Schema ignores them for booleans).
    if matches!(param.kind, synth_core::ParamKind::Bool) {
        let mut schema = json!({
            "title": param.name,
            "type": ["number", "boolean"],
            "minimum": param.range.min,
            "maximum": param.range.max,
            "default": param.range.default,
        });
        if !description.is_empty() {
            schema["description"] = json!(description);
        }
        return schema;
    }

    let mut schema = json!({
        "title": param.name,
        "type": "number",
        "minimum": param.range.min,
        "maximum": param.range.max,
        "default": param.range.default,
    });
    if !description.is_empty() {
        schema["description"] = json!(description);
    }
    schema
}

/// Match the serde `rename_all = "snake_case"` output for `ModuleType`. This
/// is the string saved files use in their `type` discriminator; the
/// descriptor's `type_id` is a separate UI-facing label and does not always
/// match (e.g. `SubOscillator` → `sub_oscillator` here vs `sub_osc` in the
/// descriptor).
fn serde_plain_snake_case(mt: ModuleType) -> String {
    serde_json::to_value(mt)
        .ok()
        .and_then(|v| v.as_str().map(String::from))
        .unwrap_or_else(|| format!("{:?}", mt))
}
