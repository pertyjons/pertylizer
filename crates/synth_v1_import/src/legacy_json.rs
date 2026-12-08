//! Legacy V1 JSON scalar and map-key decoding helpers.
use serde::{Serialize, de};
use synth_project_v2::values::{ValueError, parse_scalar};

/// V1's JSON u32 map keys use unsigned decimal integer tokens. Escapes have
/// already been decoded; leading zeros, signs and whitespace are not aliases.
pub(crate) fn legacy_u32_map_key<E: de::Error>(key: &str) -> Result<u32, E> {
    if key.is_empty()
        || !key.bytes().all(|byte| byte.is_ascii_digit())
        || (key.len() > 1 && key.starts_with('0'))
    {
        return Err(E::custom("invalid source u32 map key"));
    }
    key.parse().map_err(E::custom)
}

/// Match the active legacy f32 serde decoder, including `float_roundtrip` feature
/// selection. Canonical native JSON retains its independent direct path.
pub(crate) fn parse_legacy_scalar(text: &str) -> Result<f32, ValueError> {
    let checked = parse_scalar(text)?;
    let source: f32 = serde_json::from_str(text).map_err(|_| ValueError::Scalar)?;
    if !source.is_finite() || (source == 0.0 && checked != 0.0) {
        return Err(ValueError::Scalar);
    }
    Ok(source)
}

/// V1's untagged `ParamValue` buffers numeric content before narrowing to `f32`.
/// This path is distinct from direct `f32` decoding under `float_roundtrip`.
pub(crate) fn parse_legacy_parameter_scalar(text: &str) -> Result<f32, ValueError> {
    let checked = parse_scalar(text)?;
    let buffered: serde_json::Value = serde_json::from_str(text).map_err(|_| ValueError::Scalar)?;
    let source: f32 = serde_json::from_value(buffered).map_err(|_| ValueError::Scalar)?;
    if !source.is_finite() || (source == 0.0 && checked != 0.0) {
        return Err(ValueError::Scalar);
    }
    Ok(source)
}

/// For binary32 source/native fields, validate the original native scalar domain
/// before source rounding. Integer, boolean, text, null and composite fields keep
/// their typed decoding; this helper does not promote binary32 to binary64.
pub(crate) fn parse_legacy_value<T: serde::de::DeserializeOwned + Serialize>(
    text: &str,
) -> Result<T, serde_json::Error> {
    let checked: T = serde_json::from_str(text)?;
    let encoded = serde_json::to_value(&checked)?;
    if encoded.as_number().is_some_and(serde_json::Number::is_f64) {
        let source = parse_legacy_scalar(text).map_err(de::Error::custom)?;
        serde_json::from_str(&serde_json::to_string(&source)?)
    } else {
        Ok(checked)
    }
}
