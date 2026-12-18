//! Device-free, single-key preview of one captured instrument. Cold host only.
use super::{offline_export, preparation};
use crate::owned_patch::{
    GraphProduct, GraphRoute, MixPolicy, NodeDefinition, VoiceOwnership, compile_route, sources,
};
use std::collections::BTreeMap;
use synth_core_v2::{DeviceSampleRate, MidiNote, Semitones};
use synth_engine_v2::{
    host::{
        ConnectionGeneration, EndpointId,
        input::{InputCapacity, InputLimits, SimulatedNoteInput},
        live::{AuditionId, AuditionOutcome, LiveInputStream, UpdateVersion},
    },
    ir::parameters,
    plan::{ControlRate, ParameterSlot},
    quantities::{
        ChannelLayout, CutoffFrequency, EventCount, ParameterValue, PreparedBytes, VoiceCount,
    },
    recording::notes::Midi1Input,
    render::AudioBlockMut,
};
use synth_project_v2::{
    authoring::{
        jobs::{JobError, JobStage},
        revision::ProjectSnapshot,
    },
    document::InstrumentInstance,
    identity::{InstrumentId, NodeId},
    sampling::KeyRange,
    values::Frequency,
};

const HOST_BYTES: PreparedBytes = PreparedBytes::measured(128 << 20);

/// Which filter controls to resolve before the first input.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CutoffControls {
    /// Render without a live parameter lane.
    Disabled,
    /// Play even if some or all filter controls are unavailable.
    Available,
    /// Fail preparation unless this exact filter is controllable.
    Required(NodeId),
}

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
    cutoffs: BTreeMap<NodeId, ParameterSlot>,
    unavailable: Option<String>,
    version: Option<UpdateVersion>,
    last: Option<AuditionId>,
    edges: Vec<Option<AuditionId>>,
    onset: Option<AuditionId>,
    release: Option<AuditionId>,
    held: bool,
}

fn rendering(reason: impl std::fmt::Display) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: reason.to_string(),
    }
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

fn live_cutoff(
    slot: ParameterSlot,
    rate: ControlRate,
    mut note_targets: impl Iterator<Item = ParameterSlot>,
    mut note_magnitudes: impl Iterator<Item = ParameterSlot>,
) -> bool {
    rate == ControlRate::Quantum
        && !note_targets.any(|target| target == slot)
        && !note_magnitudes.any(|target| target == slot)
}

fn resolve_cutoffs(
    instance: &InstrumentInstance,
    graph: &GraphProduct,
    controls: CutoffControls,
) -> Result<(BTreeMap<NodeId, ParameterSlot>, Option<String>), JobError> {
    let mut cutoffs = BTreeMap::new();
    let mut missing = Vec::new();
    if controls != CutoffControls::Disabled {
        for node in &instance.patch.graph.nodes {
            if !matches!(node.definition, NodeDefinition::Filter(_))
                || matches!(controls, CutoffControls::Required(id) if id != node.id)
            {
                continue;
            }
            let slot = graph
                .authored
                .get(&node.id)
                .and_then(|id| graph.plan.resolve_parameter(*id, parameters::FILTER_CUTOFF))
                .filter(|slot| {
                    let plan = &graph.plan;
                    plan.parameter_targets()
                        .get(slot.index())
                        .is_some_and(|target| {
                            live_cutoff(
                                *slot,
                                target.rate,
                                plan.note_targets().iter().map(|t| t.parameter),
                                plan.note_magnitudes().iter().map(|t| t.parameter),
                            )
                        })
                });
            if let Some(slot) = slot {
                cutoffs.insert(node.id, slot);
            } else if controls == CutoffControls::Available {
                missing.push(node.id);
            } else {
                return Err(preparation("Filter cutoff unavailable in this patch"));
            }
        }
        if matches!(controls, CutoffControls::Required(_)) && cutoffs.is_empty() {
            return Err(preparation("Cutoff target must be an instrument filter"));
        }
    }
    let unavailable = (!missing.is_empty()).then(|| {
        missing.sort_unstable();
        format!(
            "Live cutoff unavailable for filter IDs {}",
            missing
                .iter()
                .map(|id| id.as_u64().to_string())
                .collect::<Vec<_>>()
                .join(", ")
        )
    });
    Ok((cutoffs, unavailable))
}

