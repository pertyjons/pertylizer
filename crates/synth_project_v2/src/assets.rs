//! Memory-only Project I/O asset verification, outside ProjectDocument.
//!
//! Canonical assets contain authored source bytes. Preparation exposes separate,
//! nonserialized DSP images; those are never canonical asset encodings. External
//! readers must enforce trusted streaming/read/allocation budgets before owning
//! source bytes. This module does not read files, extract archives or relink paths.

mod pcm_storage;
mod preparation;
pub use preparation::{
    DerivedPcm, DerivedPcmFrame, DerivedPcmRegion, PcmPreparationAlgorithm, PcmPreparationError,
    PcmPreparationGeometry, PcmPreparationKey, PcmPreparationLimits, PcmPreparationProfile,
    PcmPreparationQuote, PcmPreparationWork, PreparedFrameCount, prepare_derived_pcm,
};
#[path = "snapshot_storage/assets.rs"]
mod snapshot_backing;
pub use pcm_storage::CanonicalPcmStorageQuote;

use std::{
    fmt,
    num::{NonZeroU32, NonZeroU64},
    str::FromStr,
    sync::Arc,
};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use sha2::{Digest, Sha256};
use synth_core_v2::DeviceSampleRate;
use thiserror::Error;
#[cfg(test)]
#[path = "snapshot_storage/assets_original.rs"]
mod storage_original;

#[derive(Debug, Error)]
pub enum AssetError {
    #[error("canonical PCM storage requires {required:?}, available {available:?}")]
    StorageBudget {
        required: crate::snapshot_storage::SnapshotStorageBytes,
        available: crate::snapshot_storage::SnapshotStorageBytes,
    },
    #[error("canonical PCM allocation capacity exceeds its admitted backing quote")]
    StorageCapacity,
    #[error("an asset ID must be sha256: followed by 64 lowercase hexadecimal digits")]
    InvalidId,
    #[error("canonical PCM has an invalid or truncated PTYPCM2 header")]
    InvalidHeader,
    #[error("PCM sample rate, channel count and frame count must be positive")]
    EmptyShape,
    #[error("canonical PCM byte-length arithmetic overflowed")]
    LengthOverflow,
    #[error("canonical PCM length mismatch: expected {expected}, found {actual}")]
    LengthMismatch { expected: u64, actual: u64 },
    #[error("canonical PCM contains a non-finite value at interleaved sample {index}")]
    NonFinitePcm { index: usize },
    #[error("asset {0} is missing")]
    Missing(AssetId),
    #[error("asset {id} has encoding {actual:?}, expected {expected:?}")]
    EncodingMismatch {
        id: AssetId,
        expected: AssetEncoding,
        actual: AssetEncoding,
    },
    #[error("equal asset digest {0} has unequal canonical bytes")]
    DigestCollision(AssetId),
    #[error("canonical bytes do not match claimed asset ID {0}")]
    DigestMismatch(AssetId),
    #[error("cannot reserve canonical PCM byte storage: {0}")]
    Allocation(#[from] std::collections::TryReserveError),
}

/// Exact canonical payload length, distinct from a requested allocation quote.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct AssetPayloadBytes(u64);
impl AssetPayloadBytes {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Digest identity of exact uncompressed canonical bytes, not an entity ordinal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
#[must_use]
pub struct AssetId([u8; 32]);

impl AssetId {
    fn of(bytes: &[u8]) -> Self {
        Self(Sha256::digest(bytes).into())
    }
}

impl fmt::Display for AssetId {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("sha256:")?;
        for byte in self.0 {
            write!(formatter, "{byte:02x}")?;
        }
        Ok(())
    }
}

impl FromStr for AssetId {
    type Err = AssetError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        let text = value.strip_prefix("sha256:").ok_or(AssetError::InvalidId)?;
        if text.len() != 64 {
            return Err(AssetError::InvalidId);
        }
        let nibble = |byte| match byte {
            b'0'..=b'9' => Ok(byte - b'0'),
            b'a'..=b'f' => Ok(byte - b'a' + 10),
            _ => Err(AssetError::InvalidId),
        };
        let mut digest = [0; 32];
        for (pair, destination) in text.as_bytes().as_chunks::<2>().0.iter().zip(&mut digest) {
            *destination = nibble(pair[0])? * 16 + nibble(pair[1])?;
        }
        Ok(Self(digest))
    }
}

