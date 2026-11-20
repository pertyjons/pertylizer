//! Studio presentation and checked adapters for the native Filter configuration.
use crate::example_project::Error;
use pert_ui::{ChoiceId, ChoiceOption, ParameterSpec};
use synth_core::{
    Gain, Hertz,
    params::{FilterMode, FilterModel},
};
use synth_project_v2::{
    native::FilterDefinition,
    sampling::UnitValue,
    values::{BipolarAmount, Frequency, LinearGain},
};

#[derive(Clone, Copy)]
pub(crate) enum FilterEdit {
    Mode(FilterMode),
    Model(FilterModel),
    Cutoff(Frequency),
    Drive(LinearGain),
    Resonance(UnitValue),
    KeyTracking(UnitValue),
    Morph(UnitValue),
    Envelope(BipolarAmount),
    CutoffMod(BipolarAmount),
}

impl FilterEdit {
    pub fn key(self) -> &'static str {
        match self {
            Self::Mode(_) => "mode",
            Self::Model(_) => "model",
            Self::Cutoff(_) => "cutoff",
            Self::Drive(_) => "drive",
            Self::Resonance(_) => "resonance",
            Self::KeyTracking(_) => "key_tracking",
            Self::Morph(_) => "morph",
            Self::Envelope(_) => "envelope_amount",
            Self::CutoffMod(_) => "cutoff_mod",
        }
    }
    pub fn apply(self, f: &mut FilterDefinition) {
        match self {
            Self::Mode(v) => f.mode = v,
            Self::Model(v) => f.model = v,
            Self::Cutoff(v) => f.cutoff = v,
            Self::Drive(v) => f.drive = v,
            Self::Resonance(v) => f.resonance = v,
            Self::KeyTracking(v) => f.key_tracking = v,
            Self::Morph(v) => f.morph = v,
            Self::Envelope(v) => f.envelope_amount = v,
            Self::CutoffMod(v) => f.cutoff_mod = v,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Presentation {
    Frequency,
    Percent,
    Gain,
}

impl Presentation {
    pub fn unit(self) -> &'static str {
        match self {
            Self::Frequency => "Hz",
            Self::Percent => "%",
            Self::Gain => "×",
        }
    }
    pub fn step(self) -> f64 {
        match self {
            Self::Frequency => 1.0,
            Self::Percent | Self::Gain => 0.01,
        }
    }
    pub fn format(self) -> pert_ui::NumberFormat<f64> {
        match self {
            Self::Frequency => {
                pert_ui::NumberFormat::localized_decimal(Default::default(), Some(0), "000000 Hz")
            }
            Self::Gain => {
                pert_ui::NumberFormat::localized_decimal(Default::default(), Some(2), "00.00 ×")
            }
            Self::Percent => pert_ui::NumberFormat::new(
                "-0000.0 %",
                |v: f64| pert_ui::NumberLocale::default().format_decimal(v * 100.0, Some(1)),
                |text| {
                    pert_ui::NumberLocale::default()
                        .parse_decimal(text)
                        .map(|v| v / 100.0)
                },
            )
            .edit_text(percent_edit_text),
        }
    }
}

// Shift the decimal point in the editor's shortest ratio text. Binary scaling
// would expose rounding noise; fixed precision would discard small values.
fn percent_edit_text(ratio: f64) -> String {
    let magnitude = ratio.abs().to_string();
    let (whole, fraction) = magnitude.split_once('.').unwrap_or((&magnitude, ""));
    let fraction = format!("{fraction:0<2}");
    let (hundredths, rest) = fraction.split_at(2);
    let digits = format!("{whole}{hundredths}");
    let integer = digits.trim_start_matches('0');
    let integer = if integer.is_empty() { "0" } else { integer };
    let sign = if ratio < 0.0 { "-" } else { "" };
    if rest.is_empty() {
        format!("{sign}{integer}")
    } else {
        format!("{sign}{integer}.{rest}")
    }
}

pub(crate) struct Number {
    pub key: &'static str,
    pub label: &'static str,
    pub presentation: Presentation,
    pub range: (f32, f32),
    pub default: f32,
    pub read: fn(&FilterDefinition) -> f32,
    pub edit: fn(f32) -> Result<FilterEdit, Error>,
}

pub(crate) enum Control {
    Number(Number),
    Choice {
        key: &'static str,
        label: &'static str,
        options: fn() -> Result<Vec<ChoiceOption>, Error>,
        current: fn(&FilterDefinition) -> &'static str,
        default: &'static str,
        edit: fn(&ChoiceId) -> Result<FilterEdit, Error>,
    },
}

// The percentage controls expose percent in the UI and ratios in the project.
// The logarithmic cutoff knob has finite travel, as does the drive control.
pub(crate) const CONTROLS: &[Control] = &[
    Control::Choice {
        key: "model",
        label: "Model",
        options: || {
            FilterModel::ALL
                .iter()
                .map(|v| Ok(ChoiceOption::new(ChoiceId::new(v.id())?, v.name())))
                .collect()
        },
        current: |f| f.model.id(),
        default: "standard",
        edit: |id| {
            Ok(FilterEdit::Model(
                FilterModel::from_id(id.as_str()).ok_or("Unknown filter model")?,
            ))
        },
    },
    Control::Choice {
        key: "mode",
        label: "Mode",
        options: || {
            FilterMode::ALL
                .iter()
                .map(|v| Ok(ChoiceOption::new(ChoiceId::new(v.id())?, v.name())))
                .collect()
        },
        current: |f| f.mode.id(),
        default: "lowpass",
        edit: |id| {
            Ok(FilterEdit::Mode(
                FilterMode::from_id(id.as_str()).ok_or("Unknown filter mode")?,
            ))
        },
    },
    Control::Number(Number {
        key: "cutoff",
        label: "Cutoff",
        presentation: Presentation::Frequency,
        range: (20.0, 20000.0),
        default: 1000.0,
        read: |f| f.cutoff.as_hertz().as_f32(),
        edit: |v| Ok(FilterEdit::Cutoff(Frequency::try_from(Hertz::new(v))?)),
    }),
    Control::Number(Number {
        key: "resonance",
        label: "Resonance",
        presentation: Presentation::Percent,
        range: (0.0, 1.0),
        default: 0.0,
        read: |f| f.resonance.as_normalized().as_f32(),
        edit: |v| Ok(FilterEdit::Resonance(v.try_into()?)),
    }),
    Control::Number(Number {
        key: "drive",
        label: "Drive",
        presentation: Presentation::Gain,
        range: (0.5, 4.0),
        default: 1.0,
        read: |f| f.drive.as_gain().as_f32(),
        edit: |v| Ok(FilterEdit::Drive(Gain::new(v).try_into()?)),
    }),
    Control::Number(Number {
        key: "morph",
        label: "Morph",
        presentation: Presentation::Percent,
        range: (0.0, 1.0),
        default: 0.0,
        read: |f| f.morph.as_normalized().as_f32(),
        edit: |v| Ok(FilterEdit::Morph(v.try_into()?)),
    }),
    Control::Number(Number {
        key: "key_tracking",
        label: "Key tracking",
        presentation: Presentation::Percent,
        range: (0.0, 1.0),
        default: 0.0,
        read: |f| f.key_tracking.as_normalized().as_f32(),
        edit: |v| Ok(FilterEdit::KeyTracking(v.try_into()?)),
    }),
    Control::Number(Number {
        key: "envelope_amount",
        label: "Envelope",
        presentation: Presentation::Percent,
        range: (-1.0, 1.0),
        default: 0.25,
        read: |f| f.envelope_amount.as_bipolar().as_f32(),
        edit: |v| Ok(FilterEdit::Envelope(v.try_into()?)),
    }),
    Control::Number(Number {
        key: "cutoff_mod",
        label: "Cutoff CV amount",
        presentation: Presentation::Percent,
        range: (-1.0, 1.0),
        default: 1.0,
        read: |f| f.cutoff_mod.as_bipolar().as_f32(),
        edit: |v| Ok(FilterEdit::CutoffMod(v.try_into()?)),
    }),
];

impl Number {
    pub fn spec(&self) -> Result<ParameterSpec<f32>, Error> {
        let spec = ParameterSpec::new(self.label, self.range.0, self.range.1, self.default)?;
        Ok(if self.presentation == Presentation::Frequency {
            spec.with_mapping(pert_ui::ParameterMapping::Logarithmic)?
        } else {
            spec
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn percent_editing_preserves_decimal_digits() {
        for (ratio, text) in [
            (0.29, "29"),
            (0.07, "7"),
            (-0.57, "-57"),
            (-0.00004, "-0.004"),
            (0.123456789, "12.3456789"),
            (0.0, "0"),
            (1.0, "100"),
        ] {
            assert_eq!(percent_edit_text(ratio), text);
        }
    }
}