impl Audition {
    /// Does not inspect track assignments or require patterns or placements.
    /// Each requested filter is resolved against this plan before the first note.
    pub fn prepare(
        snapshot: &ProjectSnapshot,
        instrument: InstrumentId,
        key: MidiNote,
        rate: DeviceSampleRate,
        controls: CutoffControls,
    ) -> Result<Self, JobError> {
        Self::prepare_with_control_budget(snapshot, instrument, key, rate, controls, HOST_BYTES)
    }

    fn prepare_with_control_budget(
        snapshot: &ProjectSnapshot,
        instrument: InstrumentId,
        key: MidiNote,
        rate: DeviceSampleRate,
        controls: CutoffControls,
        control_budget: PreparedBytes,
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
        let host = host
            .with_stealing_release_headroom(voices)
            .map_err(preparation)?;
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
        let (mut cutoffs, mut unavailable) = resolve_cutoffs(instance, &graph, controls)?;
        let mut stream = LiveInputStream::prepare(
            graph.plan,
            host,
            graph.target,
            &[source],
            EventCount::measured(4),
            HOST_BYTES,
        )
        .map_err(preparation)?;
        if !cutoffs.is_empty() {
            let slots = cutoffs.values().copied().collect::<Vec<_>>();
            // This atomic admission also checks the strict session share and total host bytes.
            if let Err(error) = stream.prepare_parameters(&slots, control_budget) {
                if controls != CutoffControls::Available {
                    return Err(preparation(error));
                }
                cutoffs.clear();
                unavailable = Some(format!("All live cutoffs unavailable: {error}"));
            }
        }
        Ok(Self {
            stream,
            source,
            key,
            range,
            transpose,
            tuning,
            rate,
            voices,
            cutoffs,
            unavailable,
            version: None,
            last: None,
            edges: Vec::new(),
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
        let id = AuditionId::new(self.source, serial).map_err(rendering)?;
        self.stream
            .queue(
                id,
                self.stream.clock(),
                Midi1Input::from_bytes(bytes).map_err(rendering)?,
            )
            .map_err(rendering)?;
        self.last = Some(id);
        Ok(id)
    }

    /// Reuse a released instrument without cutting tails or retargeting a held key.
    pub fn press_key(&mut self, key: MidiNote) -> Result<(), JobError> {
        if !self.released() {
            return Err(rendering("Previous preview key is still active"));
        }
        let mapped = mapped_key(key, self.range, self.transpose)?;
        check_pitch(&self.tuning, mapped, self.rate)?;
        self.key = mapped;
        self.press()
    }

    /// Cold sequencer producer. A missing velocity releases the key.
    /// The caller owns the gates and must not mix them with manual key presses.
    pub fn sequence_edge(
        &mut self,
        key: MidiNote,
        velocity: Option<synth_project_v2::notes::NoteVelocity>,
    ) -> Result<(), JobError> {
        if self.held || self.onset.is_some() || self.release.is_some() {
            return Err(rendering("Manual preview key active"));
        }
        let mapped = mapped_key(key, self.range, self.transpose)?;
        check_pitch(&self.tuning, mapped, self.rate)?;
        let bytes = if let Some(v) = velocity {
            // MIDI 1 reserves zero for note-off. Silent notes are skipped by the sequencer.
            let value = v.as_unit().as_normalized().as_f32();
            if value == 0. {
                return Err(rendering("Skip silent gates before sequencing"));
            }
            [0x90, mapped.as_u8(), (value * 127.).round().max(1.) as u8]
        } else {
            [0x80, mapped.as_u8(), 0]
        };
        let id = self.queue(bytes)?;
        self.edges.push(Some(id));
        Ok(())
    }

    pub fn press(&mut self) -> Result<(), JobError> {
        if !self.released() {
            return Err(rendering("Previous preview key is still active"));
        }
        self.onset = Some(self.queue([0x90, self.key.as_u8(), 127])?);
        self.held = true;
        Ok(())
    }

    pub fn release(&mut self) -> Result<(), JobError> {
        if !self.held {
            return Err(rendering("No preview key held"));
        }
        self.release = Some(self.queue([0x80, self.key.as_u8(), 0])?);
        self.held = false;
        Ok(())
    }

    /// Authored IDs only. Resolved slots stay private to their compiled plan.
    pub fn cutoff_nodes(&self) -> impl Iterator<Item = NodeId> + '_ {
        self.cutoffs.keys().copied()
    }

    pub fn cutoff_warning(&self) -> Option<&str> {
        self.unavailable.as_deref()
    }

    /// Publish at the next control quantum without recompiling the patch.
    pub fn set_cutoff(
        &mut self,
        node: NodeId,
        frequency: Frequency,
    ) -> Result<UpdateVersion, JobError> {
        let slot = self
            .cutoffs
            .get(&node)
            .copied()
            .ok_or_else(|| JobError::Execution {
                stage: JobStage::Rendering,
                message: format!("Live cutoff unavailable for filter {}", node.as_u64()),
            })?;
        let hz = frequency.as_hertz().as_f32();
        if hz >= self.rate.as_f32() / 2.0 {
            return Err(rendering("Cutoff reaches or exceeds Nyquist"));
        }
        let cutoff = CutoffFrequency::new(hz).map_err(rendering)?;
        let next = self
            .version
            .map_or(0, UpdateVersion::as_u64)
            .checked_add(1)
            .ok_or(JobError::Limit("preview cutoff version"))?;
        let version = UpdateVersion::new(next).map_err(rendering)?;
        let _superseded = self
            .stream
            .update_parameter(slot, version, ParameterValue::from_cutoff(cutoff))
            .map_err(rendering)?;
        self.version = Some(version);
        Ok(version)
    }

    pub fn applied_cutoff(&self, node: NodeId) -> Option<UpdateVersion> {
        self.stream.applied_parameter(*self.cutoffs.get(&node)?)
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
            .chain(self.edges.drain(..))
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
            && self.edges.is_empty()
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
            AudioBlockMut::new(samples, frames, ChannelLayout::Stereo).map_err(rendering)?;
        let rendered = self.stream.render(output).map_err(rendering);
        let mut failure = None;
        for pending in [&mut self.onset, &mut self.release]
            .into_iter()
            .chain(self.edges.iter_mut())
        {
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
                    rendering(format!(
                        "MIDI key {}, event {}: {reason}",
                        self.key.as_u8(),
                        id.serial()
                    ))
                });
            }
        }
        self.edges.retain(Option::is_some);
        rendered?;
        if let Some(error) = failure {
            return Err(error);
        }
        if samples.iter().any(|value| !value.is_finite()) {
            return Err(rendering("Non-finite preview audio"));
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

#[cfg(test)]
mod tests {
    use super::*;
    use synth_project_v2::archive::{self, ArchiveLimits, DecodedArchive};

    #[test]
    fn unavailable_control_budget_preserves_optional_notes_but_refuses_required_cutoff() {
        let source = include_bytes!(
            "../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip"
        );
        let DecodedArchive::Native {
            document, assets, ..
        } = archive::decode(&mut std::io::Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
        else {
            panic!("native project")
        };
        let mut candidate = document.into_candidate();
        candidate.instruments[0].performance.stealing_strategy =
            synth_project_v2::document::StealingStrategy::None;
        let snapshot = crate::owned_patch_cases::capture(candidate, assets);
        let instrument = snapshot.document().data().instruments[0].id;
        let key = MidiNote::new(69).unwrap();
        let rate = DeviceSampleRate::DVD_QUALITY;
        let filter = NodeId::try_from(21).unwrap();
        let required = CutoffControls::Required(filter);
        let plan = Audition::prepare(&snapshot, instrument, key, rate, required).unwrap();
        let slot = plan.cutoffs[&filter];
        let accepts = |rate, note: Option<ParameterSlot>, magnitude: Option<ParameterSlot>| {
            live_cutoff(slot, rate, note.into_iter(), magnitude.into_iter())
        };
        assert!(accepts(ControlRate::Quantum, None, None));
        assert!(!accepts(ControlRate::Sample, None, None));
        assert!(!accepts(ControlRate::Quantum, Some(slot), None));
        assert!(!accepts(ControlRate::Quantum, None, Some(slot)));
        plan.interrupt().unwrap();

        // Exhaust the parameter memory grant without changing note admission.
        let prepare = |controls| {
            Audition::prepare_with_control_budget(
                &snapshot,
                instrument,
                key,
                rate,
                controls,
                PreparedBytes::measured(0),
            )
        };
        assert!(prepare(required).is_err());
        let mut plan = prepare(CutoffControls::Available).unwrap();
        assert_eq!(plan.cutoff_nodes().count(), 0);
        assert!(
            plan.cutoff_warning()
                .unwrap()
                .starts_with("All live cutoffs unavailable:")
        );
        plan.press().unwrap();
        let mut pcm = [0.; 512];
        plan.render(&mut pcm).unwrap();
        assert!(pcm.iter().any(|sample| *sample != 0.));
        plan.release().unwrap();
        plan.render(&mut pcm).unwrap();
        assert!(plan.released());
    }
}
