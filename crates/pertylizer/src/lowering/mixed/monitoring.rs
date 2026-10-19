//! One real master-tap consumer over the shared owning observation lane.
use super::*;
use crate::lowering::{
    live::observation::SongObservationControl,
    observation::{ObservationAudio, ObservationBuffer, ObservationRequest, ObservationRequestId},
};
use synth_engine_v2::{
    observe::{ObservationRead, SubscriptionId},
    quantities::{Amplitude, ChannelLayout, PreparedBytes},
};

const OBSERVATION_BYTES: PreparedBytes = super::super::live::observation::OWNER_BYTES;

/// Last labelled diagnostic read. Samples precede fade gain; this is not device output.
#[derive(Clone, Copy, Debug, PartialEq)]
#[must_use]
pub struct MixedMonitorRead {
    pub observation: ObservationRead,
    pub peak: Amplitude,
}

pub(super) struct MixedMonitoring {
    pub(super) control: SongObservationControl,
    handle: Option<SubscriptionId>,
    pending: Option<ObservationRequestId>,
    buffer: Option<ObservationBuffer>,
    last: Option<MixedMonitorRead>,
    enabled: bool,
    #[cfg(test)]
    pub(super) last_read: Option<ObservationRequestId>,
    #[cfg(test)]
    pub(super) reads_paused: bool,
}
impl MixedMonitoring {
    pub(super) fn prepare(
        profile: &HostProfile,
    ) -> Result<(Self, ObservationAudio), MixedPlaybackError> {
        let (control, audio) = SongObservationControl::prepare(profile).map_err(preparation)?;
        let buffer = ObservationBuffer::prepare(
            ChannelLayout::Stereo,
            profile.capabilities().maximum_block_size(),
            OBSERVATION_BYTES,
        )
        .map_err(preparation)?;
        Ok((
            Self {
                control,
                handle: None,
                pending: None,
                buffer: Some(buffer),
                last: None,
                enabled: true,
                #[cfg(test)]
                last_read: None,
                #[cfg(test)]
                reads_paused: false,
            },
            audio,
        ))
    }

    pub(super) const fn enabled(&self) -> bool {
        self.enabled
    }
    pub(super) fn set_enabled(&mut self, enabled: bool) {
        self.enabled = enabled;
        if !enabled {
            self.last = None;
        }
    }
    pub(super) const fn last(&self) -> Option<MixedMonitorRead> {
        self.last
    }

    pub(super) fn poll(
        &mut self,
        profile: &HostProfile,
        plan: &synth_engine_v2::plan::CompiledPlan,
        editing: bool,
    ) -> Result<(), MixedPlaybackError> {
        // Test-only fault injection retains the last view while read progress stops.
        #[cfg(test)]
        if self.reads_paused {
            return Ok(());
        }
        self.control.poll();
        while let Some(reply) = self.control.take_observation_reply() {
            if self.pending != Some(reply.id) {
                return Err(preparation("foreign mixed monitoring request returned"));
            }
            self.pending = None;
            if let ObservationRequest::Read { buffer, .. } = reply.request {
                if let Ok(Some(observation)) = reply.result {
                    let count = usize::try_from(observation.frames.as_u64())
                        .ok()
                        .and_then(|frames| frames.checked_mul(2))
                        .ok_or_else(|| preparation("monitor read extent overflow"))?;
                    let samples = buffer
                        .samples()
                        .get(..count)
                        .ok_or_else(|| preparation("monitor read exceeded its returned buffer"))?;
                    let mut peak = 0.0_f32;
                    for sample in samples {
                        peak = peak.max(sample.abs());
                    }
                    #[cfg(test)]
                    {
                        self.last_read = Some(reply.id);
                    }
                    self.last = Some(MixedMonitorRead {
                        observation,
                        peak: Amplitude::new(peak).map_err(preparation)?,
                    });
                    if observation.ended {
                        self.handle = None;
                    }
                }
                self.buffer = Some(buffer);
            }
            if let Err(error) = reply.result {
                self.handle = None;
                return Err(preparation(error));
            }
        }
        if !self.enabled {
            self.last = None;
        }
        if self.pending.is_some() {
            return Ok(());
        }
        if !self.enabled {
            if self.handle.is_some() && !editing {
                let request = self
                    .control
                    .remove_observations(false)
                    .map_err(preparation)?;
                self.pending = Some(request);
                self.handle = None;
            }
            return Ok(());
        }
        if self.handle.is_none() {
            if editing {
                return Ok(());
            }
            let tap = plan
                .resolve_tap(
                    super::super::identity::MASTER_METER,
                    synth_engine_v2::ir::PortId::FIRST,
                )
                .ok_or_else(|| preparation("mixed master tap is unavailable"))?;
            let (request, handles) = self
                .control
                .subscribe_observations(profile, &[tap], plan, false)
                .map_err(preparation)?;
            self.handle = handles.first().copied();
            self.pending = Some(request);
        } else if let Some(handle) = self.handle
            && let Some(buffer) = self.buffer.take()
        {
            match self.control.read_observations(handle, buffer) {
                Ok(request) => self.pending = Some(request),
                Err((request, error)) => {
                    if let ObservationRequest::Read { buffer, .. } = request {
                        self.buffer = Some(buffer);
                    }
                    return Err(preparation(error));
                }
            }
        }
        Ok(())
    }
}
