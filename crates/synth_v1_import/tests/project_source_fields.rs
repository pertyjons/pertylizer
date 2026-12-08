//! Project-source component projections: field addresses, never conversion proof.
#[path = "../../synth_project_v2/tests/support/note_rack_fixture.rs"]
mod canonical_fixture;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use synth_project_v2::{
    document::*, editor::*, graph::*, notes::*, patterns::Pattern, timeline::PatternPlacement,
    transport::*,
};

fn map() -> Value {
    serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/project-source-fields.json"
    ))
    .unwrap()
}
fn checked<T: Serialize + DeserializeOwned>(value: &Value) -> Value {
    serde_json::to_value(serde_json::from_str::<T>(&value.to_string()).unwrap()).unwrap()
}
fn project(value: &Value, fields: &[&str]) -> Value {
    fields
        .iter()
        .map(|key| ((*key).to_owned(), value.get(*key).unwrap().clone()))
        .collect()
}
fn performance() -> Value {
    json!({"midi_channel":{"channel":3},"key_range":{"low":24,"high":108},
        "transpose":-7.5,"max_voices":32,"allocation_mode":"polyphonic","stealing_strategy":"oldest",
        "oversampling":"two","unison_detune":12.5,"unison_spread":0.3,
        "velocity_amp_sensitivity":0.4,"velocity_filter_sensitivity":0.6,
        "tuning":synth_project_v2::tuning::TuningSelection::ProjectDefault{},"preview_octave":-2,"glide_override":null,"sidechain":null})
}
fn graph() -> Value {
    json!({"id":"4","nodes":[],"edges":[],"output":null})
}
fn patch_metadata() -> Value {
    json!({"name":"Patch","version":"2.5","description":"Intent","notes":"Usage",
        "author":null,"color":null,"tags":["one","two"]})
}
fn instrument() -> Value {
    checked::<InstrumentInstance>(&json!({"id":"1","name":"Instrument","description":"Intent",
        "category":"lead","color":null,"performance":performance(),"trim":1.0,
        "patch":{"id":"2","metadata":patch_metadata(),"graph":graph(),"output_trim":1.0},
        "channel":{"id":"3","mix":{"volume":0.6,"pan":-0.2,"mute":true},"inserts":graph(),"insert_order":[]}}))
}
fn metadata_cases() -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    result.insert("project.metadata.null".into(), checked::<ProjectMetadata>(&json!({
        "name":"Project","description":"Description","song_author":"Free-form author","author":null})));
    for kind in ["project", "patch"] {
        result.insert(format!("{kind}.author"), checked::<Author>(&json!({
            "name":"Author","email":"author@example.test","website":"https://example.test","license":"CC0"})));
    }
    result.insert(
        "patch.metadata.null".into(),
        project(
            &checked::<PatchMetadata>(&patch_metadata()),
            &["name", "version", "description", "notes", "author", "tags"],
        ),
    );
    result.insert(
        "instrument.header".into(),
        project(&instrument(), &["id", "name", "description"]),
    );
    result.insert(
        "instrument.performance".into(),
        project(
            &checked::<PerformanceSettings>(&performance()),
            &[
                "midi_channel",
                "key_range",
                "transpose",
                "max_voices",
                "allocation_mode",
                "stealing_strategy",
                "oversampling",
                "unison_detune",
                "unison_spread",
                "velocity_amp_sensitivity",
                "velocity_filter_sensitivity",
                "preview_octave",
            ],
        ),
    );
    let mut omni = performance();
    omni["midi_channel"] = json!({"omni":{}});
    result.insert(
        "instrument.performance.omni".into(),
        project(&checked::<PerformanceSettings>(&omni), &["midi_channel"]),
    );
    result.insert(
        "instrument.channel_mix".into(),
        checked::<ChannelMix>(&json!({"volume":0.6,"pan":-0.2,"mute":true})),
    );
    result.insert("instrument.channel_order".into(), project(&checked::<ChannelStrip>(&json!({
        "id":"3","mix":{"volume":1.0,"pan":0.0,"mute":false},"inserts":graph(),"insert_order":["5","6"]})), &["insert_order"]));
    let (mut candidate, _) = canonical_fixture::fixture();
    candidate.default_glide = serde_json::from_str("0.125").unwrap();
    result.insert(
        "project.defaults".into(),
        project(
            &serde_json::to_value(candidate).unwrap(),
            &["default_glide"],
        ),
    );
    result.insert(
        "editor.row_grid".into(),
        checked::<EditorRowGrid>(&json!({"rows":64,"ticks_per_row":240})),
    );
    result.insert(
        "editor.note_lane".into(),
        project(
            &checked::<NoteLaneIntent>(&json!({"note":"10","lane":0})),
            &["lane"],
        ),
    );
    result
}
fn graph_metadata_cases() -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    for kind in ["instrument", "master", "return"] {
        let node = checked::<GraphNode>(
            &json!({"id":"5","description":"Node intent","definition":{"lfo":{
            "waveform":"Triangle","rate":0.5,"depth":0.625,"phase":0.125,"tempo_sync":false,"sync_division":0.25,"retrigger":true}}}),
        );
        result.insert(
            format!("{kind}.node"),
            project(&node, &["id", "description"]),
        );
        result.insert(
            format!("{kind}.layout_node"),
            project(
                &checked::<NodeLayout>(&json!({"node":"5","position":{"x":-12.5,"y":24.5}})),
                &["position"],
            ),
        );
    }
    result.insert(
        "patch.edge".into(),
        project(
            &checked::<GraphEdge>(
                &json!({"id":"7","from":{"node":"5","port":"out"},"to":{"node":"6","port":"in"}}),
            ),
            &["from", "to"],
        ),
    );
    let group = checked::<ModuleGroup>(&json!({"id":"8","name":"Group","color":null,
        "position":{"x":1.5,"y":-2.5},"collapsed":true,"members":["5","6"],"inputs":[],"outputs":[]}));
    result.insert(
        "group.header".into(),
        project(
            &group,
            &["id", "name", "color", "position", "collapsed", "members"],
        ),
    );
    for side in ["inputs", "outputs"] {
        result.insert(
            format!("group.{side}"),
            checked::<ExposedPort>(&json!({"label":"Authored label","node":"5","port":if side=="inputs" {"in"}else{"out"}})),
        );
    }
    result
}
fn note_cases() -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    let note = checked::<Note>(
        &json!({"id":"10","start":120,"duration":0,"pitch":64,"velocity":0.7,
        "legato":true,"glide":null,"expression":null,"ornament":null,"note_graph":null}),
    );
    result.insert("note.header.null".into(), note);
    let pattern = checked::<Pattern>(
        &json!({"id":"9","name":"Pattern","description":"Intent","length":960,
        "notes":[],"note_order":[],"node_slots":[],"automation":[],"note_graph":null}),
    );
    result.insert(
        "pattern.header".into(),
        project(
            &pattern,
            &["id", "name", "description", "length", "note_graph"],
        ),
    );
    for (kind, from) in [
        ("semitones", json!({"semitones":-12.5})),
        ("pitch", json!({"pitch":60})),
    ] {
        let value =
            checked::<NoteGlide>(&json!({"from":from,"time":125.0,"interpolation":"continuous"}));
        result.insert(
            format!("note.glide.{kind}"),
            if kind == "pitch" {
                project(&value, &["from"])
            } else {
                value
            },
        );
    }
    result.insert(
        "note.expression.null".into(),
        checked::<NoteExpression>(&json!({
        "vibrato":null,"accent":1.25,"gate":0.75,"ghost":true,"probability":0.6})),
    );
    result.insert(
        "note.vibrato".into(),
        checked::<Vibrato>(&json!({"depth":0.25,"rate":5.5,"delay":25.0,"shape":"triangle"})),
    );
    result.insert(
        "note.ornament".into(),
        checked::<Ornament>(&json!({"count":3,"spacing":0,"spacing_curve":"even",
        "dynamics":"crescendo","placement":"lead_in","pitch_offset":-2.0,"grace_gate":0.5})),
    );
    result.insert("pattern.placement".into(),project(&checked::<PatternPlacement>(&json!({"id":"11","pattern":"9","track":"12",
        "start":960,"length_override":0,"loop_mode":"repeat","transpose":7.5,"gain":0.5,"node_bindings":[]})),
        &["pattern","track","start","length_override","loop_mode","transpose","gain"]));
    result
}
fn routing_cases() -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    let metadata = json!({"name":"Lane","description":"Intent","color":[11,22,33,255]});
    let mix = json!({"volume":0.75,"pan":-0.3,"mute":true});
    let track = checked::<InstrumentTrack>(
        &json!({"id":"12","metadata":metadata,"instrument":"1","mix":mix,"sends":[],"automation":[]}),
    );
    let bus = checked::<ReturnBus>(
        &json!({"id":"13","metadata":metadata,"mix":mix,"effects":graph(),"effect_order":[],"sends":[]}),
    );
    for (kind, value) in [("track", track), ("return", bus)] {
        result.insert(
            format!("{kind}.header"),
            project(
                &value,
                if kind == "track" {
                    &["id", "instrument"]
                } else {
                    &["id"]
                },
            ),
        );
        let mut metadata = value["metadata"].clone();
        metadata["color"].as_array_mut().unwrap().truncate(3);
        // The projection selects source RGB roles after typed RGBA serialization.
        result.insert(format!("{kind}.metadata"), metadata);
        result.insert(format!("{kind}.mix"), value["mix"].clone());
    }
    result.insert(
        "track.send".into(),
        checked::<TrackSendBinding>(
            &json!({"target":"13","level":0.4,"pre_fader":true,"enabled":false}),
        ),
    );
    result.insert(
        "return.send".into(),
        checked::<ReturnSend>(&json!({"target":"14","level":0.3,"enabled":true})),
    );
    result.insert(
        "master.bus".into(),
        project(
            &checked::<MasterBus>(
                &json!({"id":"15","volume":0.8,"effects":graph(),"effect_order":[]}),
            ),
            &["volume"],
        ),
    );
    result
}
fn transport_cases() -> BTreeMap<String, Value> {
    let mut result = BTreeMap::new();
    result.insert("transport.defaults".into(),project(&checked::<Transport>(&json!({"default_tempo":123.5,"tempo_changes":[],
        "default_meter":{"numerator":7,"denominator":8},"meter_changes":[],"loop_region":null,"sections":[]})), &["default_tempo","default_meter"]));
    result.insert("transport.optional_loop".into(),project(&checked::<Transport>(&json!({"default_tempo":120.0,"tempo_changes":[],
        "default_meter":{"numerator":4,"denominator":4},"meter_changes":[],"loop_region":null,"sections":[]})),&["loop_region"]));
    result.insert(
        "transport.loop".into(),
        checked::<TransportLoop>(&json!({"start":240,"end":1920,"enabled":false})),
    );
    result.insert(
        "transport.tempo_change".into(),
        checked::<TempoChange>(&json!({"at":960,"bpm":135.5,"shape":"linear_period"})),
    );
    result.insert(
        "transport.meter_change".into(),
        checked::<MeterChange>(&json!({"at":1920,"meter":{"numerator":3,"denominator":4}})),
    );
    let mut section = checked::<Section>(
        &json!({"id":"16","name":"Part","kind":"verse","start":240,"length":960,"color":[11,22,33,255]}),
    );
    section["color"].as_array_mut().unwrap().truncate(3);
    result.insert("transport.section".into(), section);
    result
}
fn cases() -> BTreeMap<String, Value> {
    let mut all = metadata_cases();
    all.extend(graph_metadata_cases());
    all.extend(note_cases());
    all.extend(routing_cases());
    all.extend(transport_cases());
    all
}
fn targets(value: &Value, path: &str, out: &mut BTreeSet<String>) {
    match value {
        Value::Object(fields) if !fields.is_empty() => {
            for (name, child) in fields {
                targets(child, &format!("{path}/{name}"), out);
            }
        }
        Value::Array(items) if !items.is_empty() => {
            for (index, child) in items.iter().enumerate() {
                let part = if path.ends_with("/color") {
                    index.to_string()
                } else {
                    "*".into()
                };
                targets(child, &format!("{path}/{part}"), out);
            }
        }
        _ => {
            out.insert(path.to_owned());
        }
    }
}
fn check(data: &Value, cases: &BTreeMap<String, Value>) -> Result<(), String> {
    let mut owned: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (source, row) in data["fields"].as_object().ok_or("fields")? {
        if row["status"] != "field_address" {
            continue;
        }
        for target in row["targets"].as_array().ok_or("targets")? {
            let case = target["case"].as_str().ok_or("case")?;
            let pointer = target["pointer"].as_str().ok_or("pointer")?;
            let value = cases
                .get(case)
                .ok_or_else(|| format!("unknown case {case}"))?;
            let mut leaves = BTreeSet::new();
            targets(value, "", &mut leaves);
            if !leaves.contains(pointer) {
                return Err(format!(
                    "{source}: missing/out-of-projection field {case}{pointer}"
                ));
            }
            owned
                .entry((
                    case.split('.').take(2).collect::<Vec<_>>().join("."),
                    pointer.to_owned(),
                ))
                .or_default()
                .insert(source.clone());
        }
    }
    for ((case, pointer), sources) in &owned {
        if sources.len() > 1
            && !(case == "return.header"
                && pointer == "/id"
                && sources
                    == &BTreeSet::from([
                        ".global.return_bus_effects[].id".to_owned(),
                        ".song.return_busses[].id".to_owned(),
                    ]))
        {
            return Err(format!("duplicate target {case}{pointer}"));
        }
    }
    for (case, value) in cases {
        let mut leaves = BTreeSet::new();
        targets(value, "", &mut leaves);
        for pointer in leaves {
            if !owned.contains_key(&(
                case.split('.').take(2).collect::<Vec<_>>().join("."),
                pointer.clone(),
            )) {
                return Err(format!("unclaimed projected field {case}{pointer}"));
            }
        }
    }
    Ok(())
}
#[test]
fn all_component_addresses_name_actual_typed_projected_fields() {
    check(&map(), &cases()).unwrap();
}
#[test]
fn missing_fields_duplicates_and_projection_tunneling_are_observed_to_fail() {
    for pointer in ["/misspelled", "/performance/transpose", "/name"] {
        let mut data = map();
        data["fields"][".instruments[].description"]["targets"][0]["pointer"] = json!(pointer);
        assert!(check(&data, &cases()).is_err());
    }
}

#[test]
fn every_vector_tail_and_required_projection_is_checked() {
    let mut fixtures = cases();
    fixtures.get_mut("group.header").unwrap()["members"][1] = json!({"uncovered":1});
    assert!(check(&map(), &fixtures).is_err());
    fixtures.get_mut("group.header").unwrap()["members"] = json!([]);
    assert!(check(&map(), &fixtures).is_err());
    let mut data = map();
    data["fields"][".song.name"]["status"] = json!("gap");
    assert!(
        check(&data, &cases())
            .unwrap_err()
            .contains("unclaimed projected field")
    );
}
