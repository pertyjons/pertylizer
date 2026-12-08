//! Pure storage prices for the existing canonical PCM encoding.
use super::{AssetError, CanonicalAsset, PcmShape};
use crate::snapshot_storage::{SnapshotStorageBytes, arc_body, bytes};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct CanonicalPcmStorageQuote {
    retained: SnapshotStorageBytes,
    construction: SnapshotStorageBytes,
}
impl CanonicalPcmStorageQuote {
    pub fn for_shape(shape: PcmShape) -> Result<Self, AssetError> {
        let length =
            usize::try_from(shape.byte_length()?).map_err(|_| AssetError::LengthOverflow)?;
        let encoded = bytes::<u8>(length).map_err(|_| AssetError::LengthOverflow)?;
        let retained = arc_body::<CanonicalAsset>()
            .and_then(|body| body.add(encoded))
            .map_err(|_| AssetError::LengthOverflow)?;
        // One conservative extra encoded population covers transient ownership
        // while turning the Vec into boxed bytes. Allocator metadata is excluded.
        let construction = retained
            .add(encoded)
            .map_err(|_| AssetError::LengthOverflow)?;
        Ok(Self {
            retained,
            construction,
        })
    }
    /// Full independently priced Arc body and exact encoded bytes, no wrapper.
    pub const fn retained_bytes(self) -> SnapshotStorageBytes {
        self.retained
    }
    pub const fn construction_bytes(self) -> SnapshotStorageBytes {
        self.construction
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::{SourceChannelCount, SourceFrameCount, SourceSampleRate};
    use synth_core_v2::DeviceSampleRate;

    #[test]
    fn exact_quote_covers_actual_lease_and_short_grant_refuses_without_allocating() {
        for channels in [1, 2] {
            for frames in [1, 63, 64, 65, 400] {
                let shape = PcmShape::new(
                    SourceSampleRate::try_from(DeviceSampleRate::new(48_000).unwrap()).unwrap(),
                    SourceChannelCount::try_from(channels).unwrap(),
                    SourceFrameCount::try_from(frames).unwrap(),
                );
                let original = (0..frames * u64::from(channels))
                    .map(|index| if index % 2 == 0 { -0.0 } else { 0.25 })
                    .collect::<Vec<_>>();
                let quote = CanonicalPcmStorageQuote::for_shape(shape).unwrap();
                let short = SnapshotStorageBytes::new(quote.construction_bytes().as_u64() - 1);
                let measured = allocation_counter::measure(|| {
                    assert!(matches!(
                        CanonicalAsset::pcm_lease_bounded(shape, &original, short),
                        Err(AssetError::StorageBudget { .. })
                    ));
                });
                assert_eq!(measured.count_total, 0);
                let mut result = None;
                let measured = allocation_counter::measure(|| {
                    result = Some(
                        CanonicalAsset::pcm_lease_bounded(
                            shape,
                            &original,
                            quote.construction_bytes(),
                        )
                        .unwrap(),
                    )
                });
                assert!(measured.bytes_total <= quote.construction_bytes().as_u64());
                assert_eq!(
                    measured.bytes_current,
                    i64::try_from(quote.retained_bytes().as_u64()).unwrap()
                );
                let result = result.unwrap();
                assert_eq!(
                    result.asset().bytes(),
                    CanonicalAsset::from_pcm(shape, &original).unwrap().bytes()
                );
            }
        }
    }
}
