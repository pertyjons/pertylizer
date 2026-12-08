//! Canonical instrument owner used by conversion component controls.
use serde_json::json;
use synth_project_v2::document::{InstrumentInstance, PatchMetadata};
use synth_v1_import::conversion::project::ReservedInstrumentOwner;
pub fn instrument(owner: ReservedInstrumentOwner, metadata: &PatchMetadata) -> InstrumentInstance {
    let instrument: InstrumentInstance = serde_json::from_value(json!({
        "id":owner.instrument(),"name":"Owner","description":"","category":"keys","color":null,
        "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":8,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
        "trim":1.0,"patch":{"id":owner.patch(),"metadata":metadata,
            "graph":{"id":owner.graphs().voice(),"nodes":[],"edges":[],"output":null},"output_trim":1.0},
        "channel":{"id":owner.channel(),"mix":{"volume":1.0,"pan":0.0,"mute":false},
            "inserts":{"id":owner.graphs().effects(),"nodes":[],"edges":[],"output":null},"insert_order":[]}
    })).unwrap();
    instrument
}
