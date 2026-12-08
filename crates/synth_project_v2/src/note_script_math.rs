//! Binary32 VM views and explicit note-output rounding/saturation laws.

use synth_core_v2::MidiNote;

use crate::{notes::TickSpan, occurrence::LocalNoteTick, sampling::UnitValue};

pub(crate) fn tick_view(tick: LocalNoteTick) -> Option<f32> {
    let value = integer_view(tick.get().unsigned_abs())?;
    Some(if tick.get() < 0 { -value } else { value })
}

pub(crate) fn duration_view(duration: TickSpan) -> Option<f32> {
    integer_view(u128::from(duration.as_u64()))
}

/// Round to binary32, ties to even, without a precision-loss integer cast.
fn integer_view(magnitude: u128) -> Option<f32> {
    if magnitude == 0 {
        return Some(0.0);
    }
    let mut exponent = 127 - magnitude.leading_zeros();
    let mut mantissa = if exponent <= 23 {
        magnitude.checked_shl(23 - exponent)?
    } else {
        let shift = exponent - 23;
        let high = magnitude >> shift;
        let discarded = magnitude & ((1_u128 << shift) - 1);
        let half = 1_u128 << (shift - 1);
        high + u128::from(discarded > half || (discarded == half && high % 2 == 1))
    };
    if mantissa == 1_u128 << 24 {
        mantissa >>= 1;
        exponent += 1;
    }
    if exponent > 127 {
        return None;
    }
    let fraction = u32::try_from(mantissa & 0x7f_ffff).ok()?;
    Some(f32::from_bits(((exponent + 127) << 23) | fraction))
}

/// Computed Script output only: nearest integer, ties upward, saturated to u64.
/// Negative duration is a sentinel handled by the caller, not a numeric repair.
pub(crate) fn rounded_duration(value: f32) -> Option<TickSpan> {
    rounded_unsigned(value).map(TickSpan::new)
}

/// Computed Script pitch: saturate to the MIDI domain and round ties upward.
pub(crate) fn rounded_pitch(value: f32) -> Option<MidiNote> {
    if !value.is_finite() {
        return None;
    }
    u8::try_from(rounded_unsigned(value.clamp(0.0, 127.0))?)
        .ok()
        .and_then(|raw| MidiNote::new(raw).ok())
}

// Unit-neutral arithmetic; callers attach their own domain only after rounding.
fn rounded_unsigned(value: f32) -> Option<u64> {
    if !value.is_finite() || value < 0.0 {
        return None;
    }
    if value >= f32::from_bits(0x5f80_0000) {
        return Some(u64::MAX);
    }
    let bits = value.to_bits();
    let exponent = i32::try_from((bits >> 23) & 255).ok()? - 127;
    let mantissa = u64::from((bits & 0x7f_ffff) | 0x80_0000);
    let result = if exponent < -1 {
        0
    } else if exponent == -1 {
        1
    } else if exponent < 23 {
        let shift = u32::try_from(23 - exponent).ok()?;
        (mantissa + (1_u64 << (shift - 1))) >> shift
    } else {
        mantissa.checked_shl(u32::try_from(exponent - 23).ok()?)?
    };
    Some(result)
}

/// Exact integer * binary32 gate, rounded again, without a minimum-one gate.
pub(crate) fn gated_duration(duration: TickSpan, gate: UnitValue) -> Option<TickSpan> {
    let bits = gate.as_normalized().as_f32().to_bits();
    let exponent = (bits >> 23) & 255;
    let fraction = bits & 0x7f_ffff;
    let (mantissa, shift) = if exponent == 0 {
        (fraction, 149)
    } else {
        (fraction | 0x80_0000, 150 - exponent)
    };
    let product = u128::from(duration.as_u64()) * u128::from(mantissa);
    let rounded = if shift >= 128 {
        0
    } else {
        // Product has <= 88 bits. Even at shift 127 its addition to the
        // half-denominator fits u128, and gate <= 1 bounds the final result.
        (product + (1_u128 << (shift - 1))) >> shift
    };
    u64::try_from(rounded).ok().map(TickSpan::new)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn binary32_views_match_the_independent_decimal_parser() {
        let mut bits = 0x1234_5678_9abc_def0_fedc_ba98_7654_3210_u128;
        for _ in 0..5000 {
            bits = bits
                .wrapping_mul(0xda94_2042_e4dd_58b5_1319_8a2e_0370_7345)
                .wrapping_add(1);
            let signed = i128::from_le_bytes(bits.to_le_bytes());
            let expected = signed.to_string().parse::<f32>().unwrap();
            assert_eq!(
                tick_view(LocalNoteTick::new(signed)).unwrap().to_bits(),
                expected.to_bits()
            );
        }
        for value in [0, 1, 16_777_217, 16_777_219, i128::MAX, i128::MIN] {
            assert_eq!(
                tick_view(LocalNoteTick::new(value)).unwrap().to_bits(),
                value.to_string().parse::<f32>().unwrap().to_bits()
            );
        }
        assert_eq!(
            duration_view(TickSpan::new(u64::MAX)).unwrap().to_bits(),
            0x5f80_0000
        );
    }
    #[test]
    fn duration_outputs_round_ties_up_and_saturate_only_computed_outputs() {
        for (value, expected) in [
            (0.0, 0),
            (-0.0, 0),
            (0.49, 0),
            (0.5, 1),
            (1.5, 2),
            (2.5, 3),
            (f32::from_bits(0x5f80_0000), u64::MAX),
            (f32::MAX, u64::MAX),
        ] {
            assert_eq!(rounded_duration(value), Some(TickSpan::new(expected)));
        }
        for value in [-1.0, f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(rounded_duration(value), None);
        }
    }
    #[test]
    fn pitch_rounding_uses_only_the_midi_domain() {
        for (value, expected) in [
            (-120.0, 0),
            (-0.5, 0),
            (0.49, 0),
            (0.5, 1),
            (60.49, 60),
            (60.5, 61),
            (127.5, 127),
        ] {
            assert_eq!(rounded_pitch(value), Some(MidiNote::new(expected).unwrap()));
        }
        for value in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
            assert_eq!(rounded_pitch(value), None);
        }
    }
    #[test]
    fn gate_rounding_matches_integer_eighths_and_keeps_large_exact_inputs() {
        for duration in 0..=20_u64 {
            for numerator in 0..=8_u16 {
                let gate = UnitValue::try_from(f32::from(numerator) / 8.0).unwrap();
                assert_eq!(
                    gated_duration(TickSpan::new(duration), gate),
                    Some(TickSpan::new((duration * u64::from(numerator) + 4) / 8))
                );
            }
        }
        for (gate, expected) in [
            (0.0, 0),
            (1.0, u64::MAX),
            (0.5, 1_u64 << 63),
            (0.75, (3_u64 << 62) - 1),
            (f32::from_bits(1), 0),
        ] {
            assert_eq!(
                gated_duration(TickSpan::new(u64::MAX), UnitValue::try_from(gate).unwrap()),
                Some(TickSpan::new(expected))
            );
        }
        assert_eq!(
            gated_duration(
                rounded_duration(2.5).unwrap(),
                UnitValue::try_from(0.5).unwrap()
            ),
            Some(TickSpan::new(2))
        );
    }
}
