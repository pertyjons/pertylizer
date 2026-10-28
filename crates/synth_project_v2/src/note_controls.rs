//! Off-thread normalized Note Grid control sampling for finite preparation.

use crate::{
    identity::{GraphId, NodeId},
    note_grid::{EnvelopeTrigger, LfoShape, NoteGridConfig},
    notes::TickSpan,
    occurrence::LocalNoteTick,
    sampling::UnitValue,
};
use thiserror::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ControlStepCount(usize);
impl ControlStepCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NoteControlError {
    #[error("graph {graph:?} control {node:?} needs {required:?} steps, capacity is {capacity:?}")]
    StepCapacity {
        graph: GraphId,
        node: NodeId,
        required: ControlStepCount,
        capacity: ControlStepCount,
    },
    #[error("graph {graph:?} node {node:?} has no qualified scalar evaluator")]
    Unsupported { graph: GraphId, node: NodeId },
    #[error("graph {graph:?} control {node:?} scalar arithmetic is unrepresentable")]
    Arithmetic { graph: GraphId, node: NodeId },
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct ControlSource<'a> {
    graph: GraphId,
    pub(crate) node: NodeId,
    config: &'a NoteGridConfig,
}
impl<'a> ControlSource<'a> {
    pub(crate) fn prepare(
        graph: GraphId,
        node: NodeId,
        config: &'a NoteGridConfig,
    ) -> Result<Self, NoteControlError> {
        match config {
            NoteGridConfig::NoteLfo { .. }
            | NoteGridConfig::Envelope {
                trigger: EnvelopeTrigger::SourceOnset,
                ..
            } => {}
            NoteGridConfig::StepLfo { steps, .. } if steps.len() <= 64 => {}
            NoteGridConfig::StepLfo { steps, .. } => {
                return Err(NoteControlError::StepCapacity {
                    graph,
                    node,
                    required: ControlStepCount::new(steps.len()),
                    capacity: ControlStepCount::new(64),
                });
            }
            _ => return Err(NoteControlError::Unsupported { graph, node }),
        }
        Ok(Self {
            graph,
            node,
            config,
        })
    }

    pub(crate) fn sample(
        self,
        tick: LocalNoteTick,
        raw_onsets: &[LocalNoteTick],
    ) -> Result<UnitValue, NoteControlError> {
        let arithmetic = || NoteControlError::Arithmetic {
            graph: self.graph,
            node: self.node,
        };
        let level = match self.config {
            NoteGridConfig::NoteLfo {
                shape,
                period,
                phase,
                depth,
            } => {
                let phase = control_phase(tick, *period, *phase).ok_or_else(arithmetic)?;
                let level = match shape {
                    LfoShape::Sine => 0.5 + 0.5 * libm::sin(std::f64::consts::TAU * phase.fraction),
                    LfoShape::Triangle => {
                        if phase.first_half {
                            2.0 * phase.fraction
                        } else {
                            2.0 * phase.complement
                        }
                    }
                    LfoShape::Saw => phase.fraction,
                    LfoShape::Square => {
                        if phase.first_half {
                            1.0
                        } else {
                            0.0
                        }
                    }
                };
                level * f64::from(depth.as_normalized().as_f32())
            }
            NoteGridConfig::StepLfo { steps, step_length } => {
                if steps.is_empty() {
                    return Ok(UnitValue::MIN);
                }
                let len = i128::try_from(steps.len()).map_err(|_| arithmetic())?;
                let step = if step_length.as_u64() == 0 {
                    0
                } else {
                    tick.get().div_euclid(i128::from(step_length.as_u64()))
                };
                let index = usize::try_from(step.rem_euclid(len)).map_err(|_| arithmetic())?;
                return steps.get(index).copied().ok_or_else(arithmetic);
            }
            NoteGridConfig::Envelope {
                attack,
                decay,
                peak,
                trigger: EnvelopeTrigger::SourceOnset,
            } => {
                let end = attack
                    .as_u64()
                    .checked_add(decay.as_u64())
                    .ok_or_else(arithmetic)?;
                if end == 0 {
                    return Ok(UnitValue::MIN);
                }
                let position = raw_onsets.partition_point(|onset| *onset <= tick);
                let Some(onset) = position
                    .checked_sub(1)
                    .and_then(|index| raw_onsets.get(index))
                else {
                    return Ok(UnitValue::MIN);
                };
                let elapsed = tick.get().checked_sub(onset.get()).ok_or_else(arithmetic)?;
                if elapsed > i128::from(end) {
                    return Ok(UnitValue::MIN);
                }
                let elapsed = u64::try_from(elapsed).map_err(|_| arithmetic())?;
                let peak = f64::from(peak.as_normalized().as_f32());
                if elapsed < attack.as_u64() {
                    peak * to_f64(elapsed) / to_f64(attack.as_u64())
                } else {
                    let into_decay = elapsed - attack.as_u64();
                    if into_decay == 0 {
                        peak
                    } else if decay.as_u64() == 0 || into_decay >= decay.as_u64() {
                        0.0
                    } else {
                        peak * (1.0 - to_f64(into_decay) / to_f64(decay.as_u64()))
                    }
                }
            }
            _ => {
                return Err(NoteControlError::Unsupported {
                    graph: self.graph,
                    node: self.node,
                });
            }
        };
        normalized(level).ok_or_else(arithmetic)
    }
}

