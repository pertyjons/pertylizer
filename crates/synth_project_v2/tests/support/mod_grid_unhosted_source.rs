//! Shared persisted graph fields for native conversion and the production V1 host.
use serde_json::{Value, json};
pub fn fields() -> Value {
    json!({"scope":"Global","assigned_tracks":[],"nodes":{
        "1":{"Macro":{"name":"Amount","value":0.25}},
        "2":{"Module":{"module_type":"chorus","params":{"rate":-1.5,"voices":4.75,"mix":0.375,"MIX":9},"seed":u64::MAX}},
        "3":{"Module":{"module_type":"delay","seed":u64::MAX}},
        "4":{"Module":{"module_type":"level_meter","params":{"hold":0.75},"seed":u64::MAX}},
        "5":{"Module":{"module_type":"compressor","params":{},"seed":u64::MAX}},
        "7":{"Module":{"module_type":"audio_script","params":{"Dormant":0.5},"seed":u64::MAX}},
        "8":{"Module":{"module_type":"audio_script","params":{}}},
        "10":{"Module":{"module_type":"lfo","params":{"depth":0.625}}},
        "30":{"Target":{"target":{"Global":"MasterVolume"},"amount":0.5}},
        "31":{"Target":{"target":{"Global":"MasterVolume"},"amount":0.5}}
    },"connections":[
        {"from":1,"from_port":"out","to":2,"to_port":"in_l"},
        {"from":2,"from_port":"out_l","to":30,"to_port":"in"},
        {"from":10,"from_port":"out","to":30,"to_port":"in"},
        {"from":7,"from_port":"out_l","to":10,"to_port":"rate_cv"},
        {"from":1,"from_port":"out","to":10,"to_port":"rate_cv"},
        {"from":10,"from_port":"out","to":5,"to_port":"in_l"},
        {"from":5,"from_port":"out_l","to":31,"to_port":"in"}
    ],"node_positions":{"2":{"x":12.5,"y":24.0}},"node_descriptions":{"2":"Stored chorus intent"}})
}
