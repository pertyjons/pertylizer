//! Field-address witnesses only: no V1 conversion, source admission or audio claim.
use std::collections::{BTreeMap, BTreeSet};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use synth_project_v2::{
    editor::{GraphLayout, NodeLayout},
    mod_grid::{ModGridConfig, ModGridDefinition, ModGridEdge, ModGridNode},
    note_grid::{NoteGrid, NoteGridConfig, NoteGridEdge, NoteGridNode},
};

fn mapping() -> Value {
    serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/note-mod-graph-fields.json"
    ))
    .unwrap()
}
fn checked<T: Serialize + DeserializeOwned>(value: &Value) -> Value {
    let typed: T = serde_json::from_str(&value.to_string()).unwrap();
    serde_json::to_value(typed).unwrap()
}
fn note_cases() -> BTreeMap<String, Value> {
    let configurations = [
        ("scale_quantize", json!({"root":2,"mask":4095})),
        (
            "chord",
            json!({"intervals":[0,4,7],"strum":5,"direction":"down","selection":"all"}),
        ),
        (
            "humanize",
            json!({"velocity":0.2,"gate":0.3,"seed":"18446744073709551615"}),
        ),
        (
            "euclidean",
            json!({"steps":17,"pulses":12,"rotation":2,"step_length":240,"pitch":60,"velocity":0.7}),
        ),
        ("probability_gate", json!({"probability":0.4,"seed":"123"})),
        (
            "note_lfo",
            json!({"shape":"triangle","period":960,"phase":0.25,"depth":0.8}),
        ),
        ("step_lfo", json!({"steps":[0.1,0.5,0.9],"step_length":120})),
        (
            "envelope",
            json!({"attack":30,"decay":480,"peak":0.9,"trigger":"stream_onset"}),
        ),
        (
            "script",
            json!({"source":"Authored source; not compiled by this oracle."}),
        ),
        (
            "delay",
            json!({"version":2,"delay":240,"repeats":3,"feedback":0.5}),
        ),
        ("ratchet", json!({"step_length":120,"count":4,"decay":0.5})),
    ];
    let mut cases: BTreeMap<_, _> = configurations
        .into_iter()
        .map(|(kind, fields)| {
            (
                format!("note.{kind}"),
                checked::<NoteGridConfig>(&json!({kind:fields})),
            )
        })
        .collect();
    cases.insert(
        "note.chord.prefix".into(),
        checked::<NoteGridConfig>(&json!({
            "chord":{"intervals":[-12,0,3,7,11,16,23,31],"selection":{"prefix":255},"strum":5,"direction":"down"}
        })),
    );
    for (kind, rate) in [
        ("quarter", json!("quarter")),
        ("ticks", json!({"ticks":40})),
        ("milli_hertz", json!({"milli_hertz":50_000})),
    ] {
        cases.insert(
            format!("note.arpeggiator.{kind}"),
            checked::<NoteGridConfig>(&json!({
                "arpeggiator":{"mode":"custom","rate":rate,"octaves":2,"gate":0.75,
                "swing":0.2,"velocity":"ramp_up","latch":true,"legato":true,
                "continuous_phase":true,"custom":[-12,7,19]}
            })),
        );
    }
    cases
}
fn mod_cases() -> BTreeMap<String, Value> {
    let mut cases = BTreeMap::new();
    for (name, seed) in [
        ("seed", json!("18446744073709551615")),
        ("null", Value::Null),
    ] {
        cases.insert(
            format!("mod.module.{name}"),
            checked::<ModGridConfig>(&json!({
                "module":{"definition":{"lfo":{"waveform":"Triangle","rate":0.5,
                "depth":0.625,"phase":0.125,"tempo_sync":false,"sync_division":0.25,
                "retrigger":true}},"seed":seed}
            })),
        );
    }
    for (case, config) in [
        (
            "mod.macro",
            json!({"macro":{"name":"Amount","value":0.375}}),
        ),
        (
            "mod.transport",
            json!({"transport":{"source":"beat_phase"}}),
        ),
        (
            "mod.midi_cc.channel",
            json!({"midi_cc":{"version":2,"cc":127,"channel":{"channel_request":255}}}),
        ),
        (
            "mod.midi_cc.omni",
            json!({"midi_cc":{"version":2,"cc":12,"channel":{"omni":{}}}}),
        ),
        (
            "mod.audio_tap.track",
            json!({"audio_tap":{"source":{"track_source_channel":{"track":"200","position":"pre_fader"}}}}),
        ),
        (
            "mod.audio_tap.master",
            json!({"audio_tap":{"source":{"point":{"owner":{"bus":"300"},"position":"pre_fader"}}}}),
        ),
        (
            "mod.target",
            json!({"target":{"target":{"relative":"this_track_pitch"},"amount":-12.5,"combine":"add"}}),
        ),
    ] {
        cases.insert(case.to_owned(), checked::<ModGridConfig>(&config));
    }
    cases
}
fn cases() -> BTreeMap<String, Value> {
    let mut cases = note_cases();
    cases.extend(mod_cases());
    for (suffix, color) in [("null", Value::Null), ("color", json!([11, 22, 33, 255]))] {
        cases.insert(
            format!("note.graph.{suffix}"),
            checked::<NoteGrid>(&json!({
                "id":"1","name":"Notes","description":"Intent","color":color,
                "nodes":[],"edges":[],"output":"source"
            })),
        );
        cases.insert(
            format!("mod.graph.{suffix}"),
            checked::<ModGridDefinition>(&json!({
                "id":"1","name":"Modulation","description":"Intent","color":color,
                "version":2,"scope":"global","assigned_tracks":[],"nodes":[],"edges":[]
            })),
        );
    }
    cases.insert(
        "mod.graph.assigned".to_owned(),
        checked::<ModGridDefinition>(&json!({
            "id":"1","name":"Hosts","description":"Bindings","color":null,
            "version":2,"scope":"track","assigned_tracks":["400","300"],"nodes":[],"edges":[]
        })),
    );
    cases.insert("note.node".to_owned(), checked::<NoteGridNode>(&json!({
        "id":"2","description":"Node text","config":{"humanize":{"velocity":0.2,"gate":0.3,"seed":"7"}}
    })));
    cases.insert(
        "mod.node".to_owned(),
        checked::<ModGridNode>(&json!({
            "id":"2","description":"Node text","config":{"macro":{"name":"Amount","value":0.5}}
        })),
    );
    cases.insert(
        "note.edge".to_owned(),
        checked::<NoteGridEdge>(&json!({
            "id":"3","from":"2","to":"4","signal":"value","input":{"control":"threshold"}
        })),
    );
    cases.insert(
        "mod.edge".to_owned(),
        checked::<ModGridEdge>(&json!({
            "id":"3","from":{"node":"2","port":"out"},"to":{"node":"4","port":"in"}
        })),
    );
    for kind in ["note", "mod"] {
        cases.insert(
            format!("{kind}.layout_node"),
            checked::<NodeLayout>(&json!({
                "node":"2","position":{"x":-12.5,"y":10.25}
            })),
        );
    }
    cases.insert(
        "editor.layout".into(),
        checked::<GraphLayout>(&json!({
            "version":2,"id":"600","scope":{"kind":"graph","graph":"1"},"nodes":[],"groups":[],"viewport":null
        })),
    );
    cases.insert(
        "editor.layout.instrument".into(),
        checked::<GraphLayout>(&json!({
            "version":2,"id":"601","scope":{"kind":"instrument","instrument":"200"},
            "nodes":[],"groups":[],"viewport":null
        })),
    );
    cases.insert("note.graph.node_terminal".into(), checked::<NoteGrid>(&json!({
        "id":"1","name":"Notes","description":"Intent","color":null,
        "nodes":[{"id":"2","description":"Node text","config":{"scale_quantize":{"root":0,"mask":4095}}}],
        "edges":[],"output":{"node":"2"}
    })));
    cases.insert(
        "note.edge.notes".into(),
        checked::<NoteGridEdge>(&json!({
            "id":"3","from":"2","to":"4","signal":"notes","input":"notes"
        })),
    );
    cases
}
fn target(value: &Value, parts: &[&str], unit_object: bool) -> Result<(), String> {
    let Some((part, remaining)) = parts.split_first() else {
        return if !value.is_array() && (!value.is_object() || (unit_object && value == &json!({})))
        {
            Ok(())
        } else {
            Err("target is a container rather than a scalar/unit field".into())
        };
    };
    if *part == "*" {
        let array = value.as_array().ok_or("wildcard is not an array")?;
        if array.is_empty() {
            return Err("wildcard has no element witness".into());
        }
        for element in array {
            target(element, remaining, unit_object)?;
        }
        return Ok(());
    }
    let child = value
        .pointer(&format!("/{part}"))
        .ok_or_else(|| format!("missing field {part}"))?;
    target(child, remaining, unit_object)
}
fn component(case: &str) -> String {
    case.split('.').take(2).collect::<Vec<_>>().join(".")
}
fn below(pointer: &str, prefix: &str) -> bool {
    pointer == prefix || pointer.starts_with(&format!("{prefix}/"))
}
fn delegated(case: &str, pointer: &str) -> bool {
    let prefixes: &[&str] = match component(case).as_str() {
        "note.node" | "mod.node" => &["/config"],
        "note.graph" | "mod.graph" => &["/nodes", "/edges"],
        "editor.layout" => &["/nodes"],
        _ => &[],
    };
    prefixes.iter().any(|prefix| below(pointer, prefix))
}
fn address(
    address: &Value,
    cases: &BTreeMap<String, Value>,
    used: &mut BTreeSet<String>,
    subtree: bool,
) -> Result<(String, String), String> {
    let case = address["case"].as_str().ok_or("missing case")?;
    let pointer = address["pointer"].as_str().ok_or("missing pointer")?;
    if delegated(case, pointer) {
        return Err("field belongs to a delegated component".into());
    }
    let value = cases
        .get(case)
        .ok_or_else(|| format!("unknown case {case}"))?;
    if subtree {
        let value = value.pointer(pointer).ok_or("missing reserved subtree")?;
        if !value.is_object() || value.as_object().is_some_and(serde_json::Map::is_empty) {
            return Err("reserved subtree needs an object witness".into());
        }
    } else if case == "editor.layout" && pointer == "/groups" {
        if value.pointer(pointer) != Some(&json!([])) {
            return Err("initial group-list witness must be an empty typed list".into());
        }
    } else {
        let parts: Vec<_> = pointer
            .strip_prefix('/')
            .ok_or("invalid pointer")?
            .split('/')
            .collect();
        target(
            value,
            &parts,
            case == "mod.midi_cc.omni" && pointer == "/midi_cc/channel/omni",
        )
        .map_err(|error| format!("{case}{pointer}: {error}"))?;
    }
    used.insert(case.to_owned());
    Ok((component(case), pointer.to_owned()))
}
fn leaves(value: &Value, case: &str, path: &str, result: &mut BTreeSet<String>) {
    if delegated(case, path) {
        return;
    }
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (key, child) in fields {
                leaves(child, case, &format!("{path}/{key}"), result);
            }
        }
        Value::Array(values) if !values.is_empty() => {
            for (index, child) in values.iter().enumerate() {
                let part = if path == "/color" {
                    index.to_string()
                } else {
                    "*".into()
                };
                leaves(child, case, &format!("{path}/{part}"), result);
            }
        }
        _ => {
            result.insert(path.to_owned());
        }
    }
}
fn reserved_targets(
    map: &Value,
    cases: &BTreeMap<String, Value>,
    used: &mut BTreeSet<String>,
) -> Result<Vec<(String, String, bool)>, String> {
    let mut reserved = Vec::new();
    for law in map["unqualified_targets"]
        .as_object()
        .ok_or("missing target laws")?
        .values()
    {
        let subtree = match law["scope"].as_str() {
            Some("subtree") => true,
            Some("field") => false,
            _ => return Err("unknown target-law scope".into()),
        };
        for target in law["targets"]
            .as_array()
            .ok_or("missing target-law addresses")?
        {
            let (kind, pointer) = address(target, cases, used, subtree)?;
            reserved.push((kind, pointer, subtree));
        }
    }
    Ok(reserved)
}
fn check_owners(owners: &BTreeMap<(String, String), BTreeSet<String>>) -> Result<(), String> {
    let aliases: BTreeMap<_, _> = ["note", "mod"]
        .into_iter()
        .map(|kind| {
            (
                (format!("{kind}.node"), "/id".to_owned()),
                BTreeSet::from([
                    format!(".song.{kind}_graphs[].nodes{{key}}"),
                    format!(".song.{kind}_graphs[].node_descriptions{{key}}"),
                ]),
            )
        })
        .collect();
    for (key, expected) in &aliases {
        if owners.get(key) != Some(expected) {
            return Err(format!("identity join owners differ: {key:?}"));
        }
    }
    for (key, sources) in owners {
        if sources.len() > 1 && aliases.get(key) != Some(sources) {
            return Err(format!("multiple source fields claim one target: {key:?}"));
        }
    }
    Ok(())
}
fn check(map: &Value, cases: &BTreeMap<String, Value>) -> Result<(), String> {
    let mut used = BTreeSet::new();
    let mut owners: BTreeMap<_, BTreeSet<_>> = BTreeMap::new();
    for (source, row) in map["fields"].as_object().ok_or("missing fields")? {
        if row["status"] == "gap" {
            continue;
        }
        if row["status"] != "field_address" {
            return Err(format!("{source}: unknown status"));
        }
        for target in row["targets"].as_array().ok_or("missing targets")? {
            let key = address(target, cases, &mut used, false)?;
            owners.entry(key).or_default().insert(source.clone());
        }
    }
    check_owners(&owners)?;
    let reserved = reserved_targets(map, cases, &mut used)?;
    for (kind, pointer, subtree) in &reserved {
        if owners.keys().any(|(owner_kind, path)| {
            owner_kind == kind && (path == pointer || (*subtree && below(path, pointer)))
        }) {
            return Err(format!(
                "source claims an unqualified target field: {kind}{pointer}"
            ));
        }
    }
    for (case, value) in cases {
        let kind = component(case);
        let mut fields = BTreeSet::new();
        leaves(value, case, "", &mut fields);
        for path in fields {
            let covered = owners.contains_key(&(kind.clone(), path.clone())) ||
                // Empty vectors share their element field's coverage. Every
                // mapped wildcard separately requires a nonempty witness.
                owners.contains_key(&(kind.clone(), format!("{path}/*"))) ||
                reserved.iter().any(|(owner_kind, pointer, subtree)| owner_kind == &kind &&
                    (pointer == &path || (*subtree && below(&path, pointer))));
            if !covered {
                return Err(format!("unclaimed witnessed target field: {case}{path}"));
            }
        }
    }
    if used != cases.keys().cloned().collect() {
        return Err("fixture/component coverage differs".into());
    }
    Ok(())
}

