//! Device-free, single-key preview of one captured instrument. Cold host only.
use super::{offline_export, preparation};
use crate::owned_patch::{
    GraphRoute, MixPolicy, NodeDefinition, VoiceOwnership, compile_route, sources,
};
use synth_core_v2::{DeviceSampleRate, MidiNote, Semitones};
use synth_engine_v2::{
    host::{
        ConnectionGeneration, EndpointId,
        input::{InputCapacity, InputLimits, SimulatedNoteInput},
        live::{AuditionId, AuditionOutcome, LiveInputStream, UpdateVersion},
    },
    ir::parameters,
    plan::ParameterSlot,
    quantities::{
        ChannelLayout, CutoffFrequency, EventCount, ParameterValue, PreparedBytes, VoiceCount,
    },
    recording::notes::Midi1Input,
    render::AudioBlockMut,
};
use synth_project_v2::{
    authoring::{jobs::JobError, revision::ProjectSnapshot},
    identity::{InstrumentId, NodeId},
    sampling::KeyRange,
    values::Frequency,
};

const HOST_BYTES: PreparedBytes = PreparedBytes::measured(128 << 20);

/// Owns the sole live producer. The caller supplies interleaved stereo buffers.
/// Discard the preview on any rendering or admission failure.
#[must_use]
pub struct Audition {
    stream: LiveInputStream,
    source: ConnectionGeneration,
    key: MidiNote,
    range: KeyRange,
    transpose: Semitones,
    tuning: synth_engine_v2::tuning::PreparedTuning,
    rate: DeviceSampleRate,
    voices: VoiceCount,
    cutoff: Option<ParameterSlot>,
    version: Option<UpdateVersion>,
    last: Option<AuditionId>,
    onset: Option<AuditionId>,
    release: Option<AuditionId>,
    held: bool,
}

fn mapped_key(key: MidiNote, range: KeyRange, transpose: Semitones) -> Result<MidiNote, JobError> {
    if !range.holds(key) {
        return Err(preparation("Key outside instrument range"));
    }
    sources::transpose_note(key, transpose)
        .ok_or_else(|| preparation("Transposed key outside MIDI range"))
}

fn check_pitch(
    tuning: &synth_engine_v2::tuning::PreparedTuning,
    key: MidiNote,
    rate: DeviceSampleRate,
) -> Result<(), JobError> {
    if tuning.frequency_of(key).as_f32() >= rate.as_f32() / 2.0 {
        return Err(preparation("Tuned key reaches or exceeds Nyquist"));
    }
    Ok(())
}

impl Audition {
    /// Does not inspect track assignments or require patterns or placements.
    /// The optional filter is resolved against this plan before the first note.
    pub fn prepare(
        snapshot: &ProjectSnapshot,
        instrument: InstrumentId,
        key: MidiNote,
        rate: DeviceSampleRate,
        filter: Option<NodeId>,
    ) -> Result<Self, JobError> {
        let instance = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .find(|instance| instance.id == instrument)
            .ok_or_else(|| preparation(format!("Unknown instrument {}", instrument.as_u64())))?;
        let performance = &instance.performance;
        let route = GraphRoute::Audition(instance);
        let voices = route
            .voices(VoiceOwnership::Exclusive)
            .map_err(preparation)?;
        let range = performance.key_range;
        let transpose = performance.transpose.as_semitones();
        let key = mapped_key(key, range, transpose)?;
        let (_, host, limits) = offline_export::settings(rate)?;
        let graph = compile_route(
            snapshot,
            route,
            host,
            &limits,
            MixPolicy::FloatHeadroom,
            VoiceOwnership::Exclusive,
        )
        .map_err(preparation)?;
        let tuning = match graph.plan.prepared_tunings() {
            [tuning] => tuning,
            [] => {
                return Err(preparation(
                    "No tuned voice path. Connect the oscillator to the filter or amplifier and check the patch output.",
                ));
            }
            _ => {
                return Err(preparation(
                    "Multiple prepared tunings are unsupported in preview",
                ));
            }
        };
        let tuning = tuning.clone();
        check_pitch(&tuning, key, rate)?;
        let source = SimulatedNoteInput::new(
            EndpointId::new("Studio patch preview".into()).map_err(preparation)?,
            InputLimits {
                cells: InputCapacity::new(4).map_err(preparation)?,
                bytes: PreparedBytes::measured(65536),
            },
        )
        .map_err(preparation)?
        .begin()
        .map_err(preparation)?;
        let mut stream = LiveInputStream::prepare(
            graph.plan,
            host,
            graph.target,
            &[source],
            EventCount::measured(4),
            HOST_BYTES,
        )
        .map_err(preparation)?;
        let cutoff =
            if let Some(id) = filter {
                if !instance.patch.graph.nodes.iter().any(|node| {
                    node.id == id && matches!(node.definition, NodeDefinition::Filter(_))
                }) {
                    return Err(preparation("Cutoff target must be an instrument filter"));
                }
                let slot = graph
                    .authored
                    .get(&id)
                    .and_then(|node| stream.resolve_parameter(*node, parameters::FILTER_CUTOFF))
                    .ok_or_else(|| preparation("Filter cutoff unavailable in this patch"))?;
                stream
                    .prepare_parameters(&[slot], HOST_BYTES)
                    .map_err(preparation)?;
                Some(slot)
            } else {
                None
            };
        Ok(Self {
            stream,
            source,
            key,
            range,
            transpose,
            tuning,
            rate,
            voices,
            cutoff,
            version: None,
            last: None,
            onset: None,
            release: None,
            held: false,
        })
    }

