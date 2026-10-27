//! Nonshipping off-thread consumer of one captured authored sampler and its PCM leases.
//! This is a conformance bridge, not the complete saved-performance lowerer.
use std::collections::BTreeMap;
use synth_engine_v2::{
    ir::{
        ExecutionScope, GraphIr, IrNodeKind, NodeId, NoteProducerDeclaration, PlanDeclarations,
        PortId, SignalDomain,
    },
    profile::HostProfile,
    quantities::{
        Amplitude, Cents, ChannelLayout, EventCount, HeldNoteCount, KeyIdentity, NormalizedLevel,
        NoteVelocity, PreparedBytes, SampleRate, Seconds,
    },
    sample::{
        KeyRange, LoopRegion, PitchTracking, PlayDirection, PlayMode, PlaybackRegion,
        PreparedSample, SampleFrame, SampleMap, SampleMapRef, SampleRef, SampleZone, VelocityRange,
        selection::{SelectionLimits, SelectionRequirements},
    },
    tuning::PreparedTuning,
};
use synth_project_v2::{
    assets::{AssetEncoding, AssetId},
    authoring::revision::ProjectSnapshot,
    graph::SamplerDefinition,
    sampling::ZoneSelection,
    tuning::TuningDefinition,
};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum BridgeError {
    #[error("cannot reserve {what}: {source}")]
    Allocation {
        what: &'static str,
        #[source]
        source: std::collections::TryReserveError,
    },
    #[error("sampler bridge refuses unsupported or inconsistent {0}")]
    Unsupported(&'static str),
}
type Result<T> = std::result::Result<T, BridgeError>;
fn checked<T, E>(value: std::result::Result<T, E>, what: &'static str) -> Result<T> {
    value.map_err(|_| BridgeError::Unsupported(what))
}
fn frame(value: synth_project_v2::sampling::SampleFrame) -> Result<SampleFrame> {
    Ok(SampleFrame::new(checked(
        u32::try_from(value.as_u64()),
        "source frame offset",
    )?))
}
fn region(value: synth_project_v2::sampling::SampleRegion) -> Result<PlaybackRegion> {
    checked(
        PlaybackRegion::new(frame(value.start())?, frame(value.end())?),
        "playback region",
    )
}
pub fn prepare_tuning(tuning: &TuningDefinition) -> Result<PreparedTuning> {
    let derived = checked(tuning.derive_frequencies(), "authored tuning")?;
    let frequencies = std::array::from_fn(|raw| {
        derived.frequency_at(synth_core::MidiNote::new(u8::try_from(raw).unwrap_or(127)))
    });
    let prepared_tuning = checked(
        PreparedTuning::from_frequencies(frequencies),
        "prepared tuning",
    )?;
    Ok(prepared_tuning)
}

/// Prepared sampler resources only; no synthetic voice or admission certificate.
#[derive(Debug)]
pub struct SamplerContent {
    pub map: SampleMap,
    pub kind: IrNodeKind,
    pub tuning: PreparedTuning,
    pub requirements: SelectionRequirements,
}
/// One capture's unique decoded PCM under an explicit payload-byte limit.
/// Failed preparation never commits partial sample/cache entries.
pub struct SamplerResourceBank {
    capture: ProjectSnapshot,
    limit: PreparedBytes,
    used: PreparedBytes,
    samples: Vec<PreparedSample>,
    assets: BTreeMap<AssetId, SampleRef>,
}
impl SamplerResourceBank {
    pub fn new(capture: &ProjectSnapshot, limit: PreparedBytes) -> Self {
        Self {
            capture: capture.clone(),
            limit,
            used: PreparedBytes::NONE,
            samples: Vec::new(),
            assets: BTreeMap::new(),
        }
    }
    pub fn samples(&self) -> &[PreparedSample] {
        &self.samples
    }
    pub const fn used(&self) -> PreparedBytes {
        self.used
    }
    pub fn prepare(
        &mut self,
        node: &SamplerDefinition,
        tuning: &TuningDefinition,
        host: HostProfile,
    ) -> Result<SamplerContent> {
        let snapshot = &self.capture;
        let data = snapshot.document().data();
        let map = data
            .sampling
            .maps()
            .iter()
            .find(|map| map.id() == node.map)
            .ok_or(BridgeError::Unsupported("map identity"))?;
        if map.selection() != ZoneSelection::FirstMatch || map.zones().is_empty() {
            return Err(BridgeError::Unsupported("empty map or selection policy"));
        }
        let node_fine = checked(
            Cents::new(node.fine_tune.as_cents().as_f32()),
            "node fine tuning outside Core domain",
        )?;
        let mut assets = BTreeMap::<AssetId, SampleRef>::new();
        let mut leases = Vec::new();
        let mut total_bytes = self.used.get();
        let mut zones = Vec::new();
        for authored in map.zones() {
            let source = data
                .sampling
                .samples()
                .iter()
                .find(|sample| sample.id() == authored.sample())
                .ok_or(BridgeError::Unsupported("sample identity"))?;
            let sample = if let Some(index) = self
                .assets
                .get(&source.pcm())
                .or_else(|| assets.get(&source.pcm()))
            {
                *index
            } else {
                let lease = checked(
                    snapshot
                        .assets()
                        .lease(source.pcm(), AssetEncoding::PcmF32LeV1),
                    "PCM asset lease",
                )?;
                let shape = lease
                    .asset()
                    .pcm_shape()
                    .ok_or(BridgeError::Unsupported("PCM shape"))?;
                let payload = shape
                    .frames()
                    .as_u64()
                    .checked_mul(u64::from(shape.channels().as_u32()))
                    .and_then(|samples| samples.checked_mul(4))
                    .ok_or(BridgeError::Unsupported("PCM size overflow"))?;
                total_bytes = total_bytes
                    .checked_add(payload)
                    .ok_or(BridgeError::Unsupported("PCM aggregate overflow"))?;
                if total_bytes > self.limit.get() {
                    return Err(BridgeError::Unsupported("PCM decode budget"));
                }
                let rate = checked(
                    SampleRate::new(shape.rate().as_device_rate().as_f32()),
                    "source rate",
                )?;
                if rate != host.capabilities().sample_rate() {
                    return Err(BridgeError::Unsupported("source rate mismatch"));
                }
                if !matches!(shape.channels().as_u32(), 1 | 2) {
                    return Err(BridgeError::Unsupported("source channels"));
                }
                let count = self
                    .samples
                    .len()
                    .checked_add(leases.len())
                    .ok_or(BridgeError::Unsupported("sample table overflow"))?;
                let index = SampleRef::new(checked(u32::try_from(count), "sample table size")?);
                assets.insert(source.pcm(), index);
                leases.push(lease);
                index
            };
            if self
                .samples
                .get(sample.index())
                .is_some_and(|pcm| pcm.rate() != host.capabilities().sample_rate())
            {
                return Err(BridgeError::Unsupported("source rate mismatch"));
            }
            let settings = authored.settings();
            let fine = checked(
                Cents::new(settings.fine_tune().as_cents().as_f32()),
                "zone fine tuning outside Core domain",
            )?;
            let key =
                |note: synth_core::MidiNote| checked(KeyIdentity::new(note.as_u8()), "key range");
            let velocity = |value: synth_project_v2::sampling::SampleVelocity| {
                checked(
                    NoteVelocity::new(value.as_unit().as_normalized().as_f32()),
                    "velocity range",
                )
            };
            let mut zone = SampleZone::new(
                sample,
                key(settings.root_key())?,
                region(settings.region())?,
            )
            .selected_by_keys(checked(
                KeyRange::new(key(settings.keys().low())?, key(settings.keys().high())?),
                "key range",
            )?)
            .selected_by_velocities(checked(
                VelocityRange::new(
                    velocity(settings.velocities().low())?,
                    velocity(settings.velocities().high())?,
                ),
                "velocity range",
            )?)
            .tuned_by(fine)
            .at_gain(checked(
                synth_engine_v2::quantities::GainFactor::new(settings.gain().as_gain().as_f32()),
                "zone gain",
            )?);
            if let Some(looping) = settings.loop_region() {
                if looping.crossfade().as_u64() != 0 {
                    return Err(BridgeError::Unsupported("loop crossfade law"));
                }
                zone = zone.looping(checked(
                    LoopRegion::new(
                        frame(looping.region().start())?,
                        frame(looping.region().end())?,
                        region(settings.region())?,
                    ),
                    "loop region",
                )?);
            }
            zones.push(zone);
        }
        let map = SampleMap::first_match(zones);
        let req = checked(SelectionRequirements::for_map(&map), "selector preflight")?;
        let prepared_tuning = prepare_tuning(tuning)?;
        let mut decoded = Vec::new();
        decoded
            .try_reserve_exact(leases.len())
            .map_err(|source| BridgeError::Allocation {
                what: "PCM staging",
                source,
            })?;
        self.samples
            .try_reserve_exact(leases.len())
            .map_err(|source| BridgeError::Allocation {
                what: "PCM bank",
                source,
            })?;
        for lease in leases {
            let asset = lease.asset();
            let shape = asset
                .pcm_shape()
                .ok_or(BridgeError::Unsupported("PCM shape"))?;
            let bytes = asset
                .bytes()
                .get(24..)
                .ok_or(BridgeError::Unsupported("PCM payload"))?;
            let count = bytes.len() / 4;
            let mut frames = Vec::new();
            frames
                .try_reserve_exact(count)
                .map_err(|source| BridgeError::Allocation {
                    what: "PCM payload",
                    source,
                })?;
            let (samples, remainder) = bytes.as_chunks::<4>();
            if !remainder.is_empty() {
                return Err(BridgeError::Unsupported("PCM scalar alignment"));
            }
            for bytes in samples {
                frames.push(f32::from_le_bytes(*bytes));
            }
            let channels = if shape.channels().as_u32() == 1 {
                ChannelLayout::Mono
            } else {
                ChannelLayout::Stereo
            };
            let rate = checked(
                SampleRate::new(shape.rate().as_device_rate().as_f32()),
                "source rate",
            )?;
            decoded.push(checked(
                PreparedSample::prepare(frames, channels, rate),
                "prepared PCM",
            )?);
        }
        let play_mode = match node.play_mode {
            synth_core::params::SamplerPlayMode::OneShot => PlayMode::OneShot,
            synth_core::params::SamplerPlayMode::Sustain => PlayMode::Sustain,
            synth_core::params::SamplerPlayMode::Loop => PlayMode::Loop,
        };
        let direction = match node.direction {
            synth_core::params::PlayDirection::Forward => PlayDirection::Forward,
            _ => return Err(BridgeError::Unsupported("playback direction")),
        };
        let kind = IrNodeKind::Sampler {
            map: SampleMapRef::new(0),
            pitch_tracking: if node.pitch_tracking {
                PitchTracking::Follow
            } else {
                PitchTracking::Fixed
            },
            fine_tune: node_fine,
            level: checked(Amplitude::new(node.level.as_gain().as_f32()), "node level")?,
            velocity_sensitivity: checked(
                NormalizedLevel::new(node.velocity_sensitivity.as_normalized().as_f32()),
                "velocity sensitivity",
            )?,
            start_offset: checked(
                NormalizedLevel::new(node.start_offset.as_normalized().as_f32()),
                "start offset",
            )?,
            play_mode,
            direction,
        };
        self.samples.extend(decoded);
        self.assets.extend(assets);
        self.used = PreparedBytes::measured(total_bytes);
        Ok(SamplerContent {
            map,
            kind,
            tuning: prepared_tuning,
            requirements: req,
        })
    }
}

/// Existing synthetic-voice conformance control. The owned patch adapter uses
/// the bank/content boundary directly and does not call this wrapper.
pub fn lower(
    snapshot: &ProjectSnapshot,
    node: &SamplerDefinition,
    tuning: &TuningDefinition,
    host: HostProfile,
    pcm_limit: PreparedBytes,
) -> Result<(GraphIr, HostProfile)> {
    let mut bank = SamplerResourceBank::new(snapshot, pcm_limit);
    let content = bank.prepare(node, tuning, host)?;
    let req = content.requirements;
    let host = host.with_sampler_selection(checked(
        SelectionLimits::new(
            req.zones(),
            req.work(),
            req.scratch(),
            checked(req.prepared_map_bytes(), "map layout")?,
        ),
        "selector limits",
    )?);
    let mut builder = GraphIr::builder();
    for sample in bank.samples {
        builder = builder.sample(sample);
    }
    let sampler = NodeId::new(1);
    let envelope = NodeId::new(2);
    let amp = NodeId::new(3);
    let output = NodeId::new(4);
    let ir = builder
        .sample_map(content.map)
        .node(sampler, content.kind, ExecutionScope::Voice)
        .node(
            envelope,
            IrNodeKind::Envelope {
                attack: Seconds::ZERO,
                decay: Seconds::ZERO,
                sustain: NormalizedLevel::FULL,
                release: Seconds::ZERO,
                velocity_sensitivity: NormalizedLevel::ZERO,
            },
            ExecutionScope::Voice,
        )
        .node(amp, IrNodeKind::Amplifier, ExecutionScope::Voice)
        .node(output, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (sampler, PortId::FIRST),
            (amp, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (envelope, PortId::FIRST),
            (amp, synth_engine_v2::node::AMPLIFIER_CONTROL),
            SignalDomain::Control,
        )
        .connect(
            (sampler, PortId::FIRST),
            (output, PortId::FIRST),
            SignalDomain::Audio,
        )
        .tuning(ExecutionScope::Voice, content.tuning)
        .declaring(PlanDeclarations {
            note_producers: vec![NoteProducerDeclaration {
                compiled: true,
                simultaneous_notes: HeldNoteCount::measured(1),
                simultaneous_holds: EventCount::NONE,
            }],
            held_notes: HeldNoteCount::measured(1),
            ..PlanDeclarations::default()
        })
        .build();
    Ok((checked(ir, "Core graph")?, host))
}