#[test]
fn every_declared_address_names_a_real_serialized_scalar_or_unit_field() {
    check(&mapping(), &cases()).unwrap();
}
#[test]
fn wrong_fields_containers_and_missing_components_are_observed_to_fail() {
    let source = ".song.note_graphs[].nodes{}.Euclidean.steps";
    for pointer in ["/euclidean/misspelled", "/euclidean"] {
        let mut map = mapping();
        map["fields"][source]["targets"][0]["pointer"] = json!(pointer);
        assert!(check(&map, &cases()).is_err());
    }
    let mut map = mapping();
    map["fields"][source]["targets"][0]["case"] = json!("note.not_a_component");
    assert!(check(&map, &cases()).is_err());
}
#[test]
fn wildcards_visit_every_element_and_require_a_nonempty_array_witness() {
    let mut fixtures = cases();
    fixtures.get_mut("note.step_lfo").unwrap()["step_lfo"]["steps"][2] = json!({"uncovered":3});
    assert!(check(&mapping(), &fixtures).is_err());
    fixtures.get_mut("note.step_lfo").unwrap()["step_lfo"]["steps"] = json!([]);
    assert!(check(&mapping(), &fixtures).is_err());
}

#[test]
fn shared_fields_and_case_variant_aliases_require_the_exact_identity_join() {
    for (source, case, pointer) in [
        (
            ".song.note_graphs[].nodes{}.Euclidean.pulses",
            "note.euclidean",
            "/euclidean/steps",
        ),
        (".song.mod_graphs[].description", "mod.graph.color", "/name"),
        (
            ".song.note_graphs[].node_descriptions{}",
            "note.node",
            "/id",
        ),
    ] {
        let mut map = mapping();
        map["fields"][source]["targets"][0] = json!({"case":case,"pointer":pointer});
        assert!(check(&map, &cases()).is_err());
    }
}
#[test]
fn target_construction_fields_cannot_be_claimed_as_existing_source_fields() {
    let mut map = mapping();
    map["fields"][".song.note_graphs[].description"]["targets"][0]["pointer"] = json!("/output");
    assert!(check(&map, &cases()).is_err());
}