impl Serialize for AssetId {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for AssetId {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        String::deserialize(deserializer)?
            .parse()
            .map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AssetEncoding {
    #[serde(rename = "pcm-f32le-v1")]
    PcmF32LeV1,
    #[serde(rename = "source-bytes-v1")]
    SourceBytesV1,
}

/// Positive source sample rate. The device unit is reused without its host
/// engine ceiling: canonical audio is not limited by one renderer's rate range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourceSampleRate(DeviceSampleRate);

impl TryFrom<DeviceSampleRate> for SourceSampleRate {
    type Error = AssetError;
    fn try_from(value: DeviceSampleRate) -> Result<Self, Self::Error> {
        if value.as_u32() == 0 {
            return Err(AssetError::EmptyShape);
        }
        Ok(Self(value))
    }
}

impl SourceSampleRate {
    pub const fn as_device_rate(self) -> DeviceSampleRate {
        self.0
    }
}

/// Source channel count, not a hardware device's smaller channel representation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourceChannelCount(NonZeroU32);

impl TryFrom<u32> for SourceChannelCount {
    type Error = AssetError;
    fn try_from(value: u32) -> Result<Self, Self::Error> {
        NonZeroU32::new(value)
            .map(Self)
            .ok_or(AssetError::EmptyShape)
    }
}

impl SourceChannelCount {
    pub const fn as_u32(self) -> u32 {
        self.0.get()
    }
}

/// Positive frames in canonical source audio, independent of address-space size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourceFrameCount(NonZeroU64);

impl TryFrom<u64> for SourceFrameCount {
    type Error = AssetError;
    fn try_from(value: u64) -> Result<Self, Self::Error> {
        NonZeroU64::new(value)
            .map(Self)
            .ok_or(AssetError::EmptyShape)
    }
}

impl SourceFrameCount {
    pub const fn as_u64(self) -> u64 {
        self.0.get()
    }
}

/// Positive typed PCM shape, checked against bytes when constructing an asset.
/// An asset's shape is derived from its header, never a second saved header.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PcmShape {
    rate: SourceSampleRate,
    channels: SourceChannelCount,
    frames: SourceFrameCount,
}

impl PcmShape {
    pub const fn new(
        rate: SourceSampleRate,
        channels: SourceChannelCount,
        frames: SourceFrameCount,
    ) -> Self {
        Self {
            rate,
            channels,
            frames,
        }
    }
    pub const fn rate(self) -> SourceSampleRate {
        self.rate
    }
    pub const fn channels(self) -> SourceChannelCount {
        self.channels
    }
    pub const fn frames(self) -> SourceFrameCount {
        self.frames
    }

    pub(crate) fn byte_length(self) -> Result<u64, AssetError> {
        self.frames
            .as_u64()
            .checked_mul(u64::from(self.channels.as_u32()))
            .and_then(|samples| samples.checked_mul(4))
            .and_then(|payload| payload.checked_add(24))
            .ok_or(AssetError::LengthOverflow)
    }
}

/// Immutable verified asset. No mutable byte accessor and no path authority.
#[must_use]
pub struct CanonicalAsset {
    id: AssetId,
    encoding: AssetEncoding,
    bytes: Box<[u8]>,
    pcm_shape: Option<PcmShape>,
}

impl fmt::Debug for CanonicalAsset {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CanonicalAsset")
            .field("id", &self.id)
            .field("encoding", &self.encoding)
            .field("byte_length", &self.bytes.len())
            .field("pcm_shape", &self.pcm_shape)
            .finish_non_exhaustive()
    }
}

impl CanonicalAsset {
    /// Transfer verified bytes into immutable ownership without copying payload.
    /// Like from_bytes, this ordinary constructor admits no resource budget.
    /// Bounded recording callers reserve the shared header before using it.
    pub fn into_lease(self) -> CanonicalAssetLease {
        CanonicalAssetLease(Arc::new(self))
    }
    /// Validate already-owned memory. External read limits must be applied
    /// before that memory is allocated; this is not a bounded archive reader.
    pub fn from_bytes(encoding: AssetEncoding, bytes: Box<[u8]>) -> Result<Self, AssetError> {
        let pcm_shape = match encoding {
            AssetEncoding::PcmF32LeV1 => Some(validate_pcm(&bytes)?),
            AssetEncoding::SourceBytesV1 => None,
        };
        Ok(Self {
            id: AssetId::of(&bytes),
            encoding,
            bytes,
            pcm_shape,
        })
    }

