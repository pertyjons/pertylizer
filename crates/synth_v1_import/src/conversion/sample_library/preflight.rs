//! Header-only physical admission before granting PCM construction work.
use super::LibraryConversionError;
use crate::authoring::legacy_sample_assets::{LegacyPcmBytes, LegacyWaveLimits};
use std::io::Cursor;
use synth_project_v2::assets::{PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate};

pub(super) struct WaveQuote {
    pub shape: PcmShape,
    pub pcm: LegacyPcmBytes,
}

pub(super) fn inspect(
    bytes: &[u8],
    limits: LegacyWaveLimits,
) -> Result<Option<WaveQuote>, LibraryConversionError> {
    if bytes.len() > limits.source.get() {
        return Err(LibraryConversionError::Budget);
    }
    let Ok(reader) = hound::WavReader::new(Cursor::new(bytes)) else {
        return Ok(None);
    };
    let spec = reader.spec();
    if !matches!(
        (spec.sample_format, spec.bits_per_sample),
        (hound::SampleFormat::Float, 32) | (hound::SampleFormat::Int, 16 | 24)
    ) {
        return Ok(None);
    }
    let count = reader.len();
    let channels = u32::from(spec.channels);
    if channels == 0 || count == 0 || count % channels != 0 {
        return Ok(None);
    }
    let start = usize::try_from(reader.into_inner().position())
        .map_err(|_| LibraryConversionError::Overflow)?;
    // Hound leaves the cursor immediately after the data chunk header. Its
    // declared length includes container width (24 valid bits may use 32).
    let Some(header) = start
        .checked_sub(8)
        .and_then(|offset| bytes.get(offset..start))
    else {
        return Ok(None);
    };
    let [b'd', b'a', b't', b'a', a, b, c, d] = header else {
        return Ok(None);
    };
    let length = usize::try_from(u32::from_le_bytes([*a, *b, *c, *d]))
        .map_err(|_| LibraryConversionError::Overflow)?;
    if start
        .checked_add(length)
        .is_none_or(|end| end > bytes.len())
    {
        return Ok(None);
    }
    let stored_width =
        u64::try_from(length).map_err(|_| LibraryConversionError::Overflow)? / u64::from(count);
    if !matches!(
        (spec.sample_format, spec.bits_per_sample, stored_width),
        (hound::SampleFormat::Float, 32, 4)
            | (hound::SampleFormat::Int, 16, 2)
            | (hound::SampleFormat::Int, 24, 3 | 4)
    ) {
        return Ok(None);
    }
    let (Ok(rate), Ok(channels), Ok(frames)) = (
        synth_core_v2::DeviceSampleRate::new(spec.sample_rate)
            .map_err(|_| synth_project_v2::assets::AssetError::EmptyShape)
            .and_then(SourceSampleRate::try_from),
        SourceChannelCount::try_from(channels),
        SourceFrameCount::try_from(u64::from(count / channels)),
    ) else {
        return Ok(None);
    };
    let length = u64::from(count)
        .checked_mul(4)
        .and_then(|n| n.checked_add(24))
        .ok_or(LibraryConversionError::Overflow)?;
    let pcm =
        LegacyPcmBytes::new(usize::try_from(length).map_err(|_| LibraryConversionError::Overflow)?);
    if pcm > limits.pcm {
        return Err(LibraryConversionError::Budget);
    }
    Ok(Some(WaveQuote {
        shape: PcmShape::new(rate, channels, frames),
        pcm,
    }))
}