#[test]
fn embedded_configurations_cannot_hide_an_extra_source_claim() {
    for (source, case, pointer) in [
        (
            ".song.note_graphs[].node_descriptions{}",
            "note.node",
            "/config/humanize/velocity",
        ),
        (
            ".song.mod_graphs[].node_descriptions{}",
            "mod.node",
            "/config/macro/value",
        ),
    ] {
        let mut map = mapping();
        map["fields"][source]["targets"]
            .as_array_mut()
            .unwrap()
            .push(json!({"case":case,"pointer":pointer}));
        assert!(check(&map, &cases()).is_err());
    }
}
#[test]
fn unresolved_subtrees_and_unclaimed_witness_fields_are_observed_to_fail() {
    let mut map = mapping();
    map["fields"][".song.mod_graphs[].nodes{}.Target.combine"]["targets"][0]["pointer"] =
        json!("/target/target/relative");
    assert!(check(&map, &cases()).is_err());
    let mut map = mapping();
    map["fields"][".song.mod_graphs[].nodes{}.Module.seed"]["targets"]
        .as_array_mut()
        .unwrap()
        .push(json!({"case":"mod.module.seed","pointer":"/module/definition/lfo/rate"}));
    assert!(check(&map, &cases()).is_err());
    let mut map = mapping();
    map["fields"][".song.note_graphs[].description"]["status"] = json!("gap");
    assert!(
        check(&map, &cases())
            .unwrap_err()
            .contains("unclaimed witnessed target field")
    );
}