    pub fn from_claimed_bytes(
        id: AssetId,
        encoding: AssetEncoding,
        bytes: Box<[u8]>,
    ) -> Result<Self, AssetError> {
        let asset = Self::from_bytes(encoding, bytes)?;
        if asset.id != id {
            return Err(AssetError::DigestMismatch(id));
        }
        Ok(asset)
    }

    /// Canonicalize frame-major interleaved PCM off-thread (L0,R0,L1,R1 for
    /// stereo), retaining every finite bit including signed zero. The caller
    /// supplies that layout; a count alone cannot distinguish planar input.
    /// Shape, interleaved sample count and length must agree.
    pub fn from_pcm(shape: PcmShape, samples: &[f32]) -> Result<Self, AssetError> {
        Self::encode_pcm(shape, samples, false)
    }
    /// Bounded cold conversion into a canonical lease. The caller must reserve
    /// the quoted construction grant before calling; this records no native
    /// source, revision or capture authority.
    pub fn pcm_lease_bounded(
        shape: PcmShape,
        samples: &[f32],
        limit: crate::snapshot_storage::SnapshotStorageBytes,
    ) -> Result<CanonicalAssetLease, AssetError> {
        let quote = CanonicalPcmStorageQuote::for_shape(shape)?;
        if quote.construction_bytes() > limit {
            return Err(AssetError::StorageBudget {
                required: quote.construction_bytes(),
                available: limit,
            });
        }
        Ok(Self::encode_pcm(shape, samples, true)?.into_lease())
    }
    fn encode_pcm(shape: PcmShape, samples: &[f32], bounded: bool) -> Result<Self, AssetError> {
        let expected = shape.byte_length()?;
        let actual = u64::try_from(samples.len())
            .ok()
            .and_then(|count| count.checked_mul(4))
            .and_then(|payload| payload.checked_add(24))
            .ok_or(AssetError::LengthOverflow)?;
        if expected != actual {
            return Err(AssetError::LengthMismatch { expected, actual });
        }
        for (index, sample) in samples.iter().enumerate() {
            if !sample.is_finite() {
                return Err(AssetError::NonFinitePcm { index });
            }
        }
        let length = usize::try_from(expected).map_err(|_| AssetError::LengthOverflow)?;
        let mut bytes = Vec::new();
        bytes.try_reserve_exact(length)?;
        if bounded && bytes.capacity() > length {
            return Err(AssetError::StorageCapacity);
        }
        bytes.extend_from_slice(b"PTYPCM2\0");
        bytes.extend_from_slice(&shape.rate.as_device_rate().as_u32().to_le_bytes());
        bytes.extend_from_slice(&shape.channels.as_u32().to_le_bytes());
        bytes.extend_from_slice(&shape.frames.as_u64().to_le_bytes());
        for sample in samples {
            bytes.extend_from_slice(&sample.to_le_bytes());
        }
        Self::from_bytes(AssetEncoding::PcmF32LeV1, bytes.into_boxed_slice())
    }

    pub const fn id(&self) -> AssetId {
        self.id
    }
    pub const fn encoding(&self) -> AssetEncoding {
        self.encoding
    }
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
    pub fn payload_bytes(&self) -> Result<AssetPayloadBytes, AssetError> {
        u64::try_from(self.bytes.len())
            .map(AssetPayloadBytes)
            .map_err(|_| AssetError::LengthOverflow)
    }
    pub const fn pcm_shape(&self) -> Option<PcmShape> {
        self.pcm_shape
    }
}

