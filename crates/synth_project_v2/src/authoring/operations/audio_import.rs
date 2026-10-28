//! Ordinary canonical insertion, independent of recorder/session authority.
use super::*;
use crate::{
    assets::CanonicalAsset,
    document::{ChannelMix, InstrumentCategory, PatchMetadata, PerformanceSettings},
    notes::{ClipTick, NoteVelocity},
    patterns::ClipLength,
    sampling::{SampleOrigin, SampleSource, SampleVelocity},
    values::{PortKey, ProjectColor},
};

/// Complete settings for a fresh owned one-node sampler and empty channel graph.
/// No existing instrument is modified or implicitly rebound.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedSamplerDraft {
    pub name: String,
    pub description: String,
    pub category: InstrumentCategory,
    pub color: Option<ProjectColor>,
    pub performance: PerformanceSettings,
    pub trim: LinearGain,
    pub patch: PatchMetadata,
    pub patch_trim: LinearGain,
    pub node_description: String,
    pub parameters: SamplerParameters,
    pub channel: ChannelMix,
}

/// An explicitly authored finite trigger; its duration is independent of PCM
/// source length. OneShot/Sustain/Loop behavior remains the sampler's setting.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedAudioTrigger {
    pub name: String,
    pub description: String,
    pub start: SongTick,
    pub length: ClipLength,
    pub velocity: NoteVelocity,
}

/// Must be the sole operation of its atomic edit. Creates canonical PCM sample,
/// one-zone map, owned sampler instrument, neutral root-key trigger and clip on
/// the named existing unbound instrument track. Every authored setting is kept.
/// The recording owner must establish mapping, source quality and retry custody;
/// this ordinary primitive grants none of those authorities. Replace is refused.
#[derive(Debug, Clone, PartialEq)]
pub struct RecordedAudioDraft {
    pub sample: RecordedSampleDraft,
    pub map: OneZoneMapDraft,
    pub sampler: RecordedSamplerDraft,
    pub trigger: RecordedAudioTrigger,
    pub track: TrackId,
    pub mode: NoteCommitMode,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordedSampleDraft {
    pub name: String,
    pub description: String,
    pub defaults: crate::sampling::SampleDefaults,
}

/// A verified canonical PCM payload and its complete insertion intent. This
/// ordinary edit has no source/epoch authority; the reserved mapped recording
/// transaction `ImportRecordedAudio` must establish that before using it.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct InsertRecordedSampler {
    sample: PcmSampleImport,
    root: synth_core::MidiNote,
    sampler: RecordedSamplerDraft,
    trigger: RecordedAudioTrigger,
    track: TrackId,
}
#[derive(Debug, Error)]
pub enum RecordedSamplerInsertionError {
    #[error("recorded audio replace is not implemented")]
    Replace,
    #[error(
        "root-key trigger is outside the zone or instrument selection, or instrument transpose is nonzero"
    )]
    TriggerSelection,
    #[error(transparent)]
    Sample(#[from] SampleImportError),
}
impl InsertRecordedSampler {
    pub fn new(
        pcm: CanonicalAsset,
        draft: RecordedAudioDraft,
    ) -> Result<Self, RecordedSamplerInsertionError> {
        if draft.mode != NoteCommitMode::Overdub {
            return Err(RecordedSamplerInsertionError::Replace);
        }
        let root = draft.map.settings.root_key();
        if !draft.map.settings.keys().holds(root)
            || !draft
                .map
                .settings
                .velocities()
                .holds(SampleVelocity::new(draft.trigger.velocity.as_unit()))
            || !draft.sampler.performance.key_range.holds(root)
            || draft.sampler.performance.transpose.as_semitones().as_f32() != 0.0
        {
            return Err(RecordedSamplerInsertionError::TriggerSelection);
        }
        let sample = PcmSampleImport::new(
            pcm,
            None,
            SampleImportMetadata {
                name: draft.sample.name,
                description: draft.sample.description,
                defaults: draft.sample.defaults,
                source: SampleSource::new(SampleOrigin::Recorded {}, None),
            },
            Some(draft.map),
        )?;
        Ok(Self {
            sample,
            root,
            sampler: draft.sampler,
            trigger: draft.trigger,
            track: draft.track,
        })
    }
}

pub(super) fn expand(
    base: &ProjectDocument,
    request: InsertRecordedSampler,
) -> Result<Vec<ProjectOperation>, EditError> {
    let track = base
        .data()
        .tracks
        .iter()
        .find(|t| t.id() == request.track)
        .ok_or(EditError::Missing(EntityIdentity::of(request.track)))?;
    if !matches!(track, Track::Instrument(t) if t.instrument.is_none()) {
        return Err(EditError::Invalid(
            "recorded audio requires an explicitly unbound instrument track",
        ));
    }
    request
        .trigger
        .start
        .as_u64()
        .checked_add(request.trigger.length.as_u64())
        .ok_or(EditError::Invalid("recorded audio trigger end overflows"))?;
    let root = request.root;
    let import = request.sample;
    let sampler = request.sampler;
    let instrument = InstrumentDraft {
        name: sampler.name,
        description: sampler.description,
        category: sampler.category,
        color: sampler.color,
        performance: sampler.performance,
        trim: sampler.trim,
        patch: PatchDraft {
            metadata: sampler.patch,
            output_trim: sampler.patch_trim,
            graph: GraphDraft {
                nodes: vec![NodeDraft {
                    description: sampler.node_description,
                    factory: NativeNodeFactory::Sampler {
                        map: SampleMapTarget::CreatedBy(OperationPosition::new(0)),
                        parameters: sampler.parameters,
                    },
                }],
                connections: vec![],
                output: Some(FactoryEndpoint {
                    node: FactoryNodePosition::new(0),
                    port: PortKey::try_from("out".to_owned())
                        .map_err(|_| EditError::Invalid("invalid native sampler output port"))?,
                }),
            },
        },
        channel: ChannelDraft {
            mix: sampler.channel,
            graph: GraphDraft {
                nodes: vec![],
                connections: vec![],
                output: None,
            },
            order: vec![],
        },
        track: None,
    };
    let trigger = request.trigger;
    Ok(vec![
        ProjectOperation::ImportPcmSample(import),
        ProjectOperation::CreateInstrument(Box::new(instrument)),
        ProjectOperation::BindInstrument {
            track: TrackTarget::Existing(request.track),
            instrument: Some(InstrumentTarget::CreatedBy(OperationPosition::new(1))),
        },
        ProjectOperation::CreatePattern(PatternDraft {
            name: trigger.name,
            description: trigger.description,
            length: trigger.length,
            note_graph: None,
            notes: vec![NoteDraft {
                start: ClipTick::new(0),
                duration: Some(TickSpan::new(trigger.length.as_u64())),
                pitch: root,
                velocity: trigger.velocity,
                legato: false,
                glide: None,
                expression: None,
                ornament: None,
                note_graph: None,
            }],
        }),
        ProjectOperation::PlaceClip(PlaceClip {
            source: ClipSource::LocalPattern {
                pattern: OperationPosition::new(3),
                transpose: Transpose::try_from(synth_core::Semitones::ZERO)
                    .map_err(|_| EditError::Invalid("invalid neutral transpose"))?,
                gain: LinearGain::try_from(synth_core::Gain::UNITY)
                    .map_err(|_| EditError::Invalid("invalid neutral placement gain"))?,
            },
            track: TrackTarget::Existing(request.track),
            start: trigger.start,
            length_override: None,
            loop_mode: LoopMode::Clip,
            node_bindings: vec![],
        }),
    ])
}