    pub const fn voices(&self) -> VoiceCount {
        self.voices
    }

    fn queue(&mut self, bytes: [u8; 3]) -> Result<AuditionId, JobError> {
        let serial = self
            .last
            .map_or(0, AuditionId::serial)
            .checked_add(1)
            .ok_or(JobError::Limit("preview event identity"))?;
        let id = AuditionId::new(self.source, serial).map_err(preparation)?;
        self.stream
            .queue(
                id,
                self.stream.clock(),
                Midi1Input::from_bytes(bytes).map_err(preparation)?,
            )
            .map_err(preparation)?;
        self.last = Some(id);
        Ok(id)
    }

    /// Reuse a released instrument without cutting tails or retargeting a held key.
    pub fn press_key(&mut self, key: MidiNote) -> Result<(), JobError> {
        if !self.released() {
            return Err(preparation("Previous preview key is still active"));
        }
        let mapped = mapped_key(key, self.range, self.transpose)?;
        check_pitch(&self.tuning, mapped, self.rate)?;
        self.key = mapped;
        self.press()
    }

    pub fn press(&mut self) -> Result<(), JobError> {
        if self.held || self.onset.is_some() || self.release.is_some() {
            return Err(preparation("Previous preview key is still active"));
        }
        self.onset = Some(self.queue([0x90, self.key.as_u8(), 127])?);
        self.held = true;
        Ok(())
    }

    pub fn release(&mut self) -> Result<(), JobError> {
        if !self.held {
            return Err(preparation("No preview key held"));
        }
        self.release = Some(self.queue([0x80, self.key.as_u8(), 0])?);
        self.held = false;
        Ok(())
    }

    /// Publish at the next control quantum without recompiling the patch.
    pub fn set_cutoff(&mut self, frequency: Frequency) -> Result<UpdateVersion, JobError> {
        let slot = self
            .cutoff
            .ok_or_else(|| preparation("No preview filter selected"))?;
        let hz = frequency.as_hertz().as_f32();
        if hz >= self.rate.as_f32() / 2.0 {
            return Err(preparation("Cutoff reaches or exceeds Nyquist"));
        }
        let cutoff = CutoffFrequency::new(hz).map_err(preparation)?;
        let next = self
            .version
            .map_or(0, UpdateVersion::as_u64)
            .checked_add(1)
            .ok_or(JobError::Limit("preview cutoff version"))?;
        let version = UpdateVersion::new(next).map_err(preparation)?;
        let _superseded = self
            .stream
            .update_parameter(slot, version, ParameterValue::from_cutoff(cutoff))
            .map_err(preparation)?;
        self.version = Some(version);
        Ok(version)
    }

    pub fn applied_cutoff(&self) -> Option<UpdateVersion> {
        self.stream.applied_parameter(self.cutoff?)
    }

    /// Terminal cancellation by the sole render owner, after stopping its render loop.
    pub fn interrupt(mut self) -> Result<(), JobError> {
        self.cancel_pending()
    }

