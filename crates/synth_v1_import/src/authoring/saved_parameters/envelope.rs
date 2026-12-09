//! Playback differences for converted V1 envelopes (ADR-0105).

use synth_project_v2::graph::NodeDefinition;

/// Potentially audible V1 execution differences, separate from faithfully
/// storing the envelope's authored fields. No runtime admission is implied.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum EnvelopePlaybackDifference {
    /// Non-zero attack, decay, or release curve plays under ADR-0105's
    /// normalized power-curve progress law rather than V1's one-pole
    /// `apply_curve_shaping` coefficient scaling.
    CurveShaping,
}

impl EnvelopePlaybackDifference {
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::CurveShaping => {
                "Non-zero envelope curves play under V2's exact-duration power-curve progress law (ADR-0105) rather than V1's one-pole coefficient scaling."
            }
        }
    }
}

/// A bounded, allocation-free part of the V1 conversion report. It reports
/// ADR-0105's deliberate curve difference whenever any segment curve is non-zero.
pub fn playback_differences(
    definition: &NodeDefinition,
) -> impl Iterator<Item = EnvelopePlaybackDifference> {
    let has_curve = matches!(
        definition,
        NodeDefinition::Envelope(env)
            if env.attack_curve.as_f32() != 0.0
                || env.decay_curve.as_f32() != 0.0
                || env.release_curve.as_f32() != 0.0
    );
    has_curve
        .then_some(EnvelopePlaybackDifference::CurveShaping)
        .into_iter()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn linear_envelope_reports_no_curve_difference_and_curved_reports_one() {
        let linear: NodeDefinition = serde_json::from_value(json!({
            "envelope": {
                "attack": 0.01,
                "decay": 0.1,
                "sustain": 0.7,
                "release": 0.2,
                "time_scale": 1.0,
                "attack_curve": 0.0,
                "decay_curve": 0.0,
                "release_curve": 0.0,
                "velocity_sensitivity": 1.0
            }
        }))
        .unwrap();
        assert_eq!(playback_differences(&linear).collect::<Vec<_>>(), vec![]);

        for field in ["attack_curve", "decay_curve", "release_curve"] {
            let mut val = json!({
                "envelope": {
                    "attack": 0.01,
                    "decay": 0.1,
                    "sustain": 0.7,
                    "release": 0.2,
                    "time_scale": 1.0,
                    "attack_curve": 0.0,
                    "decay_curve": 0.0,
                    "release_curve": 0.0,
                    "velocity_sensitivity": 1.0
                }
            });
            val["envelope"][field] = json!(-0.5);
            let curved: NodeDefinition = serde_json::from_value(val).unwrap();
            assert_eq!(
                playback_differences(&curved).collect::<Vec<_>>(),
                vec![EnvelopePlaybackDifference::CurveShaping],
                "non-zero {field} must report CurveShaping"
            );
        }
    }
}
