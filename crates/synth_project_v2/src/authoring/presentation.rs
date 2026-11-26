//! Editor hints for authored node fields. Dial travel describes presentation;
//! each field's native type validates edits independently of that travel.
use super::operations::NativeNodeFactory;
use crate::graph::NodeDefinition;
use thiserror::Error;

/// Choice identities are encoded native scalar values, paired with display names.
#[must_use]
pub enum WidgetHint {
    Dial,
    Toggle,
    Choice(Vec<EditorChoice>),
    Count,
}

#[must_use]
pub struct EditorChoice {
    pub encoded: String,
    pub label: &'static str,
    pub help: Option<&'static str>,
}

impl WidgetHint {
    pub(crate) fn choices<T: serde::Serialize>(
        values: &[T],
        label: fn(&T) -> &'static str,
        help: fn(&T) -> &'static str,
    ) -> Result<Self, serde_json::Error> {
        let options = values
            .iter()
            .map(|value| {
                Ok(EditorChoice {
                    encoded: serde_json::to_string(value)?,
                    label: label(value),
                    help: Some(help(value)),
                })
            })
            .collect::<Result<_, serde_json::Error>>()?;
        Ok(Self::Choice(options))
    }
}

#[derive(Debug, Error)]
pub enum ParameterEditError {
    #[error("parameter belongs to a different module type")]
    WrongModule,
    #[error(transparent)]
    Value(#[from] serde_json::Error),
}

/// Builds a replacement from the latest node, changing one checked field.
pub type FieldSetter = fn(&NodeDefinition, &str) -> Result<NativeNodeFactory, ParameterEditError>;

#[must_use]
pub struct EditorParameter {
    pub key: &'static str,
    pub short_label: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub hint: WidgetHint,
    pub value: serde_json::Value,
    pub set: FieldSetter,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum DialLayout {
    TwoPerRow,
    FourPerRow,
}

#[must_use]
pub struct ModulePresentation {
    pub dial_layout: DialLayout,
    pub parameters: Vec<EditorParameter>,
}

/// Static type information is available before creating a project instance.
#[must_use]
pub struct ModuleTypePresentation {
    pub ports: &'static [PortPresentation],
    pub name: &'static str,
    pub short_name: &'static str,
    pub description: &'static str,
    pub category: &'static str,
    pub tags: &'static [&'static str],
}

/// Authored socket metadata, in display order. Imported endpoints can remain
/// meaningful in the project even when a renderer cannot execute the edge.
#[must_use]
pub struct PortPresentation {
    pub key: &'static str,
    pub name: &'static str,
    pub short_name: &'static str,
    pub description: &'static str,
    pub direction: synth_core::PortDirection,
    pub signal: PilotSignal,
    pub parameter: Option<&'static str>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum PilotSignal {
    Audio,
    Control,
}

macro_rules! parameters {
    ($variant:ident, $definition:ident, $config:expr, { $($field:ident => ($short:literal, $label:literal, $description:literal, $hint:expr)),+ $(,)? }) => {{
        let $definition { $($field),+ } = $config;
        Ok(vec![$(EditorParameter {
            key: stringify!($field),
            short_label: $short,
            label: $label,
            description: $description,
            hint: $hint,
            value: serde_json::to_value($field)?,
            set: |node, encoded| {
                let NodeDefinition::$variant(config) = node else {
                    return Err(ParameterEditError::WrongModule);
                };
                let mut updated = config.clone();
                updated.$field = serde_json::from_str(encoded)?;
                Ok(NativeNodeFactory::$variant(updated))
            },
        }),+])
    }};
}

/// A single-voice sine source for creating an authored audio chain.
pub fn oscillator_preset() -> Result<crate::graph::OscillatorDefinition, PresetError> {
    use synth_core::{
        Cents, Gain, Hertz, Seconds, Semitones,
        params::{AntiAliasMode, FmMode, Waveform},
    };
    Ok(crate::graph::OscillatorDefinition {
        waveform: Waveform::Sine,
        frequency: Hertz::A4.try_into()?,
        detune: Cents::new(0.).try_into()?,
        octave: Semitones::new(0.).try_into()?,
        pulse_width: 0.5.try_into()?,
        level: Gain::new(0.5).try_into()?,
        phase: 0.0.try_into()?,
        fm_mode: FmMode::Exponential,
        fm_amount: 1.0.try_into()?,
        unison_voices: 1.try_into()?,
        unison_detune: Cents::new(10.).try_into()?,
        unison_spread: 0.5.try_into()?,
        unison_phase_random: 0.0.try_into()?,
        cross_mod_amount: 0.0.try_into()?,
        anti_alias: AntiAliasMode::PolyBlep,
        glide_time: Seconds::new(0.).try_into()?,
    })
}
pub mod filter;
pub mod lfo;

pub fn module_type(node: &NodeDefinition) -> Option<&'static ModuleTypePresentation> {
    match node {
        NodeDefinition::Lfo(_) => Some(&lfo::MODULE),
        NodeDefinition::Filter(_) => Some(&filter::MODULE),
        _ => None,
    }
}

/// Returns the preferred card layout and the parameters in browser order.
pub fn editor_presentation(
    node: &NodeDefinition,
) -> Result<Option<ModulePresentation>, serde_json::Error> {
    let parameters = match node {
        NodeDefinition::Lfo(config) => lfo::parameters(config)?,
        NodeDefinition::Filter(config) => filter::parameters(config)?,
        _ => return Ok(None),
    };
    Ok(Some(ModulePresentation {
        dial_layout: DialLayout::FourPerRow,
        parameters,
    }))
}

#[derive(Debug, Error)]
pub enum PresetError {
    #[error(transparent)]
    Value(#[from] crate::values::ValueError),
    #[error(transparent)]
    Sampling(#[from] crate::sampling::SamplingError),
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test]
    fn creation_presets_and_single_field_reset() {
        let lfo = lfo::creation_preset().unwrap();
        assert_eq!(
            serde_json::to_value(&lfo).unwrap(),
            json!({"waveform":"Sine","rate":1.0,"depth":1.0,"phase":0.0,"tempo_sync":false,"sync_division":1.0,"retrigger":false})
        );
        let filter = filter::creation_preset().unwrap();
        let expected = json!({"mode":"Lowpass","model":"Standard","cutoff":2400.0,"resonance":0.24,"key_tracking":0.0,"drive":1.0,"envelope_amount":0.0,"cutoff_mod":0.0,"morph":0.0});
        assert_eq!(filter, serde_json::from_value(expected).unwrap());
        let mut edited = lfo.clone();
        edited.tempo_sync = true;
        edited.rate = synth_core::Hertz::new(128.).try_into().unwrap();
        let rate = lfo::parameters(&lfo)
            .unwrap()
            .into_iter()
            .find(|p| p.key == "rate")
            .unwrap();
        let NativeNodeFactory::Lfo(reset) =
            (rate.set)(&NodeDefinition::Lfo(edited), &rate.value.to_string()).unwrap()
        else {
            panic!("LFO setter changed module kind")
        };
        assert_eq!(
            reset,
            crate::native::LfoDefinition {
                tempo_sync: true,
                ..lfo
            }
        );
    }
}