pub(crate) fn pcm_header_shape(bytes: &[u8]) -> Result<PcmShape, AssetError> {
    let header = bytes.get(..24).ok_or(AssetError::InvalidHeader)?;
    if header.get(..8) != Some(b"PTYPCM2\0") {
        return Err(AssetError::InvalidHeader);
    }
    let rate = u32::from_le_bytes(
        header
            .get(8..12)
            .and_then(|b| b.try_into().ok())
            .ok_or(AssetError::InvalidHeader)?,
    );
    let channels = u32::from_le_bytes(
        header
            .get(12..16)
            .and_then(|b| b.try_into().ok())
            .ok_or(AssetError::InvalidHeader)?,
    );
    let frames = u64::from_le_bytes(
        header
            .get(16..24)
            .and_then(|b| b.try_into().ok())
            .ok_or(AssetError::InvalidHeader)?,
    );
    Ok(PcmShape::new(
        SourceSampleRate::try_from(
            DeviceSampleRate::new(rate).map_err(|_| AssetError::EmptyShape)?,
        )?,
        SourceChannelCount::try_from(channels)?,
        SourceFrameCount::try_from(frames)?,
    ))
}

fn validate_pcm(bytes: &[u8]) -> Result<PcmShape, AssetError> {
    let shape = pcm_header_shape(bytes)?;
    let expected = shape.byte_length()?;
    let actual = u64::try_from(bytes.len()).map_err(|_| AssetError::LengthOverflow)?;
    if actual != expected {
        return Err(AssetError::LengthMismatch { expected, actual });
    }
    // Exact length is 24 + a multiple of four; no trailing bytes can be ignored.
    let payload = bytes.get(24..).ok_or(AssetError::InvalidHeader)?;
    for (index, chunk) in payload.as_chunks::<4>().0.iter().enumerate() {
        if !f32::from_le_bytes(*chunk).is_finite() {
            return Err(AssetError::NonFinitePcm { index });
        }
    }
    Ok(shape)
}

/// Snapshot/lease store for canonical bytes. This is external to the document;
/// immutable Arc leases can outlive removal from a newer store snapshot.
#[derive(Clone, Default)]
#[must_use]
pub struct CanonicalAssets {
    assets: Vec<(AssetId, Arc<CanonicalAsset>)>,
}

impl fmt::Debug for CanonicalAssets {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("CanonicalAssets")
            .field("asset_count", &self.assets.len())
            .finish_non_exhaustive()
    }
}

/// Immutable single-asset lease, separate from a complete store snapshot.
#[derive(Debug, Clone)]
#[must_use]
pub struct CanonicalAssetLease(Arc<CanonicalAsset>);

impl CanonicalAssetLease {
    pub fn asset(&self) -> &CanonicalAsset {
        &self.0
    }
}
impl PartialEq for CanonicalAssetLease {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
            || (self.0.id == other.0.id
                && self.0.encoding == other.0.encoding
                && self.0.bytes == other.0.bytes)
    }
}
impl Eq for CanonicalAssetLease {}

impl CanonicalAssets {
    pub(crate) fn entry_count(&self) -> usize {
        self.assets.len()
    }
    pub(crate) fn contains(&self, id: AssetId) -> bool {
        self.find(id).is_some()
    }

    /// Only the private store and opaque strong leases can own these Arcs. No
    /// Weak asset capability is exposed: count one cannot gain an external clone.
    pub(crate) fn exclusive_payload_bytes(
        &self,
        id: AssetId,
    ) -> Result<Option<AssetPayloadBytes>, AssetError> {
        let asset = self.find(id).ok_or(AssetError::Missing(id))?;
        if Arc::strong_count(asset) != 1 || Arc::weak_count(asset) != 0 {
            return Ok(None);
        }
        Ok(Some(asset.payload_bytes()?))
    }

    /// Private cold collection cut. Selection is internal and cannot bypass the
    /// exclusivity check; it runs only for objects still exclusively held here.
    pub(crate) fn release_exclusive_where(&mut self, mut selected: impl FnMut(AssetId) -> bool) {
        self.assets
            .retain_mut(|(id, asset)| Arc::get_mut(asset).is_none() || !selected(*id));
    }

