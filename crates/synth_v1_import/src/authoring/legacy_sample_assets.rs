//! In-memory legacy bundle sample bytes and metadata; no archive/file I/O or playback authority.
use std::io::Cursor;
use synth_core::SampleId;
use synth_project_v2::{
    assets::{
        AssetEncoding, AssetError, CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount,
        SourceSampleRate,
    },
    identity::SampleId as CanonicalSampleId,
    sampling::{SampleAsset, SampleDefaults, SampleOrigin, SampleSource, SamplingError},
};
use thiserror::Error;
mod metadata;
pub use metadata::{
    LegacyBundleMetadata, LegacyMetadataEntry, LegacyMetadataIndex, LegacyMetadataLimits,
    LegacyMetadataPresence, LegacyMetadataResolution,
};

macro_rules! quantity {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        #[must_use]
        pub struct $name(usize);
        impl $name {
            pub const fn new(value: usize) -> Self {
                Self(value)
            }
            pub const fn get(self) -> usize {
                self.0
            }
        }
    };
}
quantity!(LegacyMetadataBytes);
quantity!(LegacyMetadataEntryCount);
quantity!(LegacyWaveBytes);
quantity!(LegacyPcmBytes);
#[derive(Debug, Clone, Copy)]
pub struct LegacyWaveLimits {
    pub source: LegacyWaveBytes,
    pub pcm: LegacyPcmBytes,
}
/// Exact legacy archive-entry spelling; inert text, never a path to open.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LegacyWaveKey {
    text: String,
    source: SampleId,
}
impl LegacyWaveKey {
    pub fn parse(text: String) -> Result<Self> {
        let id = text
            .strip_prefix("samples/")
            .and_then(|value| value.strip_suffix(".wav"))
            .and_then(|value| value.parse::<u64>().ok())
            .filter(|value| *value > 0)
            .ok_or(LegacySampleAssetError::EntryKey)?;
        Ok(Self {
            text,
            source: SampleId::new(id),
        })
    }
    pub fn as_str(&self) -> &str {
        &self.text
    }
    pub const fn source(&self) -> SampleId {
        self.source
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyWaveEncoding {
    Float32,
    Pcm16,
    Pcm24,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyShapeField {
    Rate,
    Channels,
    Frames,
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LegacyShapeConflict {
    field: LegacyShapeField,
    declared: String,
    decoded: String,
}
impl LegacyShapeConflict {
    pub const fn field(&self) -> LegacyShapeField {
        self.field
    }
    pub fn declared(&self) -> &str {
        &self.declared
    }
    pub fn decoded(&self) -> &str {
        &self.decoded
    }
}
#[derive(Debug, Error)]
pub enum LegacySampleAssetError {
    #[error("legacy sample entry must be samples/<positive u64>.wav")]
    EntryKey,
    #[error("legacy WAV needs {required:?} bytes, capacity {limit:?}")]
    SourceBytes {
        required: LegacyWaveBytes,
        limit: LegacyWaveBytes,
    },
    #[error("legacy decoded PCM needs {required:?}, capacity {limit:?}")]
    PcmBytes {
        required: LegacyPcmBytes,
        limit: LegacyPcmBytes,
    },
    #[error("legacy sample byte/count arithmetic is unrepresentable")]
    Overflow,
    #[error("unsupported legacy WAV {format:?} {bits}-bit")]
    Format {
        format: hound::SampleFormat,
        bits: u16,
    },
    #[error("legacy WAV is empty or has incomplete interleaved frames")]
    Shape,
    #[error("legacy PCM24 value is outside its exact integer domain")]
    Pcm24,
    #[error("legacy sample {legacy} has conflicting manifest shape: {conflicts:?}")]
    Conflicts {
        legacy: SampleId,
        conflicts: Vec<LegacyShapeConflict>,
    },
    #[error(transparent)]
    Wav(#[from] hound::Error),
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Sampling(#[from] SamplingError),
    #[error("cannot reserve decoded sample storage: {0}")]
    Allocation(#[from] std::collections::TryReserveError),
    #[error("metadata needs {required:?} bytes, capacity {limit:?}")]
    MetadataBytes {
        required: LegacyMetadataBytes,
        limit: LegacyMetadataBytes,
    },
    #[error("metadata needs {required:?} entries, capacity {limit:?}")]
    MetadataEntries {
        required: LegacyMetadataEntryCount,
        limit: LegacyMetadataEntryCount,
    },
    #[error("legacy sample metadata: {0}")]
    Metadata(#[from] serde_json::Error),
}
type Result<T> = std::result::Result<T, LegacySampleAssetError>;
/// A decoder-created pairing. No constructor accepts independent PCM or a claimed shape.
#[derive(Debug)]
#[must_use]
pub struct LegacyWaveCapture {
    key: LegacyWaveKey,
    encoding: LegacyWaveEncoding,
    shape: PcmShape,
    original: CanonicalAsset,
    pcm: CanonicalAsset,
}
// Both terms are exact in binary32, as is their sum over the signed 24-bit domain.
fn exact_pcm24(value: i32) -> Result<f32> {
    if !(-8_388_608..=8_388_607).contains(&value) {
        return Err(LegacySampleAssetError::Pcm24);
    }
    let high = i16::try_from(value >> 8).map_err(|_| LegacySampleAssetError::Pcm24)?;
    let low = u8::try_from(value & 255).map_err(|_| LegacySampleAssetError::Pcm24)?;
    Ok(f32::from(high) * 256.0 + f32::from(low))
}
fn append_sample(samples: &mut Vec<f32>, limit: usize, sample: f32) -> Result<()> {
    if samples.len() >= limit {
        return Err(LegacySampleAssetError::Shape);
    }
    samples.push(sample);
    Ok(())
}
impl LegacyWaveCapture {
    pub fn decode(key: LegacyWaveKey, bytes: Box<[u8]>, limits: LegacyWaveLimits) -> Result<Self> {
        let required = LegacyWaveBytes::new(bytes.len());
        if required > limits.source {
            return Err(LegacySampleAssetError::SourceBytes {
                required,
                limit: limits.source,
            });
        }
        let mut reader = hound::WavReader::new(Cursor::new(bytes.as_ref()))?;
        let spec = reader.spec();
        let encoding = match (spec.sample_format, spec.bits_per_sample) {
            (hound::SampleFormat::Float, 32) => LegacyWaveEncoding::Float32,
            (hound::SampleFormat::Int, 16) => LegacyWaveEncoding::Pcm16,
            (hound::SampleFormat::Int, 24) => LegacyWaveEncoding::Pcm24,
            (format, bits) => return Err(LegacySampleAssetError::Format { format, bits }),
        };
        let channels = u32::from(spec.channels);
        let count = reader.len();
        if channels == 0 || count == 0 || count % channels != 0 {
            return Err(LegacySampleAssetError::Shape);
        }
        let length = u64::from(count)
            .checked_mul(4)
            .and_then(|n| n.checked_add(24))
            .ok_or(LegacySampleAssetError::Overflow)?;
        let required = LegacyPcmBytes::new(
            usize::try_from(length).map_err(|_| LegacySampleAssetError::Overflow)?,
        );
        if required > limits.pcm {
            return Err(LegacySampleAssetError::PcmBytes {
                required,
                limit: limits.pcm,
            });
        }
        let shape = PcmShape::new(
            SourceSampleRate::try_from(
                synth_core_v2::DeviceSampleRate::new(spec.sample_rate)
                    .map_err(|_| AssetError::EmptyShape)?,
            )?,
            SourceChannelCount::try_from(channels)?,
            SourceFrameCount::try_from(u64::from(count / channels))?,
        );
        let count = usize::try_from(count).map_err(|_| LegacySampleAssetError::Overflow)?;
        let mut samples = Vec::new();
        samples.try_reserve_exact(count)?;
        match encoding {
            LegacyWaveEncoding::Float32 => {
                for sample in reader.samples::<f32>() {
                    append_sample(&mut samples, count, sample?)?;
                }
            }
            LegacyWaveEncoding::Pcm16 => {
                for sample in reader.samples::<i16>() {
                    append_sample(
                        &mut samples,
                        count,
                        f32::from(sample?) / f32::from(i16::MAX),
                    )?;
                }
            }
            LegacyWaveEncoding::Pcm24 => {
                for sample in reader.samples::<i32>() {
                    append_sample(&mut samples, count, exact_pcm24(sample?)? / 8_388_607.0)?;
                }
            }
        }
        if samples.len() != count {
            return Err(LegacySampleAssetError::Shape);
        }
        let pcm = CanonicalAsset::from_pcm(shape, &samples)?;
        let original = CanonicalAsset::from_bytes(AssetEncoding::SourceBytesV1, bytes)?;
        Ok(Self {
            key,
            encoding,
            shape,
            original,
            pcm,
        })
    }
    pub fn key(&self) -> &LegacyWaveKey {
        &self.key
    }
    pub const fn encoding(&self) -> LegacyWaveEncoding {
        self.encoding
    }
    pub const fn shape(&self) -> PcmShape {
        self.shape
    }
    pub fn original(&self) -> &CanonicalAsset {
        &self.original
    }
    pub fn pcm(&self) -> &CanonicalAsset {
        &self.pcm
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyBundleSampleDraft {
    sample: SampleAsset,
    wave: LegacyWaveCapture,
    resolution: LegacyMetadataResolution,
    conflicts: Vec<LegacyShapeConflict>,
}
impl LegacyBundleSampleDraft {
    pub fn sample(&self) -> &SampleAsset {
        &self.sample
    }
    pub fn wave(&self) -> &LegacyWaveCapture {
        &self.wave
    }
    pub fn resolution(&self) -> &LegacyMetadataResolution {
        &self.resolution
    }
    pub fn conflicts(&self) -> &[LegacyShapeConflict] {
        &self.conflicts
    }
    /// Metadata/decoded-byte agreement only; whole document and playback admission remain separate.
    pub fn admit(self) -> Result<AdmittedLegacyBundleSample> {
        if !self.conflicts.is_empty() {
            return Err(LegacySampleAssetError::Conflicts {
                legacy: self.wave.key.source(),
                conflicts: self.conflicts,
            });
        }
        Ok(AdmittedLegacyBundleSample(self))
    }
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedLegacyBundleSample(LegacyBundleSampleDraft);
impl AdmittedLegacyBundleSample {
    pub fn draft(&self) -> &LegacyBundleSampleDraft {
        &self.0
    }
    #[must_use = "stage the sample and both original/decoded assets in the same validated candidate"]
    pub fn into_parts(self) -> (SampleAsset, [CanonicalAsset; 2]) {
        (self.0.sample, [self.0.wave.original, self.0.wave.pcm])
    }
}
