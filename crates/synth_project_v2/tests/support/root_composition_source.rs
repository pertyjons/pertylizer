//! Shared source fixture, checked by both the model composition and real V1 decoder.
use serde_json::{Value, json};
use synth_core::ModuleType;
/// Shared cases for the real V1 resolver and the native converter.
pub fn focus_case(version: &str, mode: usize) -> (Value, Option<u64>) {
    let mut source = project();
    source["version"] = json!(version);
    let expected = match mode {
        0 => Some(9),
        1 => {
            source["instruments"][1]["id"] = json!(0);
            source["active_instrument_id"] = json!(0);
            Some(0)
        }
        2 => {
            source["active_instrument_id"] = json!(999);
            Some(7)
        }
        3 => {
            source["instruments"] = json!([]);
            None
        }
        _ => panic!("unknown focus case"),
    };
    (source, expected)
}
fn module(kind: ModuleType, instance: u16) -> Value {
    json!({"id":format!("{}-{instance}",kind.prefix()),"type":kind,"position":[instance,0],"parameters":{}})
}
pub fn project() -> Value {
    let chorus = format!("{}-1", ModuleType::Chorus.prefix());
    let delay = format!("{}-2", ModuleType::Delay.prefix());
    let first = json!({"id":7,"name":"Lead","channel":0,"volume":0.5,"pan":0.0,"muted":false,"solo":false,"patch":{"name":"Patch","version":"1.1","modules":[module(ModuleType::Oscillator,3),module(ModuleType::Amplifier,1),module(ModuleType::Delay,2),module(ModuleType::Chorus,1)],"connections":[{"from":["osc-3","out"],"to":["amp-1","in"]}],"settings":{"effect_chain_order":[chorus,delay]},"groups":[]}});
    let mut second = first.clone();
    second["id"] = json!(9);
    second["name"] = json!("Other");
    second["channel"] = json!(1);
    let mods = json!([{"id":200,"name":"Modulation","scope":"Track","assigned_tracks":[1,1,999],"nodes":{
            "1":{"Macro":{"name":"Depth","value":0.25}},
            "2":{"Target":{"target":{"Instrument":{"instrument":9,"param":"Volume"}},"amount":0.5}},
            "3":{"Target":{"target":{"Module":{"instrument":9,"module_type":"amplifier","instance":1,"param_id":"level"}},"amount":1.0}},
            "4":{"Target":{"target":{"Track":{"track":1,"param":"Pitch"}},"amount":-12.0}},
            "5":{"Target":{"target":{"Global":"MasterVolume"},"amount":0.75}},
            "6":{"Target":{"target":{"Instrument":{"instrument":9,"param":"FilterCutoff"}},"amount":1.0}},
            "7":{"Target":{"target":{"Track":{"param":"Volume"}},"amount":1.0}},
            "8":{"Target":{"target":{"Instrument":{"instrument":7,"param":"Pan"}},"amount":0.25}},
            "9":{"Module":{"module_type":"lfo","params":{"depth":0.375},"seed":u64::MAX}},
            "10":{"AudioTap":{"source":"Master"}},
            "11":{"AudioTap":{"source":{"Track":2}}},
            "12":{"Module":{"module_type":"script","params":{"Amount":0.75},"seed":u64::MAX}},
            "13":{"Module":{"module_type":"sampler","params":{"sample_select":0,"level":0.25},"seed":u64::MAX}},
            "14":{"Module":{"module_type":"mod_matrix","params":{
                "slot_1_source":synth_core::ModSource::Lfo(1).index(),
                "slot_1_dest":synth_core::ModDestination::FilterCutoff(0).index(),
                "slot_1_amount":-0.375,"slot_1_enabled":1
            }}},
            "15":{"Module":{"module_type":"filter","params":{}}},
            "16":{"Module":{"module_type":"lfo","params":{"depth":0.75}}}
        },"connections":[
            {"from":1,"from_port":"out","to":2,"to_port":"in"},
            {"from":1,"from_port":"out","to":3,"to_port":"in"},
            {"from":1,"from_port":"out","to":4,"to_port":"in"},
            {"from":9,"from_port":"out","to":5,"to_port":"in"},
            {"from":1,"from_port":"out","to":6,"to_port":"in"},
            {"from":1,"from_port":"out","to":7,"to_port":"in"},
            {"from":1,"from_port":"out","to":8,"to_port":"in"},
            {"from":10,"from_port":"ignored","to":9,"to_port":"rate_cv"},
            {"from":11,"from_port":"ignored","to":9,"to_port":"retrigger"},
            {"from":1,"from_port":"ignored","to":12,"to_port":"in1"},
            {"from":9,"from_port":"out","to":12,"to_port":"in2"},
            {"from":1,"from_port":"ignored","to":13,"to_port":"pitch_cv"},
            {"from":13,"from_port":"out","to":12,"to_port":"in3"}
        ],"node_positions":{"1":{"x":25.0,"y":50.0},"9":{"x":75.0,"y":100.0}}}]);
    json!({"file_type":"project","version":"1.1","active_instrument_id":9,"instruments":[first,second],
        "song":{"name":"Composition","author":"Author","patterns":[{"id":4,"name":"Phrase","description":"Authored notes","length":960,"notes":[{"id":7,"start":0,"duration":0,"pitch":67,"velocity":0.5,"lane":2,"glide":{"from":{"Semitones":-2.0},"time":25.0,"interp":"Continuous"},"expression":{"accent":1.25},"ornament":{},"note_graph":100}],"note_graph":100,"automation":[],"processors":[{"Humanize":{"velocity":0.0,"gate":0.0,"seed":u64::MAX}},{"Chord":{"count":0}}],"next_note_id":8}],"next_pattern_id":5,"next_track_id":3,
        "tracks":[{"id":1,"name":"Track","instrument":9,"mode":"Polyphonic","volume":0.75,"pan":0.0,"mute":false,"solo":false,"color":{"r":1,"g":2,"b":3},"sends":[{"target":5,"level":0.25,"pre_fader":true,"enabled":false}]},{"id":2,"name":"Tap source","instrument":7,"mode":"Polyphonic","volume":0.5,"pan":0.0,"mute":false,"solo":false,"color":{"r":4,"g":5,"b":6}}],
        "return_busses":[{"id":2,"name":"First","volume":0.5,"pan":0.0},{"id":5,"name":"Second","volume":0.25,"pan":0.0}],
        "sections":[{"id":0,"name":"Verse","kind":"verse","start":0,"length":960,"color":{"red":1,"green":2,"blue":3}}],"next_section_id":1,
        "default_tempo":144,"default_time_signature":{"numerator":3,"denominator":4},"tempo_changes":[],"time_signature_changes":[],"arrangement":[{"pattern_id":4,"track_id":1,"start":0,"transpose":-12.0,"gain":1.25,"length_override":1920,"loop_mode":"repeat"},{"pattern_id":4,"track_id":1,"start":1920,"transpose":0.0,"gain":0.5,"length_override":0,"loop_mode":"clip"}],"note_graphs":[{"id":100,"name":"Shared processing","nodes":{"40":{"ProbabilityGate":{"probability":0.75,"seed":u64::MAX}}},"node_positions":{"40":{"x":12.5,"y":24.0}}}],"mod_graphs":mods},
        "global":{"master_volume":0.75,"glide_time":0.125,"master_effects":[module(ModuleType::Reverb,4)],"return_bus_effects":[{"id":5,"effects":[module(ModuleType::Distortion,6)]}]}})
}
