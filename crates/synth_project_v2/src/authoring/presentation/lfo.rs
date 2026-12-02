//! LFO creation values.
use crate::native::LfoDefinition;
use synth_core::params::LfoWaveform;

pub fn creation_preset() -> Result<LfoDefinition, super::PresetError> {
    Ok(LfoDefinition {
        waveform: LfoWaveform::Sine,
        rate: synth_core::Hertz::new(1.0).try_into()?,
        depth: 1.0.try_into()?,
        phase: 0.0.try_into()?,
        tempo_sync: false,
        sync_division: synth_core::types::BeatDivision::new(1.0).try_into()?,
        retrigger: false,
    })
}
