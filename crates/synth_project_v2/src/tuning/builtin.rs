//! Authored builtin definitions; prepared frequency tables remain derived data.
use super::*;
use synth_core::tuning::TuningPreset;

impl TuningDefinition {
    /// Construct a shared builtin as ordinary canonical scale/mapping data.
    /// The caller owns identity allocation. This neither changes the default
    /// project writer nor imports a prepared V1 frequency table.
    pub fn from_builtin(
        preset: TuningPreset,
        id: TuningId,
        mapping: KeyboardMappingId,
    ) -> Result<Self, TuningError> {
        let (scale, origin) = match preset {
            TuningPreset::EqualTemperament | TuningPreset::ET19 | TuningPreset::ET31 => {
                let count: u16 = match preset {
                    TuningPreset::ET19 => 19,
                    TuningPreset::ET31 => 31,
                    _ => 12,
                };
                let mut degrees = Vec::with_capacity(usize::from(count));
                for step in 0..count {
                    degrees.push(ScaleInterval::Cents {
                        value: ScaleCents::try_from(Cents::new(
                            f32::from(step) * 1200.0 / f32::from(count),
                        ))?,
                    });
                }
                (
                    ScaleDefinition::new(
                        ScaleInterval::Cents {
                            value: ScaleCents::try_from(Cents::OCTAVE)?,
                        },
                        degrees,
                    )?,
                    i32::from(MidiNote::A4.as_u8()),
                )
            }
            TuningPreset::JustIntonation | TuningPreset::Pythagorean => {
                // Constant source representations are checked before becoming
                // domain intervals, just like other authored ratio input.
                let ratios = match preset {
                    TuningPreset::JustIntonation => JUST_RATIOS,
                    _ => PYTHAGOREAN_RATIOS,
                };
                let mut degrees = Vec::with_capacity(ratios.len());
                for (numerator, denominator) in ratios {
                    degrees.push(ScaleInterval::Ratio {
                        numerator: NonZeroU32::new(numerator)
                            .ok_or(TuningError::InvalidDegreeOrder)?,
                        denominator: NonZeroU32::new(denominator)
                            .ok_or(TuningError::InvalidDegreeOrder)?,
                    });
                }
                (
                    ScaleDefinition::new(
                        ScaleInterval::Ratio {
                            numerator: NonZeroU32::new(2).ok_or(TuningError::InvalidPeriod)?,
                            denominator: NonZeroU32::MIN,
                        },
                        degrees,
                    )?,
                    0,
                )
            }
        };
        let mut keys = [ScaleDegree::new(0); 128];
        for (key, degree) in (0_i32..128).zip(&mut keys) {
            *degree = ScaleDegree::new(key - origin);
        }
        Self::new(
            id,
            preset.name().into(),
            scale,
            KeyboardMapping::new(mapping, keys),
            MidiNote::A4,
            ReferenceFrequency::try_from(Hertz::A4)?,
            None,
        )
    }
}

const JUST_RATIOS: [(u32, u32); 12] = [
    (1, 1),
    (16, 15),
    (9, 8),
    (6, 5),
    (5, 4),
    (4, 3),
    (45, 32),
    (3, 2),
    (8, 5),
    (5, 3),
    (9, 5),
    (15, 8),
];
const PYTHAGOREAN_RATIOS: [(u32, u32); 12] = [
    (1, 1),
    (256, 243),
    (9, 8),
    (32, 27),
    (81, 64),
    (4, 3),
    (729, 512),
    (3, 2),
    (128, 81),
    (27, 16),
    (16, 9),
    (243, 128),
];