    fn find(&self, id: AssetId) -> Option<&Arc<CanonicalAsset>> {
        self.assets
            .binary_search_by_key(&id, |(key, _)| *key)
            .ok()
            .and_then(|index| self.assets.get(index).map(|(_, asset)| asset))
    }
    fn insert_shared(&mut self, id: AssetId, asset: Arc<CanonicalAsset>) {
        match self.assets.binary_search_by_key(&id, |(key, _)| *key) {
            Ok(index) => self.assets[index].1 = asset,
            Err(index) => self.assets.insert(index, (id, asset)),
        }
    }
    /// Stage complete asset admission on a new snapshot. A failed item drops
    /// the candidate and leaves this store unchanged. Application must publish
    /// this together with its document/allocation candidate under its revision.
    #[must_use = "publish the admitted snapshot together with its validated document candidate"]
    pub fn admit_batch(
        &self,
        assets: impl IntoIterator<Item = CanonicalAsset>,
    ) -> Result<Self, AssetError> {
        let mut candidate = self.clone();
        for asset in assets {
            let _inserted_id = candidate.insert(asset)?;
        }
        Ok(candidate)
    }

    /// Verify before insertion. Failure leaves the previous store unchanged.
    /// Equal digest entries still compare bytes; hashes never prove equality.
    pub fn insert(&mut self, asset: CanonicalAsset) -> Result<AssetId, AssetError> {
        let id = asset.id;
        if let Some(existing) = self.find(id) {
            if existing.bytes != asset.bytes {
                return Err(AssetError::DigestCollision(id));
            }
            if existing.encoding != asset.encoding {
                return Err(AssetError::EncodingMismatch {
                    id,
                    expected: existing.encoding,
                    actual: asset.encoding,
                });
            }
            return Ok(id);
        }
        self.insert_shared(id, Arc::new(asset));
        Ok(id)
    }

    /// Stage one verified immutable lease without copying its canonical bytes.
    /// A lease is ownership, never a storage reservation or source authority.
    pub fn insert_lease(&mut self, lease: CanonicalAssetLease) -> Result<AssetId, AssetError> {
        let asset = lease.0;
        let id = asset.id;
        if let Some(existing) = self.find(id) {
            if Arc::ptr_eq(existing, &asset) {
                return Ok(id);
            }
            if existing.bytes != asset.bytes {
                return Err(AssetError::DigestCollision(id));
            }
            if existing.encoding != asset.encoding {
                return Err(AssetError::EncodingMismatch {
                    id,
                    expected: existing.encoding,
                    actual: asset.encoding,
                });
            }
            return Ok(id);
        }
        self.insert_shared(id, asset);
        Ok(id)
    }

    pub fn get(&self, id: AssetId, expected: AssetEncoding) -> Result<&CanonicalAsset, AssetError> {
        let asset = self.find(id).ok_or(AssetError::Missing(id))?;
        if asset.encoding != expected {
            return Err(AssetError::EncodingMismatch {
                id,
                expected,
                actual: asset.encoding,
            });
        }
        Ok(asset)
    }

    pub fn lease(
        &self,
        id: AssetId,
        expected: AssetEncoding,
    ) -> Result<CanonicalAssetLease, AssetError> {
        let asset = self.find(id).ok_or(AssetError::Missing(id))?;
        if asset.encoding != expected {
            return Err(AssetError::EncodingMismatch {
                id,
                expected,
                actual: asset.encoding,
            });
        }
        Ok(CanonicalAssetLease(Arc::clone(asset)))
    }

    /// Application capture of exactly the referenced canonical payload leases.
    pub(crate) fn referenced_snapshot(
        &self,
        references: impl IntoIterator<Item = (AssetId, AssetEncoding)>,
    ) -> Result<Self, AssetError> {
        let mut selected = Self::default();
        for (id, expected) in references {
            let asset = self.find(id).ok_or(AssetError::Missing(id))?;
            if asset.encoding != expected {
                return Err(AssetError::EncodingMismatch {
                    id,
                    expected,
                    actual: asset.encoding,
                });
            }
            // Repeated references select the same immutable Arc by construction.
            selected.insert_shared(id, Arc::clone(asset));
        }
        Ok(selected)
    }