struct ControlPhase {
    fraction: f64,
    complement: f64,
    first_half: bool,
}

fn control_phase(tick: LocalNoteTick, period: TickSpan, phase: UnitValue) -> Option<ControlPhase> {
    let period = period.as_u64().max(1);
    let remainder = if period == 1 {
        0
    } else {
        u64::try_from(tick.get().rem_euclid(i128::from(period))).ok()?
    };
    // Treating a zero period as one freezes the sampled phase: both have a
    // zero integer-tick remainder. Phase one consistently aliases zero.
    let phase = if phase == UnitValue::MAX {
        UnitValue::MIN
    } else {
        phase
    };
    let bits = phase.as_normalized().as_f32().to_bits();
    let exponent = (bits >> 23) & 255;
    let fraction = bits & 0x7f_ffff;
    let (mantissa, shift) = if exponent == 0 {
        (fraction, 149)
    } else {
        (fraction | 0x80_0000, 150 - exponent)
    };
    let product = u128::from(period) * u128::from(mantissa);
    let until_wrap = scaled(u128::from(period - remainder), shift);
    let wrapped = until_wrap.is_some_and(|remaining| product >= remaining);
    let denominator = to_f64(period) * libm::scalbn(1.0, i32::try_from(shift).ok()?);
    let (fraction, complement, first_half) = if wrapped {
        let numerator = product.checked_sub(until_wrap?)?;
        let first_half = scaled(u128::from(period), shift).is_none_or(|den| numerator * 2 < den);
        let fraction = wide_f64(numerator) / denominator;
        (fraction, 1.0 - fraction, first_half)
    } else {
        let first_half = if u128::from(remainder) * 2 >= u128::from(period) {
            false
        } else {
            scaled(u128::from(period) - u128::from(remainder) * 2, shift)
                .is_none_or(|distance| distance > product * 2)
        };
        // If scaled remaining distance overflowed u128 it dwarfs the <=88-bit
        // phase product, so ordinary subtraction cannot catastrophically cancel.
        let complement = until_wrap.map_or_else(
            || {
                to_f64(period - remainder) / to_f64(period)
                    - f64::from(phase.as_normalized().as_f32())
            },
            |distance| wide_f64(distance - product) / denominator,
        );
        (
            to_f64(remainder) / to_f64(period) + f64::from(phase.as_normalized().as_f32()),
            complement,
            first_half,
        )
    };
    Some(ControlPhase {
        fraction,
        complement,
        first_half,
    })
}

