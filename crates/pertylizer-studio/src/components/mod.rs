//! Reusable Studio controls independent of document and view state.
pub(crate) mod interval;
pub(crate) mod panels;
mod progressive;

pub(crate) use progressive::{LogScale, ProgressiveKnob};

/// Preferred sizes from pert-ui-extras Knob at the pinned revision.
pub(crate) fn dial_diameter(density: pert_ui::Density) -> f32 {
    match density {
        pert_ui::Density::Compact => 32.,
        pert_ui::Density::Standard => 40.,
        pert_ui::Density::Comfortable => 48.,
    }
}
