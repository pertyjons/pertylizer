//! Shared presentation and playback metadata for native, static V2 node fields.
//! Travel is expressed in display units. The typed node decoder validates native values.
use serde::Serialize;
mod choices;
mod display;
mod format;
pub use choices::ChoiceOption;
pub use display::{DisplayValueError, parse_percent};
pub use format::display_percent;

/// Native numeric limits in serialized units, prior to route-specific preparation.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct NativeRange {
    pub minimum: f64,
    pub maximum: f64,
    pub minimum_inclusive: bool,
    pub maximum_inclusive: bool,
}

impl NativeRange {
    const fn new(
        minimum: f64,
        maximum: f64,
        minimum_inclusive: bool,
        maximum_inclusive: bool,
    ) -> Self {
        Self {
            minimum,
            maximum,
            minimum_inclusive,
            maximum_inclusive,
        }
    }
}

#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
#[non_exhaustive]
pub struct ParameterDomain {
    pub variant: &'static str,
    pub path: &'static str,
    pub authored_type: &'static str,
    pub authored_domain: &'static str,
    /// Native tokens refused in the 44.1 kHz / 256-frame reference graph sweep.
    pub probe_refusals: Option<&'static [&'static str]>,
    pub native_bounds: Option<NativeRange>,
    pub native_unit: &'static str,
    pub display_unit: &'static str,
    pub scale: &'static str,
    pub minimum_reason: &'static str,
    pub maximum_reason: &'static str,
    pub core_check: &'static str,
    pub adapter_check: &'static str,
    pub playback_route: &'static str,
    pub step_or_precision: &'static str,
    pub effective_behavior: &'static str,
    pub minimum: Option<i64>,
    pub maximum: Option<i64>,
    pub upper_exclusive: bool,
    display_units_per_native_unit: f64,
    /// Native JSON token a new node starts with. A required reference has none.
    #[serde(skip)]
    pub default_value: Option<&'static str>,
}

impl ParameterDomain {
    /// Convert for presentation without imposing the control's preferred travel.
    pub fn to_display(&self, native: f64) -> f64 {
        native * self.display_units_per_native_unit
    }

    pub fn to_native(&self, display: f64) -> f64 {
        display / self.display_units_per_native_unit
    }

    /// Renderer constraints for presentation independently of authoring validation.
    pub fn playback_note(&self) -> String {
        [
            ("Playback route", self.playback_route),
            ("Core", self.core_check),
            ("Owned patch", self.adapter_check),
            ("Playback", self.effective_behavior),
        ]
        .into_iter()
        .filter(|(_, note)| !note.is_empty())
        .map(|(label, note)| format!("{label}: {note}"))
        .collect::<Vec<_>>()
        .join("\n")
    }

    pub fn is_integer(&self) -> bool {
        matches!(
            self.authored_type,
            "ChorusVoiceCount"
                | "EnsembleVoices"
                | "EuclideanPulses"
                | "EuclideanRotation"
                | "EuclideanSteps"
                | "GateSeed"
                | "KeyboardCenter"
                | "ModalModes"
                | "ModalNote"
                | "MsegActiveCount"
                | "MsegSegmentSlot"
                | "Octaves"
                | "SidFrequencyMask"
                | "SidFrequencyRegister"
                | "SidPulseWidthRegister"
                | "SidSeed"
                | "SidSequenceLength"
                | "SidSequenceRate"
                | "SidWaveformMask"
                | "TuringLength"
                | "UnisonVoiceCount"
        )
    }
}

macro_rules! domain {
    ($variant:expr, $path:expr, $ty:expr, $domain:expr, $unit:expr, $scale:expr,
     $low_reason:expr, $high_reason:expr, $core:expr, $adapter:expr, $route:expr, $behavior:expr, $precision:expr, $min:expr,
     $max:expr, $native_bounds:expr, $refusals:expr, $native_unit:expr, $factor:expr, $exclusive:expr, $default:expr) => {
        ParameterDomain {
            variant: $variant,
            path: $path,
            authored_type: $ty,
            authored_domain: $domain,
            native_bounds: $native_bounds,
            probe_refusals: $refusals,
            native_unit: $native_unit,
            display_unit: $unit,
            scale: $scale,
            minimum_reason: $low_reason,
            maximum_reason: $high_reason,
            core_check: $core,
            adapter_check: $adapter,
            playback_route: $route,
            effective_behavior: $behavior,
            step_or_precision: $precision,
            minimum: $min,
            maximum: $max,
            display_units_per_native_unit: $factor,
            upper_exclusive: $exclusive,
            default_value: $default,
        }
    };
}
pub static REGISTER: &[ParameterDomain] = include!("parameter_domains/register.rs");

pub fn fields(variant: &str) -> impl Iterator<Item = &'static ParameterDomain> + '_ {
    REGISTER
        .iter()
        .filter(move |field| field.variant == variant)
}

pub fn field(variant: &str, path: &str) -> Option<&'static ParameterDomain> {
    fields(variant).find(|field| field.path == path)
}