fn scaled(value: u128, shift: u32) -> Option<u128> {
    value.checked_mul(1_u128.checked_shl(shift)?)
}

#[allow(clippy::cast_possible_truncation)] // Both masked halves are proven u32 values.
fn to_f64(value: u64) -> f64 {
    f64::from((value >> 32) as u32) * 4_294_967_296.0 + f64::from((value & 0xffff_ffff) as u32)
}

#[allow(clippy::cast_possible_truncation)] // Both masked halves are proven u64 values.
fn wide_f64(value: u128) -> f64 {
    to_f64((value >> 64) as u64) * 18_446_744_073_709_551_616.0
        + to_f64((value & u128::from(u64::MAX)) as u64)
}

#[allow(clippy::cast_possible_truncation)] // Computed unit output rounds to binary32; underflow is the declared waveform law.
fn normalized(value: f64) -> Option<UnitValue> {
    if !value.is_finite() {
        return None;
    }
    // Intrinsic saturation of computed floating roundoff to the waveform's
    // mathematical range; authored values have already passed strict decoding.
    UnitValue::try_from(value.clamp(0.0, 1.0) as f32).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    fn scalar(config: &NoteGridConfig, tick: i128, onsets: &[i128]) -> UnitValue {
        let raw: Vec<_> = onsets.iter().copied().map(LocalNoteTick::new).collect();
        ControlSource::prepare(
            GraphId::try_from(1).unwrap(),
            NodeId::try_from(2).unwrap(),
            config,
        )
        .unwrap()
        .sample(LocalNoteTick::new(tick), &raw)
        .unwrap()
    }
    fn lfo(shape: LfoShape, period: u64, phase: f32) -> NoteGridConfig {
        NoteGridConfig::NoteLfo {
            shape,
            period: TickSpan::new(period),
            phase: UnitValue::try_from(phase).unwrap(),
            depth: UnitValue::MAX,
        }
    }
    #[test]
    fn all_waveforms_have_declared_quarter_cycle_values() {
        for (shape, expected) in [
            (LfoShape::Sine, [0.5, 1.0, 0.5, 0.0]),
            (LfoShape::Triangle, [0.0, 0.5, 1.0, 0.5]),
            (LfoShape::Saw, [0.0, 0.25, 0.5, 0.75]),
            (LfoShape::Square, [1.0, 1.0, 0.0, 0.0]),
        ] {
            for (tick, value) in [0, 4, 8, 12].into_iter().zip(expected) {
                assert!(
                    (scalar(&lfo(shape, 16, 0.0), tick, &[])
                        .as_normalized()
                        .as_f32()
                        - value)
                        .abs()
                        < 1.0e-6
                );
            }
        }
        assert_eq!(
            scalar(&lfo(LfoShape::Saw, 16, 0.0), -4, &[]),
            UnitValue::try_from(0.75).unwrap()
        );
        assert_eq!(
            scalar(&lfo(LfoShape::Square, 0, 1.0), i128::MAX, &[]),
            UnitValue::MAX
        );
        assert_eq!(
            scalar(&lfo(LfoShape::Saw, 0, 0.25), -100, &[]),
            UnitValue::try_from(0.25).unwrap()
        );
    }
    #[test]
    fn huge_phase_boundaries_and_tiny_wrapped_phases_do_not_round_through_a_cycle() {
        let tick = i128::from(u64::MAX - 1);
        assert_eq!(
            scalar(&lfo(LfoShape::Square, u64::MAX, 0.0), tick, &[]),
            UnitValue::MIN
        );
        // True wrapped phase is just below 1/2, although binary64 rounds it to 1/2.
        assert_eq!(
            scalar(&lfo(LfoShape::Square, u64::MAX, 0.5), tick, &[]),
            UnitValue::MAX
        );
        let phase = f32::from_bits(0x1f80_0001); // next binary32 above 2^-64
        let value = scalar(&lfo(LfoShape::Saw, u64::MAX, phase), tick, &[])
            .as_normalized()
            .as_f32();
        assert!(
            value > 0.0 && value < 1.0e-25,
            "tiny wrapped phase was cancelled: {value}"
        );
        let tiny_triangle = scalar(&lfo(LfoShape::Triangle, u64::MAX, phase), tick, &[])
            .as_normalized()
            .as_f32();
        assert!(tiny_triangle > 0.0 && tiny_triangle < 1.0e-25);
        let end_triangle = scalar(&lfo(LfoShape::Triangle, u64::MAX, 0.0), tick, &[])
            .as_normalized()
            .as_f32();
        assert!(end_triangle > 0.0 && end_triangle < 1.0e-18);
    }
    #[test]
    fn step_lfo_signed_division_empty_and_frozen_tables_are_explicit() {
        let steps = vec![
            UnitValue::MIN,
            UnitValue::try_from(0.5).unwrap(),
            UnitValue::MAX,
        ];
        let config = NoteGridConfig::StepLfo {
            steps: steps.clone(),
            step_length: TickSpan::new(10),
        };
        for (tick, expected) in [
            (-11, 0.5),
            (-1, 1.0),
            (0, 0.0),
            (10, 0.5),
            (20, 1.0),
            (30, 0.0),
        ] {
            assert_eq!(
                scalar(&config, tick, &[]),
                UnitValue::try_from(expected).unwrap()
            );
        }
        let config = NoteGridConfig::StepLfo {
            steps,
            step_length: TickSpan::new(0),
        };
        assert_eq!(scalar(&config, i128::MIN, &[]), UnitValue::MIN);
        let config = NoteGridConfig::StepLfo {
            steps: vec![],
            step_length: TickSpan::new(10),
        };
        assert_eq!(scalar(&config, i128::MAX, &[]), UnitValue::MIN);
    }
    #[test]
    fn source_envelopes_retrigger_keep_full_tails_and_zero_decay_peak() {
        let config = NoteGridConfig::Envelope {
            attack: TickSpan::new(10),
            decay: TickSpan::new(20),
            peak: UnitValue::MAX,
            trigger: EnvelopeTrigger::SourceOnset,
        };
        for (tick, expected) in [
            (-1, 0.0),
            (0, 0.0),
            (5, 0.5),
            (10, 1.0),
            (20, 0.5),
            (30, 0.0),
            (40, 0.0),
        ] {
            assert_eq!(
                scalar(&config, tick, &[0]),
                UnitValue::try_from(expected).unwrap()
            );
        }
        assert_eq!(scalar(&config, 20, &[0, 20]), UnitValue::MIN);
        let config = NoteGridConfig::Envelope {
            attack: TickSpan::new(0),
            decay: TickSpan::new(4000),
            peak: UnitValue::MAX,
            trigger: EnvelopeTrigger::SourceOnset,
        };
        assert_eq!(
            scalar(&config, 2000, &[0]),
            UnitValue::try_from(0.5).unwrap()
        );
        let config = NoteGridConfig::Envelope {
            attack: TickSpan::new(10),
            decay: TickSpan::new(0),
            peak: UnitValue::MAX,
            trigger: EnvelopeTrigger::SourceOnset,
        };
        assert_eq!(scalar(&config, 10, &[0]), UnitValue::MAX);
        assert_eq!(scalar(&config, 11, &[0]), UnitValue::MIN);
        let config = NoteGridConfig::Envelope {
            attack: TickSpan::new(0),
            decay: TickSpan::new(0),
            peak: UnitValue::MAX,
            trigger: EnvelopeTrigger::SourceOnset,
        };
        assert_eq!(scalar(&config, 0, &[0]), UnitValue::MIN);
    }
}
