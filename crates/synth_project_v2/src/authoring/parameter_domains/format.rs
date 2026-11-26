//! Human-readable display of the shortest authored binary32 decimal.
use super::ParameterDomain;

impl ParameterDomain {
    /// Multiply the decimal significand before applying its decimal exponent.
    /// The shortest binary32 decimal has at most nine significant digits. All
    /// display factors are integers up to 1,000, so this product is exact in f64.
    pub fn display_text(&self, native: f32) -> String {
        scaled_text(native, self.display_units_per_native_unit)
    }
}

pub fn display_percent(native: f32) -> String {
    scaled_text(native, 100.)
}

fn scaled_text(native: f32, factor: f64) -> String {
    let scientific = format!("{native:e}");
    let Some((digits, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let fraction = digits
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    let Ok(mantissa) = digits.replace('.', "").parse::<f64>() else {
        return scientific;
    };
    let Ok(exponent) = exponent.parse::<i32>() else {
        return scientific;
    };
    let Ok(decimals) = i32::try_from(fraction) else {
        return scientific;
    };
    let product = mantissa * factor;
    let exact = format!("{product}e{}", exponent - decimals);
    let Ok(value) = exact.parse::<f64>() else {
        return exact;
    };
    if value != 0. && !(0.000001..1e12).contains(&value.abs()) {
        format!("{value:e}")
    } else {
        value.to_string()
    }
}

#[cfg(test)]
mod tests {
    use super::super::field;
    #[test]
    fn display_preserves_shortest_decimal_through_unit_changes() {
        for (kind, path, input, expected) in [
            ("lfo", "/depth", 0.29, "29"),
            ("lfo", "/phase", 1.0_f32.next_down(), "359.9999784"),
            ("lfo", "/sync_division", 0.015625, "1"),
            ("oscillator", "/level", f32::MAX, "3.4028235e40"),
        ] {
            assert_eq!(field(kind, path).unwrap().display_text(input), expected);
        }
    }
}
