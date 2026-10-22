//! Supplemental common-owner admission; the sound profile retains its own grants.
use super::*;
use synth_engine_v2::quantities::PreparedBytes;

pub(super) const SOFTWARE_KEYS: usize = 16;
pub(super) const RAW_TRACKED: u32 = 256;
pub(super) const RAW_HELD: u32 = 64;
pub(super) const RECORDING_BYTES: PreparedBytes = PreparedBytes::measured(8 * 1024 * 1024);
pub(super) const SUPPLEMENT_LIMIT: PreparedBytes = PreparedBytes::measured(40 * 1024 * 1024);
/// One continuation packet's metadata grant; it excludes the successor renderer.
pub(super) const CONTINUATION_BYTES: PreparedBytes = PreparedBytes::measured(4 * 1024 * 1024);
pub(super) const CONTINUATION_RECORDS: synth_engine_v2::quantities::RecordCount =
    synth_engine_v2::quantities::RecordCount::measured(16_384);

#[cfg(test)]
thread_local! {
    static TEST_CONTINUATION_BYTES: std::cell::Cell<Option<PreparedBytes>> = const { std::cell::Cell::new(None) };
}

pub(super) fn continuation_allowance() -> PreparedBytes {
    #[cfg(test)]
    if let Some(bytes) = TEST_CONTINUATION_BYTES.with(std::cell::Cell::get) {
        return bytes;
    }
    CONTINUATION_BYTES
}

#[cfg(test)]
pub(crate) fn with_test_continuation_allowance<R>(
    bytes: PreparedBytes,
    run: impl FnOnce() -> R,
) -> R {
    struct Restore(Option<PreparedBytes>);
    impl Drop for Restore {
        fn drop(&mut self) {
            TEST_CONTINUATION_BYTES.with(|cell| cell.set(self.0));
        }
    }
    let _restore = Restore(TEST_CONTINUATION_BYTES.with(|cell| cell.replace(Some(bytes))));
    run()
}

/// Places in each source transfer ring: the profile's ingress capacity plus one.
pub(super) fn transfer_depth(profile: &HostProfile) -> Option<usize> {
    profile
        .limits()
        .events()
        .queues()
        .performance_ingress_capacity()
        .as_usize()?
        .checked_add(1)
}

#[must_use]
pub(super) struct CaptureMonitorAdmission {
    reserved: PreparedBytes,
}
impl CaptureMonitorAdmission {
    pub(super) fn prepare() -> Result<Self, MixedPlaybackError> {
        Self::admit(SUPPLEMENT_LIMIT)
    }
    fn admit(available: PreparedBytes) -> Result<Self, MixedPlaybackError> {
        let source_keys = SOFTWARE_KEYS
            .checked_mul(2)
            .and_then(|keys| u32::try_from(keys).ok())
            .and_then(|keys| keys.checked_add(RAW_HELD))
            .ok_or_else(|| preparation("raw source reservation overflow"))?;
        if source_keys > RAW_TRACKED {
            return Err(preparation(
                "raw tracker cannot cover both sources and the take reserve",
            ));
        }
        let transport = super::super::observation::ObservationControl::prepared_transport_bytes()
            .ok_or_else(|| preparation("observation transport layout overflow"))?;
        let descriptors = size_of::<MixedPlayback>()
            .checked_add(size_of::<MixedSongAudio>())
            .and_then(|bytes| {
                bytes.checked_add(
                    super::super::observation::CREDITS
                        .checked_mul(size_of::<super::super::observation::ObservationReply>())?,
                )
            })
            .and_then(|bytes| u64::try_from(bytes).ok())
            .and_then(|bytes| bytes.checked_add(transport.get()))
            .ok_or_else(|| preparation("capture/monitor descriptor layout overflow"))?;
        if descriptors > 1024 * 1024 {
            return Err(preparation(
                "capture/monitor fixed descriptor grant exceeded",
            ));
        }
        let owner = super::super::live::observation::OWNER_BYTES.get();
        // Active store plus both owning request/reply credits. Mirrors are the old
        // configuration, prepared successor, and packet handoff. A subscription change
        // and a plan handoff never prepare mirrors concurrently. The master reader owns
        // one additional buffer, including when it is outside the queue.
        let lane_owners = u64::try_from(super::super::observation::CREDITS)
            .ok()
            .and_then(|credits| credits.checked_add(1))
            .ok_or_else(|| preparation("observation credit count overflow"))?;
        let reserved = owner
            .checked_mul(lane_owners)
            .and_then(|bytes| bytes.checked_add(owner.checked_mul(3)?))
            .and_then(|bytes| bytes.checked_add(owner))
            .and_then(|bytes| bytes.checked_add(RECORDING_BYTES.get()))
            // Fixed descriptors and the two tiny envelope rings are below one MiB;
            // allocator bookkeeping and the separately admitted sound owners are excluded.
            .and_then(|bytes| bytes.checked_add(1024 * 1024))
            .ok_or_else(|| preparation("capture/monitor supplemental grant overflow"))?;
        if reserved > available.get() {
            return Err(preparation("capture/monitor supplemental grant exceeded"));
        }
        Ok(Self {
            reserved: PreparedBytes::measured(reserved),
        })
    }
    pub(super) const fn reserved(&self) -> PreparedBytes {
        self.reserved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn supplemental_admission_rejects_an_insufficient_shared_grant() {
        let required = CaptureMonitorAdmission::prepare().unwrap().reserved();
        assert!(
            CaptureMonitorAdmission::admit(PreparedBytes::measured(required.get() - 1)).is_err()
        );
        assert_eq!(
            CaptureMonitorAdmission::admit(required).unwrap().reserved(),
            required
        );
    }
}
