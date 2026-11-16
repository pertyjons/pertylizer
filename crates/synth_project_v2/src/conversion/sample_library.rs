//! Staged best-effort library assets; no file I/O, publication or playback.
mod metadata;
mod preflight;
mod reporting;

use super::{
    catalogue::Catalogue,
    report::{Omission, ReportError, SampleDecodeEvidence},
    source::{CaptureError, JsonPointer, SourceCapture, SourceCoordinate, SourceMemberName},
};
use crate::{
    assets::{AssetError, CanonicalAssets},
    authoring::{
        AllocationBatch,
        legacy_sample_assets::{
            LegacyBundleMetadata, LegacyMetadataEntryCount, LegacyPcmBytes, LegacySampleAssetError,
            LegacyWaveCapture, LegacyWaveKey, LegacyWaveLimits,
        },
    },
    identity::{AllocationError, ProjectNamespace, SampleId},
    sampling::{SampleAsset, SamplingData, SamplingError},
};
use std::{collections::HashMap, sync::Arc};
use synth_core::{MidiNote, SampleId as SourceSampleId};

/// What the actual V1 whole-table decoder would do, independently of salvage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceMetadataStatus {
    Absent,
    Accepted,
    Rejected,
}

/// Read-only V1 metadata interpretation, without PCM or native asset ownership.
#[derive(Debug)]
#[must_use]
pub struct LibrarySourceMetadata {
    capture: Arc<SourceCapture>,
    status: SourceMetadataStatus,
    roots: HashMap<SourceSampleId, MidiNote>,
}
impl LibrarySourceMetadata {
    pub const fn status(&self) -> SourceMetadataStatus {
        self.status
    }
    /// Metadata-derived root a V1 hydration request would use if its WAV loads.
    /// This does not establish resource availability or claim a loaded buffer.
    pub fn root_key(
        &self,
        capture: &Arc<SourceCapture>,
        source: SourceSampleId,
    ) -> Result<MidiNote, LibraryConversionError> {
        if !Arc::ptr_eq(capture, &self.capture) {
            return Err(CaptureError::Coordinate.into());
        }
        Ok(self
            .roots
            .get(&source)
            .copied()
            .unwrap_or(MidiNote::new(60)))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LibrarySampleCount(usize);
impl LibrarySampleCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Total PCM counts attempted construction, including a later decode failure.
/// It is neither retained-memory accounting nor a grant to a real-time thread.
#[derive(Debug, Clone, Copy)]
pub struct LibraryWaveLimits {
    pub wave: LegacyWaveLimits,
    pub total_pcm: LegacyPcmBytes,
    pub samples: LibrarySampleCount,
}

#[derive(Debug, thiserror::Error)]
pub enum LibraryConversionError {
    #[error("library conversion requires a project-library source capture, not standalone JSON")]
    ProjectLibraryCaptureRequired,
    #[error("sample library exceeds its trusted construction or entity budget")]
    Budget,
    #[error("sample library size arithmetic is unrepresentable")]
    Overflow,
    #[error("sample decoder disagrees with its admitted physical header")]
    DecoderQuote,
    #[error(transparent)]
    Capture(#[from] CaptureError),
    #[error(transparent)]
    Decode(#[from] LegacySampleAssetError),
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Report(#[from] ReportError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Sampling(#[from] SamplingError),
}

#[derive(Debug, Clone, Copy)]
pub struct LibraryLimits {
    pub waves: LibraryWaveLimits,
    pub metadata_rows: LegacyMetadataEntryCount,
}

#[derive(Debug)]
#[must_use]
pub struct LibraryConversion {
    pub sampling: SamplingData,
    pub assets: CanonicalAssets,
    pub bindings: LibraryWaveBindings,
    pub trace: LibraryTrace,
    pub allocation: AllocationBatch,
    pub attempted_pcm: LegacyPcmBytes,
    pub source_metadata: LibrarySourceMetadata,
}
pub use reporting::LibraryTrace;

/// Complete library value/asset staging and report preparation. The parent still
/// owns all project fields, dependent Samplers and atomic candidate publication.
pub fn convert_sample_library(
    capture: Arc<SourceCapture>,
    allocation: AllocationBatch,
    namespace: ProjectNamespace,
    catalogue: &Catalogue,
    limits: LibraryLimits,
) -> Result<LibraryConversion, LibraryConversionError> {
    let stage = capture_library_waves(capture, allocation, limits.waves)?;
    metadata::convert(stage, namespace, catalogue, limits.metadata_rows)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LibrarySampleResolution {
    Retained(SampleId),
    Omitted,
    Undeclared,
}

/// Temporary source identities, scoped to the exact immutable capture.
#[derive(Debug)]
#[must_use]
pub struct LibraryWaveBindings {
    capture: Arc<SourceCapture>,
    rows: HashMap<SourceSampleId, LibrarySampleResolution>,
}
impl LibraryWaveBindings {
    pub(crate) fn capture(&self) -> &Arc<SourceCapture> {
        &self.capture
    }
    /// Unordered, source-scoped identity pairs. Callers choose a deterministic
    /// allocation order; iteration position is never identity.
    pub fn retained_pairs(&self) -> impl Iterator<Item = (SourceSampleId, SampleId)> + '_ {
        self.rows
            .iter()
            .filter_map(|(source, resolution)| match resolution {
                LibrarySampleResolution::Retained(sample) => Some((*source, *sample)),
                LibrarySampleResolution::Omitted | LibrarySampleResolution::Undeclared => None,
            })
    }
    pub fn resolve(
        &self,
        capture: &Arc<SourceCapture>,
        source: SourceSampleId,
    ) -> Result<LibrarySampleResolution, LibraryConversionError> {
        if !Arc::ptr_eq(capture, &self.capture) {
            return Err(CaptureError::Coordinate.into());
        }
        Ok(self
            .rows
            .get(&source)
            .copied()
            .unwrap_or(LibrarySampleResolution::Undeclared))
    }
}

#[derive(Debug)]
#[must_use]
pub struct LibraryMemberOmission {
    coordinate: SourceCoordinate,
    reason: Omission,
}
impl LibraryMemberOmission {
    pub fn coordinate(&self) -> &SourceCoordinate {
        &self.coordinate
    }
    pub const fn reason(&self) -> Omission {
        self.reason
    }
}

/// Owns the constructor seed and its source/PCM witness. Metadata conversion
/// consumes these seeds before the parent constructs and validates its candidate.
#[derive(Debug)]
#[must_use]
pub struct LibrarySampleSeed {
    pub sample: SampleAsset,
    pub decoded: SampleDecodeEvidence,
}

/// An intermediate library stage, not a complete conversion/report. Supporting
/// metadata remains captured and unconsumed. Dropping this stage publishes nothing.
#[derive(Debug)]
#[must_use]
pub struct LibraryWaveStage {
    pub seeds: Vec<LibrarySampleSeed>,
    pub assets: CanonicalAssets,
    pub bindings: LibraryWaveBindings,
    pub omissions: Vec<LibraryMemberOmission>,
    pub allocation: AllocationBatch,
    pub attempted_pcm: LegacyPcmBytes,
}

/// Census all library members before selecting any filename. Numeric source order
/// determines allocation/work order; aliases are all omitted, never overwritten.
pub fn capture_library_waves(
    capture: Arc<SourceCapture>,
    mut allocation: AllocationBatch,
    limits: LibraryWaveLimits,
) -> Result<LibraryWaveStage, LibraryConversionError> {
    if capture.primary().kind() != super::source::ConversionSourceKind::Project {
        return Err(LibraryConversionError::ProjectLibraryCaptureRequired);
    }
    let mut census = HashMap::<SourceSampleId, Vec<SourceMemberName>>::new();
    let mut omissions = Vec::new();
    let primary = capture.primary_member_name();
    for member in capture.members() {
        if member.name() == &primary || member.name().as_str() == "metadata.json" {
            continue;
        }
        if let Ok(key) = LegacyWaveKey::parse(member.name().as_str().to_owned()) {
            census
                .entry(key.source())
                .or_default()
                .push(member.name().clone());
        } else {
            omissions.push(LibraryMemberOmission {
                coordinate: capture.coordinate(member.name(), JsonPointer::root())?,
                reason: Omission::UnsupportedKind,
            });
        }
    }
    let mut rows = HashMap::new();
    let mut seeds = Vec::new();
    let mut assets = CanonicalAssets::default();
    let mut attempted_pcm = 0usize;
    let mut ordered = census.into_iter().collect::<Vec<_>>();
    ordered.sort_by_key(|(source, _)| source.as_u64());
    for (source, names) in ordered {
        rows.insert(source, LibrarySampleResolution::Omitted);
        if names.len() != 1 {
            for name in names {
                omissions.push(LibraryMemberOmission {
                    coordinate: capture.coordinate(&name, JsonPointer::root())?,
                    reason: Omission::InvalidAsset,
                });
            }
            continue;
        }
        let Some(name) = names.first() else {
            return Err(LibraryConversionError::DecoderQuote);
        };
        let member = capture.member(name).ok_or(CaptureError::Coordinate)?;
        let coordinate = capture.coordinate(name, JsonPointer::root())?;
        let Some(quote) = preflight::inspect(member.bytes(), limits.wave)? else {
            omissions.push(LibraryMemberOmission {
                coordinate,
                reason: Omission::InvalidAsset,
            });
            continue;
        };
        if seeds.len() >= limits.samples.get() {
            return Err(LibraryConversionError::Budget);
        }
        attempted_pcm = attempted_pcm
            .checked_add(quote.pcm.get())
            .ok_or(LibraryConversionError::Overflow)?;
        if attempted_pcm > limits.total_pcm.get() {
            return Err(LibraryConversionError::Budget);
        }
        // The grant is consumed before the only sample decode. Invalid payloads
        // do not refund attempted work or bypass admission for following members.
        let key = LegacyWaveKey::parse(name.as_str().to_owned())?;
        let decoded = match LegacyWaveCapture::decode(key, member.bytes().into(), limits.wave) {
            Ok(wave) => wave,
            Err(
                LegacySampleAssetError::Wav(_)
                | LegacySampleAssetError::Shape
                | LegacySampleAssetError::Pcm24
                | LegacySampleAssetError::Asset(AssetError::NonFinitePcm { .. }),
            ) => {
                omissions.push(LibraryMemberOmission {
                    coordinate,
                    reason: Omission::InvalidAsset,
                });
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        if decoded.shape() != quote.shape || decoded.pcm().bytes().len() != quote.pcm.get() {
            return Err(LibraryConversionError::DecoderQuote);
        }
        let target = allocation.allocate()?;
        let evidence = SampleDecodeEvidence::capture(coordinate, &decoded)?;
        let (sample, payloads) = LegacyBundleMetadata::absent()
            .prepare_sample(decoded, target)?
            .admit()?
            .into_parts();
        for payload in payloads {
            let _admitted = assets.insert(payload)?;
        }
        seeds.push(LibrarySampleSeed {
            sample,
            decoded: evidence,
        });
        rows.insert(source, LibrarySampleResolution::Retained(target));
    }
    Ok(LibraryWaveStage {
        seeds,
        assets,
        bindings: LibraryWaveBindings { capture, rows },
        omissions,
        allocation,
        attempted_pcm: LegacyPcmBytes::new(attempted_pcm),
    })
}
