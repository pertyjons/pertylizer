use super::*;
use crate::authoring::copy::legacy_modules::LegacyModuleInstance;
use synth_core::InstrumentId;
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum LegacyModInstrumentParameter {
    Volume,
    Pan,
    FilterCutoff,
    FilterResonance,
    Attack,
    Decay,
    Sustain,
    Release,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum LegacyModTrackParameter {
    Volume,
    Pan,
    Mute,
    Pitch,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub enum LegacyModGlobalParameter {
    MasterVolume,
}
#[derive(Debug, PartialEq, Eq)]
pub enum LegacyModTarget {
    Instrument {
        instrument: InstrumentId,
        param: LegacyModInstrumentParameter,
    },
    Track {
        track: Option<LegacyTrackKey>,
        param: LegacyModTrackParameter,
    },
    Global(LegacyModGlobalParameter),
    Module {
        instrument: InstrumentId,
        module_type: ModuleType,
        instance: LegacyModuleInstance,
        param_id: String,
    },
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
enum Wire<'a> {
    Instrument {
        instrument: InstrumentId,
        param: LegacyModInstrumentParameter,
    },
    Track {
        #[serde(borrow, default)]
        track: crate::authoring::saved_modules::OptionalField<&'a serde_json::value::RawValue>,
        param: LegacyModTrackParameter,
    },
    Global(LegacyModGlobalParameter),
    Module {
        instrument: InstrumentId,
        module_type: ModuleType,
        instance: u16,
        param_id: String,
    },
}
pub(super) fn parse(
    raw: &str,
    path: &str,
) -> PoolResult<(LegacyModTarget, Option<LegacyModField>)> {
    let mut extra = None;
    let target = match source::read::<Wire<'_>>(raw, path)? {
        Wire::Instrument { instrument, param } => LegacyModTarget::Instrument { instrument, param },
        Wire::Track { track, param } => {
            extra = Some(LegacyModField {
                field: "target.track",
                raw: source::present(&track).map(|v| v.get().to_owned()),
            });
            LegacyModTarget::Track {
                track: source::read(source::text(&track, "null"), path)?,
                param,
            }
        }
        Wire::Global(param) => LegacyModTarget::Global(param),
        Wire::Module {
            instrument,
            module_type,
            instance,
            param_id,
        } => LegacyModTarget::Module {
            instrument,
            module_type,
            instance: LegacyModuleInstance::new(instance),
            param_id,
        },
    };
    Ok((target, extra))
}
