//! Cold, process-local accounting of the returned source and audio owners.
use super::*;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[must_use]
pub struct MixedRetirement {
    physical_keys: HeldNoteCount,
    pending_packets: MixedTransferPlaces,
    open_handles: MixedTransferPlaces,
    refused_keys: MixedTransferPlaces,
    pedal_scopes: MixedTransferPlaces,
}
impl MixedRetirement {
    pub const fn physical_keys(self) -> HeldNoteCount {
        self.physical_keys
    }
    pub const fn pending_packets(self) -> MixedTransferPlaces {
        self.pending_packets
    }
    pub const fn open_handles(self) -> MixedTransferPlaces {
        self.open_handles
    }
    pub const fn refused_keys(self) -> MixedTransferPlaces {
        self.refused_keys
    }
    pub const fn pedal_scopes(self) -> MixedTransferPlaces {
        self.pedal_scopes
    }

    pub(super) fn account(
        teardown: &synth_engine_v2::stream::MixedBridgeTeardown,
        physical: &[MixedSourcePacketId],
    ) -> Result<Self, MixedPlaybackError> {
        if let Some(fault) = teardown.fault() {
            return Err(preparation(fault));
        }
        if teardown.transfer().custody() != synth_engine_v2::stream::MixedTransferCustody::Complete
        {
            return Err(preparation(
                "retirement has lost or unknown command custody",
            ));
        }
        for onset in physical {
            let found = teardown.held().iter().any(|(packet, _)| packet == onset)
                || teardown
                    .open()
                    .iter()
                    .any(|(packet, _)| packet.as_ref() == Some(onset))
                || teardown
                    .tombstones()
                    .iter()
                    .any(|(packet, _)| packet == onset);
            if !found {
                return Err(preparation(
                    "a physical software key has no teardown custody record",
                ));
            }
        }
        Ok(Self {
            physical_keys: HeldNoteCount::measured(
                u32::try_from(physical.len()).map_err(preparation)?,
            ),
            pending_packets: MixedTransferPlaces::new(teardown.held().len()),
            open_handles: MixedTransferPlaces::new(teardown.open().len()),
            refused_keys: MixedTransferPlaces::new(teardown.tombstones().len()),
            pedal_scopes: MixedTransferPlaces::new(teardown.pedals().len()),
        })
    }
}

/// Closed software session. Retained raw payload survives success and failure alike.
#[must_use]
pub struct MixedSessionResult {
    pub(super) pcm: Option<MixedPcmCapture>,
    pub(super) recording: MixedRecording,
    pub(super) observers: Result<crate::lowering::observation::ObservationRetired, String>,
    pub(super) retirement: Result<MixedRetirement, String>,
}
impl MixedSessionResult {
    #[cfg(target_os = "linux")]
    pub(crate) fn pcm_mut(&mut self) -> Option<&mut MixedPcmCapture> {
        self.pcm.as_mut()
    }
    pub fn pcm(&self) -> Option<&MixedPcmCapture> {
        self.pcm.as_ref()
    }
    pub(crate) fn poll_pcm(&mut self) {
        if let Some(pcm) = &mut self.pcm {
            pcm.poll();
        }
    }
    pub(crate) fn can_dispose(&self) -> bool {
        self.pcm.as_ref().is_none_or(MixedPcmCapture::can_dispose)
    }
    pub fn complete_pcm(
        &mut self,
        token: StoppedMixedPcmInput,
    ) -> Result<(), StoppedMixedPcmInput> {
        let Some(pcm) = &mut self.pcm else {
            return Err(token);
        };
        pcm.complete(token)
    }
    pub const fn recording(&self) -> &MixedRecording {
        &self.recording
    }
    pub fn retirement(&self) -> Result<MixedRetirement, &str> {
        self.retirement.as_ref().copied().map_err(String::as_str)
    }
    pub fn observations(&self) -> Result<&crate::lowering::observation::ObservationRetired, &str> {
        self.observers.as_ref().map_err(String::as_str)
    }
}
