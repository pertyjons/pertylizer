use super::{
    EditorParameter, ModuleTypePresentation, NativeNodeFactory, NodeDefinition, ParameterEditError,
    WidgetHint,
};
use crate::native::FilterDefinition;
use synth_core::params::{FilterMode, FilterModel};

pub static MODULE: ModuleTypePresentation = ModuleTypePresentation {
    ports: &[
        super::PortPresentation {
            key: "in",
            name: "Audio input",
            short_name: "In",
            description: "Audio signal to filter.",
            direction: synth_core::PortDirection::Input,
            signal: super::PilotSignal::Audio,
            parameter: None,
        },
        super::PortPresentation {
            key: "cutoff_cv",
            name: "Cutoff modulation",
            short_name: "Cutoff CV",
            description: "Imported cutoff modulation input. The owned-patch renderer rejects this connection on ordinary Filter.",
            direction: synth_core::PortDirection::Input,
            signal: super::PilotSignal::Control,
            parameter: Some("cutoff"),
        },
        super::PortPresentation {
            key: "out",
            name: "Audio output",
            short_name: "Out",
            description: "Filtered audio signal.",
            direction: synth_core::PortDirection::Output,
            signal: super::PilotSignal::Audio,
            parameter: None,
        },
    ],
    name: "Filter",
    short_name: "Filter",
    description: "Shapes the spectrum of an audio signal around its cutoff frequency.",
    category: "Processors",
    tags: &["filter", "cutoff", "resonance"],
};

pub fn creation_preset() -> Result<FilterDefinition, super::PresetError> {
    Ok(FilterDefinition {
        mode: FilterMode::default(),
        model: FilterModel::default(),
        cutoff: synth_core::Hertz::new(2400.).try_into()?,
        resonance: 0.24.try_into()?,
        key_tracking: 0.0.try_into()?,
        drive: synth_core::Gain::UNITY.try_into()?,
        envelope_amount: 0.0.try_into()?,
        cutoff_mod: 0.0.try_into()?,
        morph: 0.0.try_into()?,
    })
}

pub fn parameters(config: &FilterDefinition) -> Result<Vec<EditorParameter>, serde_json::Error> {
    parameters!(Filter, FilterDefinition, config, {
        model => ("Model", "Model", "Select the filter design.", WidgetHint::choices(&FilterModel::ALL, FilterModel::name, FilterModel::description)?),
        mode => ("Mode", "Mode", "Select the frequency response.", WidgetHint::choices(&FilterMode::ALL, FilterMode::name, FilterMode::description)?),
        cutoff => ("Cutoff", "Cutoff", "Frequency at which the filter response changes.", WidgetHint::Dial),
        resonance => ("Resonance", "Resonance", "Emphasize frequencies near cutoff.", WidgetHint::Dial),
        drive => ("Drive", "Drive", "Input gain multiplier.", WidgetHint::Dial),
        morph => ("Morph", "Morph", "Position within the authored filter morph range.", WidgetHint::Dial),
        key_tracking => ("Key tracking", "Key tracking", "Amount of pitch tracking applied to cutoff.", WidgetHint::Dial),
        envelope_amount => ("Envelope", "Envelope amount", "Signed envelope contribution to cutoff.", WidgetHint::Dial),
        cutoff_mod => ("Cutoff CV", "Cutoff CV amount", "Signed modulation amount for the authored cutoff connection.", WidgetHint::Dial),
    })
}
