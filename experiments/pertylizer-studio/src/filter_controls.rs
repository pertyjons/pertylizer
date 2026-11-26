//! Shared native V2 numeric control travel and display formatting.
use crate::example_project::Error;
use pert_ui::{ParameterSpec, RuntimeError};
use synth_project_v2::authoring::parameter_domains::{self, ParameterDomain};

pub(crate) fn native_domain(variant: &str, path: &str) -> Result<&'static ParameterDomain, Error> {
    parameter_domains::field(variant, path)
        .ok_or_else(|| format!("Unknown native parameter {variant}{path}").into())
}

pub(crate) fn numeric_spec(
    domain: &ParameterDomain,
    label: &str,
    initial: f32,
    reset: f32,
) -> Result<ParameterSpec<f32>, RuntimeError> {
    let low = domain.minimum.ok_or_else(|| {
        pert_ui::ApplicationError::from(Box::<dyn std::error::Error + Send + Sync>::from(
            "Missing lower editing bound",
        ))
    })?;
    let high = domain.maximum.ok_or_else(|| {
        pert_ui::ApplicationError::from(Box::<dyn std::error::Error + Send + Sync>::from(
            "Missing upper editing bound",
        ))
    })?;
    let low = domain.to_native(low as f64) as f32;
    let high = domain.to_native(high as f64) as f32;
    let high = if domain.upper_exclusive {
        high.next_down()
    } else {
        high
    };
    let minimum = low.min(initial).min(reset);
    let spec = ParameterSpec::new(label, minimum, high.max(initial).max(reset), reset)?;
    let mapping = if domain.scale.starts_with("logarithmic") && minimum > 0. {
        pert_ui::ParameterMapping::Logarithmic
    } else if matches!(
        domain.scale,
        "exponential" | "squared" | "quadratic (Studio)"
    ) {
        pert_ui::ParameterMapping::Power(pert_ui::PowerExponent::new(2.)?)
    } else {
        pert_ui::ParameterMapping::Linear
    };
    Ok(spec.with_mapping(mapping)?)
}

pub(crate) fn help(domain: &ParameterDomain) -> String {
    let mut lines = vec![format!(
        "{} {}",
        domain.authored_type, domain.authored_domain
    )];
    if let Some(bounds) = domain.native_bounds {
        let bound_text = |value: f64| {
            if !domain.is_integer() && value != 0. && !(1e-8..1e12).contains(&value.abs()) {
                format!("{value:e}")
            } else {
                value.to_string()
            }
        };
        let left = if bounds.minimum_inclusive { "[" } else { "(" };
        let right = if bounds.maximum_inclusive { "]" } else { ")" };
        lines.push(format!(
            "Native range: {left}{}, {}{right} {}",
            bound_text(bounds.minimum),
            bound_text(bounds.maximum),
            domain.native_unit
        ));
    }
    if let (Some(min), Some(max)) = (domain.minimum, domain.maximum) {
        let end = if domain.upper_exclusive {
            " (upper limit excluded)"
        } else {
            ""
        };
        lines.push(format!(
            "Preferred travel: {min}–{max} {}{end}. {} {}",
            domain.display_unit, domain.minimum_reason, domain.maximum_reason
        ));
    }
    lines.push(domain.playback_note());
    lines.join("\n")
}