    fn cancel_pending(&mut self) -> Result<(), JobError> {
        self.stream.interrupt();
        // render drains resolved edges synchronously. Only cancellations should remain.
        let mut complete = true;
        for id in [self.onset.take(), self.release.take()]
            .into_iter()
            .flatten()
        {
            complete &= matches!(
                self.stream.take_outcome(id),
                Some(AuditionOutcome::Cancelled)
            );
        }
        if !complete {
            return Err(preparation(
                "Missing or unexpected preview cancellation receipt",
            ));
        }
        Ok(())
    }

    pub fn released(&self) -> bool {
        !self.held
            && self.onset.is_none()
            && self.release.is_none()
            && self.stream.holds() == EventCount::NONE
    }

    /// Write a two-second diagnostic clip to an unpublished, empty sink.
    /// The second half captures release. Longer tails are cut at the end.
    pub fn write_note<W: std::io::Write + std::io::Seek>(
        mut self,
        sink: W,
    ) -> Result<(), JobError> {
        if self.last.is_some() || self.stream.clock() != synth_engine_v2::time::SampleTime::ZERO {
            return Err(preparation("A preview clip needs a fresh audition"));
        }
        let mut writer = hound::WavWriter::new(
            sink,
            hound::WavSpec {
                channels: 2,
                sample_rate: self.rate.as_u32(),
                bits_per_sample: 32,
                sample_format: hound::SampleFormat::Float,
            },
        )
        .map_err(preparation)?;
        let mut block = [0.0; 512];
        // Consume the initial silent quantum before timing the held key.
        let prime = usize::try_from(synth_engine_v2::time::QUANTUM_FRAMES).map_err(preparation)?;
        self.render(&mut block[..prime * 2])?;
        let mut non_silent = false;
        for held in [true, false] {
            if held {
                self.press()?;
            } else {
                self.release()?;
            }
            let mut remaining = usize::try_from(self.rate.as_u32()).map_err(preparation)?;
            while remaining != 0 {
                let frames = remaining.min(block.len() / 2);
                let samples = &mut block[..frames * 2];
                self.render(samples)?;
                for sample in samples.iter().copied() {
                    non_silent |= sample != 0.0;
                    writer.write_sample(sample).map_err(preparation)?;
                }
                remaining -= frames;
            }
        }
        if !self.released() {
            return Err(preparation("Unresolved preview release"));
        }
        if !non_silent {
            return Err(preparation(
                "Silent preview. Check patch connections, gain and mute settings.",
            ));
        }
        writer.finalize().map_err(preparation)
    }

    /// Render at most 256 frames and settle both edges, including a fast tap.
    pub fn render(&mut self, samples: &mut [f32]) -> Result<(), JobError> {
        let frames = samples.len() / 2;
        let output =
            AudioBlockMut::new(samples, frames, ChannelLayout::Stereo).map_err(preparation)?;
        let rendered = self.stream.render(output).map_err(preparation);
        let mut failure = None;
        for pending in [&mut self.onset, &mut self.release] {
            if let Some(id) = *pending
                && let Some(result) = self.stream.take_outcome(id)
            {
                *pending = None;
                let reason = match result {
                    AuditionOutcome::Executed { .. } => continue,
                    AuditionOutcome::Refused(error) => error.to_string(),
                    AuditionOutcome::Unsupported => "unsupported input".to_owned(),
                    AuditionOutcome::UnmatchedRelease => "no matching held key".to_owned(),
                    AuditionOutcome::NotSounded => "note did not sound".to_owned(),
                    AuditionOutcome::Cancelled => "cancelled".to_owned(),
                };
                failure.get_or_insert_with(|| {
                    preparation(format!(
                        "MIDI key {}, event {}: {reason}",
                        self.key.as_u8(),
                        id.serial()
                    ))
                });
            }
        }
        rendered?;
        if let Some(error) = failure {
            return Err(error);
        }
        if samples.iter().any(|value| !value.is_finite()) {
            return Err(preparation("Non-finite preview audio"));
        }
        Ok(())
    }
}

// Audition is a cold owner. Failed sends, render errors and unwinding can
// bypass explicit retirement while an earlier edge is still outstanding.
impl Drop for Audition {
    fn drop(&mut self) {
        if (self.onset.is_some() || self.release.is_some())
            && let Err(error) = self.cancel_pending()
        {
            eprintln!("Preview cancellation failed: {error}");
        }
    }
}