    /// Keep admitted collision evidence until explicit exclusive orphan collection,
    /// including no-longer-referenced bytes. Reimport after collection is fresh admission.
    pub(crate) fn retain_admitted(&self, incoming: &Self) -> Result<Self, AssetError> {
        let mut candidate = self.clone();
        for (id, asset) in &incoming.assets {
            if let Some(existing) = candidate.find(*id) {
                // Shared immutable payloads already prove exact bytes/encoding;
                // independently admitted objects must still compare both.
                if Arc::ptr_eq(existing, asset) {
                    continue;
                }
                if existing.bytes != asset.bytes {
                    return Err(AssetError::DigestCollision(*id));
                }
                if existing.encoding != asset.encoding {
                    return Err(AssetError::EncodingMismatch {
                        id: *id,
                        expected: existing.encoding,
                        actual: asset.encoding,
                    });
                }
            } else {
                candidate.insert_shared(*id, Arc::clone(asset));
            }
        }
        Ok(candidate)
    }

    pub fn iter(&self) -> impl Iterator<Item = &CanonicalAsset> {
        self.assets.iter().map(|(_, asset)| asset.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn partial_collection_preserves_collision_and_encoding_checks_for_pinned_entries() {
        let mut assets = CanonicalAssets::default();
        let original = CanonicalAsset::from_pcm(
            PcmShape::new(
                SourceSampleRate::try_from(DeviceSampleRate::CD_QUALITY).unwrap(),
                SourceChannelCount::try_from(1).unwrap(),
                SourceFrameCount::try_from(1).unwrap(),
            ),
            &[0.25],
        )
        .unwrap();
        let id = original.id();
        let same_bytes_other_encoding = CanonicalAsset::from_bytes(
            AssetEncoding::SourceBytesV1,
            original.bytes().to_vec().into_boxed_slice(),
        )
        .unwrap();
        assert_eq!(same_bytes_other_encoding.id(), id);
        assert_eq!(assets.insert(original).unwrap(), id);
        let unrelated = assets
            .insert(
                CanonicalAsset::from_bytes(
                    AssetEncoding::SourceBytesV1,
                    b"orphan".to_vec().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let pin = assets.lease(id, AssetEncoding::PcmF32LeV1).unwrap();
        assets.release_exclusive_where(|_| true);
        assert!(!assets.contains(unrelated));
        assert!(assets.contains(id));
        assert!(
            matches!(assets.insert(same_bytes_other_encoding), Err(AssetError::EncodingMismatch { id: found, .. }) if found == id)
        );
        let incoming_encoding = CanonicalAssets::default()
            .admit_batch([CanonicalAsset::from_bytes(
                AssetEncoding::SourceBytesV1,
                pin.asset().bytes().to_vec().into_boxed_slice(),
            )
            .unwrap()])
            .unwrap();
        assert!(matches!(assets.retain_admitted(&incoming_encoding),
            Err(AssetError::EncodingMismatch { id: found, .. }) if found == id));
        let make_collision = || {
            let mut asset = CanonicalAsset::from_bytes(
                AssetEncoding::SourceBytesV1,
                b"different".to_vec().into_boxed_slice(),
            )
            .unwrap();
            asset.id = id;
            asset
        };
        let incoming_collision = CanonicalAssets::default()
            .admit_batch([make_collision()])
            .unwrap();
        assert!(matches!(assets.retain_admitted(&incoming_collision),
            Err(AssetError::DigestCollision(found)) if found == id));
        let mut same_lease = CanonicalAssets::default();
        assert_eq!(same_lease.insert_lease(pin.clone()).unwrap(), id);
        let same = assets.retain_admitted(&same_lease).unwrap();
        assert_eq!(
            same.get(id, AssetEncoding::PcmF32LeV1)
                .unwrap()
                .bytes()
                .as_ptr(),
            pin.asset().bytes().as_ptr()
        );
        // Private fault control stands in for unequal bytes with an equal digest.
        let mut collision = CanonicalAsset::from_bytes(
            AssetEncoding::SourceBytesV1,
            b"different".to_vec().into_boxed_slice(),
        )
        .unwrap();
        collision.id = id;
        assert!(
            matches!(assets.insert(collision), Err(AssetError::DigestCollision(found)) if found == id)
        );
        assert_eq!(
            assets.get(id, AssetEncoding::PcmF32LeV1).unwrap().bytes(),
            pin.asset().bytes()
        );
    }
    #[test]
    fn collection_requires_unique_strong_and_weak_ownership_at_the_removal_site() {
        let mut assets = CanonicalAssets::default();
        let id = assets
            .insert(
                CanonicalAsset::from_bytes(
                    AssetEncoding::SourceBytesV1,
                    b"exclusive".to_vec().into_boxed_slice(),
                )
                .unwrap(),
            )
            .unwrap();
        let weak = Arc::downgrade(assets.find(id).unwrap());
        assert!(assets.exclusive_payload_bytes(id).unwrap().is_none());
        let mut selected = false;
        assets.release_exclusive_where(|_| {
            selected = true;
            true
        });
        assert!(!selected);
        assert!(assets.contains(id));
        drop(weak);
        assets.release_exclusive_where(|_| {
            selected = true;
            true
        });
        assert!(selected);
        assert!(!assets.contains(id));
    }

    #[test]
    fn lease_insertion_preserves_existing_ownership_on_collision_or_encoding_mismatch() {
        let original = CanonicalAsset::from_bytes(
            AssetEncoding::SourceBytesV1,
            b"original".to_vec().into_boxed_slice(),
        )
        .unwrap()
        .into_lease();
        let mut store = CanonicalAssets::default();
        let id = store.insert_lease(original.clone()).unwrap();
        for encoding_only in [false, true] {
            let forged = CanonicalAsset {
                id,
                encoding: if encoding_only {
                    AssetEncoding::PcmF32LeV1
                } else {
                    AssetEncoding::SourceBytesV1
                },
                bytes: if encoding_only {
                    b"original".to_vec()
                } else {
                    b"collision".to_vec()
                }
                .into_boxed_slice(),
                pcm_shape: None,
            };
            let result = store.insert_lease(forged.into_lease());
            if encoding_only {
                assert!(matches!(result, Err(AssetError::EncodingMismatch { .. })));
            } else {
                assert!(matches!(result, Err(AssetError::DigestCollision(found)) if found==id));
            }
            assert!(std::ptr::eq(
                store.get(id, AssetEncoding::SourceBytesV1).unwrap(),
                original.asset()
            ));
            assert_eq!(store.iter().count(), 1);
        }
        assert_eq!(store.insert_lease(original.clone()).unwrap(), id);
    }

    #[test]
    fn lifetime_reconciliation_keeps_collision_evidence_after_reference_removal() {
        let mut initial = CanonicalAssets::default();
        let original = CanonicalAsset::from_bytes(
            AssetEncoding::SourceBytesV1,
            b"original".to_vec().into_boxed_slice(),
        )
        .unwrap();
        let id = initial.insert(original).unwrap();
        let current = initial.referenced_snapshot([]).unwrap();
        assert_eq!(current.iter().count(), 0);
        let lifetime = initial.retain_admitted(&current).unwrap();
        let collision = CanonicalAsset {
            id,
            encoding: AssetEncoding::SourceBytesV1,
            bytes: b"collision".to_vec().into_boxed_slice(),
            pcm_shape: None,
        };
        let incoming = CanonicalAssets {
            assets: vec![(id, Arc::new(collision))],
        };
        assert!(
            matches!(lifetime.retain_admitted(&incoming),Err(AssetError::DigestCollision(found)) if found==id)
        );
        assert_eq!(
            lifetime
                .get(id, AssetEncoding::SourceBytesV1)
                .unwrap()
                .bytes(),
            b"original"
        );
    }

    #[test]
    fn simulated_digest_collision_cannot_replace_existing_bytes() {
        let mut store = CanonicalAssets::default();
        let original = CanonicalAsset::from_bytes(
            AssetEncoding::SourceBytesV1,
            b"original".to_vec().into_boxed_slice(),
        )
        .unwrap();
        let id = store.insert(original).unwrap();
        // Private fixture models a colliding digest result, without exposing a
        // production bypass around canonical byte/hash validation.
        let collision = CanonicalAsset {
            id,
            encoding: AssetEncoding::SourceBytesV1,
            bytes: b"collision".to_vec().into_boxed_slice(),
            pcm_shape: None,
        };
        assert!(
            matches!(store.insert(collision), Err(AssetError::DigestCollision(found)) if found == id)
        );
        assert_eq!(
            store.get(id, AssetEncoding::SourceBytesV1).unwrap().bytes(),
            b"original"
        );
        assert_eq!(store.iter().count(), 1);
    }
}
