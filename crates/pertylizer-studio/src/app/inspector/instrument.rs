//! The Inspector's instrument pages: identity, voices, playing and output.
mod formats;
mod pages;
mod rows;
use super::{
    bindings::{Control, Edit, Follow, Number, Setting},
    page, titled,
};
use crate::{
    app::{SongOwner, keyboard::note_name},
    document::Error,
};
#[cfg(test)]
use formats::decimals;
pub(super) use formats::key;
use formats::{Formats, gain, optional, tags};
use pert_ui::{
    Choice, Color, ColorPicker, InlineDecimal, InlineInteger, InputRejection, NumberFormat,
    NumberInputError, Property, PropertyGrid, Select, StateOwner, TextArea, TextField, Toggle,
    prelude::*,
};
use rows::{area, categories, choice, name, switch, text};
use std::rc::Rc;
use synth_core_v2::{Cents, Gain, MidiChannel, MidiNote, Seconds, Semitones};
use synth_project_v2::{
    authoring::{
        instrument_ranges::{GLIDE, MAX_VOICES, PREVIEW_OCTAVE, TRANSPOSE, TRIM, UNISON_DETUNE},
        operations::{
            InstrumentEdit, InstrumentProperty as P, ProjectOperation as Op, RoutingEdit,
        },
        parameter_domains::NativeRange,
    },
    document::{
        AllocationMode, AudioTap, AudioTapOwner, Author, ChannelMix, InstrumentCategory,
        InstrumentInstance, MidiChannelSelection, Oversampling, PatchMetadata, ProjectCandidate,
        StealingStrategy, TapPosition,
    },
    identity::InstrumentId,
    sampling::{KeyRange, UnitValue},
    tuning::TuningSelection,
    values::{
        AuthoredCents, GlideTime, LinearGain, Pan, PreviewOctave, ProjectColor, Transpose,
        VoiceLimit,
    },
};

const UNIT: NativeRange = NativeRange {
    minimum: 0.0,
    maximum: 1.0,
    minimum_inclusive: true,
    maximum_inclusive: true,
};
const BIPOLAR: NativeRange = NativeRange {
    minimum: -1.0,
    ..UNIT
};
const KEYS: NativeRange = NativeRange {
    maximum: 127.0,
    ..UNIT
};
/// Shown where an instrument has no color of its own.
const UNCOLORED: [u8; 4] = [128, 128, 128, 255];
const UNUSED: &str = "Saved with the project. Playback does not use it yet.";

pub(in crate::app) struct Settings {
    name: Setting<String>,
    description: Setting<String>,
    category: Setting<InstrumentCategory>,
    color: Setting<Color>,
    uncolored: Setting<bool>,
    patch_name: Setting<String>,
    patch_version: Setting<String>,
    patch_author: Setting<String>,
    patch_tags: Setting<String>,
    patch_description: Setting<String>,
    patch_notes: Setting<String>,
    allocation: Setting<AllocationMode>,
    stealing: Setting<StealingStrategy>,
    voices: Number<i64>,
    detune: Number<f32>,
    spread: Number<f32>,
    own_glide: Setting<bool>,
    glide: Number<f32>,
    transpose: Number<f32>,
    edit: Rc<Edit>,
    pair: Signal<pert_ui_extras::SliderRange>,
    low: Number<i64>,
    high: Number<i64>,
    tuning: Setting<TuningSelection>,
    velocity_amp: Number<f32>,
    velocity_filter: Number<f32>,
    midi: Setting<MidiChannelSelection>,
    preview_octave: Number<i64>,
    volume: Number<f32>,
    pan: Number<f32>,
    mute: Setting<bool>,
    trim: Number<f32>,
    patch_trim: Number<f32>,
    oversampling: Setting<Oversampling>,
    sidechain: Setting<Option<AudioTapOwner>>,
    tap: Setting<TapPosition>,
    formats: Formats,
}

fn set(instance: &InstrumentInstance, property: P) -> Op {
    Op::Instrument(InstrumentEdit::SetProperty {
        instrument: instance.id,
        property,
    })
}
fn credit(instance: &InstrumentInstance, change: impl FnOnce(&mut PatchMetadata)) -> Op {
    let mut metadata = instance.patch.metadata.clone();
    change(&mut metadata);
    Op::Instrument(InstrumentEdit::SetPatchMetadata {
        instrument: instance.id,
        patch: instance.patch.id,
        metadata,
    })
}
fn mix(instance: &InstrumentInstance, change: impl FnOnce(&mut ChannelMix)) -> Op {
    let mut mix = instance.channel.mix.clone();
    change(&mut mix);
    Op::Routing(RoutingEdit::SetChannelMix {
        instrument: instance.id,
        channel: instance.channel.id,
        mix,
    })
}

impl Settings {
    pub(in crate::app) fn new(
        ui: &mut Runtime,
        owner: &SongOwner,
        status: &Signal<String>,
        i: &InstrumentInstance,
    ) -> Result<Self, Error> {
        let edit = Rc::new(Edit {
            owner: owner.clone(),
            id: i.id,
            status: status.clone(),
        });
        let e = &edit;
        let control = |name, travel, reset| Control {
            name,
            travel,
            reset,
        };
        let count = |name, travel, reset| Control {
            name,
            travel,
            reset,
        };
        Ok(Self {
            name: Setting::new(
                ui,
                e,
                i,
                |i| i.name.clone(),
                |_, i, v| Ok(set(i, P::Name(v))),
            ),
            description: Setting::new(
                ui,
                e,
                i,
                |i| i.description.clone(),
                |_, i, v| Ok(set(i, P::Description(v))),
            ),
            category: Setting::new(
                ui,
                e,
                i,
                |i| i.category,
                |_, i, v| Ok(set(i, P::Category(v))),
            ),
            color: Setting::new(
                ui,
                e,
                i,
                |i| {
                    let [r, g, b, a] = i.color.map_or(UNCOLORED, ProjectColor::as_rgba);
                    Color::from_srgb8(r, g, b, a)
                },
                |_, i, v| Ok(set(i, P::Color(Some(ProjectColor::new(v.to_srgb8()))))),
            ),
            uncolored: Setting::new(
                ui,
                e,
                i,
                |i| i.color.is_none(),
                |_, i, _| Ok(set(i, P::Color(None))),
            ),
            patch_name: Setting::new(
                ui,
                e,
                i,
                |i| i.patch.metadata.name.clone(),
                |_, i, v| Ok(credit(i, |m| m.name = v)),
            ),
            patch_version: Setting::new(
                ui,
                e,
                i,
                |i| i.patch.metadata.version.clone(),
                |_, i, v| Ok(credit(i, |m| m.version = v)),
            ),
            patch_author: Setting::new(
                ui,
                e,
                i,
                |i| {
                    let author = i.patch.metadata.author.as_ref();
                    author.map(|a| a.name.clone()).unwrap_or_default()
                },
                |_, i, v| {
                    Ok(credit(i, |m| match &mut m.author {
                        Some(author) => author.name = v,
                        None => {
                            m.author = Some(Author {
                                name: v,
                                email: String::new(),
                                website: String::new(),
                                license: String::new(),
                            });
                        }
                    }))
                },
            ),
            patch_tags: Setting::new(
                ui,
                e,
                i,
                |i| i.patch.metadata.tags.join(", "),
                |_, i, v| Ok(credit(i, |m| m.tags = tags(&v))),
            ),
            patch_description: Setting::new(
                ui,
                e,
                i,
                |i| i.patch.metadata.description.clone().unwrap_or_default(),
                |_, i, v| Ok(credit(i, |m| m.description = optional(v))),
            ),
            patch_notes: Setting::new(
                ui,
                e,
                i,
                |i| i.patch.metadata.notes.clone().unwrap_or_default(),
                |_, i, v| Ok(credit(i, |m| m.notes = optional(v))),
            ),
            allocation: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.allocation_mode,
                |_, i, v| Ok(set(i, P::AllocationMode(v))),
            ),
            stealing: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.stealing_strategy,
                |_, i, v| Ok(set(i, P::StealingStrategy(v))),
            ),
            voices: Number::new(
                ui,
                e,
                i,
                count("voices", MAX_VOICES, 8),
                |i| i64::from(i.performance.max_voices.as_u32()),
                |_, i, v| {
                    let voices = VoiceLimit::try_from(u32::try_from(v)?)?;
                    Ok(set(i, P::MaxVoices(voices)))
                },
            )?,
            detune: Number::new(
                ui,
                e,
                i,
                control("detune", UNISON_DETUNE, 0.0),
                |i| i.performance.unison_detune.as_cents().as_f32(),
                |_, i, v| {
                    let detune = AuthoredCents::try_from(Cents::new(v)?)?;
                    Ok(set(i, P::UnisonDetune(detune)))
                },
            )?,
            spread: Number::new(
                ui,
                e,
                i,
                control("spread", UNIT, 0.0),
                |i| i.performance.unison_spread.as_normalized().as_f32(),
                |_, i, v| Ok(set(i, P::UnisonSpread(UnitValue::try_from(v)?))),
            )?,
            own_glide: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.glide_override.is_some(),
                |data, i, own| {
                    // Starting from the project's glide leaves the sound unchanged.
                    Ok(set(i, P::GlideOverride(own.then_some(data.default_glide))))
                },
            ),
            glide: Number::new(
                ui,
                e,
                i,
                control("glide", GLIDE, 0.0),
                |i| {
                    let glide = i.performance.glide_override;
                    glide.map_or(0.0, |glide| glide.as_seconds().as_f32())
                },
                |_, i, v| {
                    let glide = GlideTime::try_from(Seconds::new(v)?)?;
                    Ok(set(i, P::GlideOverride(Some(glide))))
                },
            )?,
            transpose: Number::new(
                ui,
                e,
                i,
                control("transpose", TRANSPOSE, 0.0),
                |i| i.performance.transpose.as_semitones().as_f32(),
                |_, i, v| {
                    let transpose = Transpose::try_from(Semitones::new(v)?)?;
                    Ok(set(i, P::Transpose(transpose)))
                },
            )?,
            edit: Rc::clone(e),
            pair: ui.signal(super::key_range::interval(i.performance.key_range)?),
            low: Number::new(
                ui,
                e,
                i,
                count("lowest-key", KEYS, 0),
                |i| i64::from(i.performance.key_range.low().as_u8()),
                |_, i, v| {
                    let range = KeyRange::new(key(v)?, i.performance.key_range.high())
                        .map_err(|_| "The lowest key is above the highest key")?;
                    Ok(set(i, P::KeyRange(range)))
                },
            )?,
            high: Number::new(
                ui,
                e,
                i,
                count("highest-key", KEYS, 127),
                |i| i64::from(i.performance.key_range.high().as_u8()),
                |_, i, v| {
                    let range = KeyRange::new(i.performance.key_range.low(), key(v)?)
                        .map_err(|_| "The highest key is below the lowest key")?;
                    Ok(set(i, P::KeyRange(range)))
                },
            )?,
            tuning: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.tuning,
                |_, i, v| Ok(set(i, P::Tuning(v))),
            ),
            velocity_amp: Number::new(
                ui,
                e,
                i,
                control("velocity-amp", UNIT, 1.0),
                |i| {
                    let amount = i.performance.velocity_amp_sensitivity;
                    amount.as_normalized().as_f32()
                },
                |_, i, v| Ok(set(i, P::VelocityAmpSensitivity(UnitValue::try_from(v)?))),
            )?,
            velocity_filter: Number::new(
                ui,
                e,
                i,
                control("velocity-filter", UNIT, 0.0),
                |i| {
                    let amount = i.performance.velocity_filter_sensitivity;
                    amount.as_normalized().as_f32()
                },
                |_, i, v| {
                    let amount = UnitValue::try_from(v)?;
                    Ok(set(i, P::VelocityFilterSensitivity(amount)))
                },
            )?,
            midi: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.midi_channel,
                |_, i, v| Ok(set(i, P::MidiChannel(v))),
            ),
            preview_octave: Number::new(
                ui,
                e,
                i,
                count("preview-octave", PREVIEW_OCTAVE, 0),
                |i| i64::from(i.performance.preview_octave.as_i32()),
                |_, i, v| {
                    let octave = PreviewOctave::new(i32::try_from(v)?);
                    Ok(set(i, P::PreviewOctave(octave)))
                },
            )?,
            volume: Number::new_live(
                ui,
                e,
                i,
                control("volume", UNIT, 1.0),
                |i| i.channel.mix.volume.as_normalized().as_f32(),
                |_, i, v| {
                    let volume = UnitValue::try_from(v)?;
                    Ok(mix(i, |mix| mix.volume = volume))
                },
                synth_native_render::owned_patch::jobs::LiveParameterTarget::ChannelMix {
                    channel: i.channel.id,
                    parameter: synth_project_v2::timeline::MixParameter::Volume,
                },
            )?,
            pan: Number::new_live(
                ui,
                e,
                i,
                control("pan", BIPOLAR, 0.0),
                |i| i.channel.mix.pan.as_f32(),
                |_, i, v| {
                    let pan = Pan::try_from(v)?;
                    Ok(mix(i, |mix| mix.pan = pan))
                },
                synth_native_render::owned_patch::jobs::LiveParameterTarget::ChannelMix {
                    channel: i.channel.id,
                    parameter: synth_project_v2::timeline::MixParameter::Pan,
                },
            )?,
            mute: Setting::new(
                ui,
                e,
                i,
                |i| i.channel.mix.mute,
                |_, i, v| Ok(mix(i, |mix| mix.mute = v)),
            ),
            trim: Number::new_live(
                ui,
                e,
                i,
                control("trim", TRIM, 1.0),
                |i| i.trim.as_gain().as_f32(),
                |_, i, v| {
                    Ok(Op::Routing(RoutingEdit::SetInstanceTrim {
                        instrument: i.id,
                        trim: gain(v)?,
                    }))
                },
                synth_native_render::owned_patch::jobs::LiveParameterTarget::InstanceTrim {
                    instrument: i.id,
                },
            )?,
            patch_trim: Number::new_live(
                ui,
                e,
                i,
                control("patch-trim", TRIM, 1.0),
                |i| i.patch.output_trim.as_gain().as_f32(),
                |_, i, v| {
                    Ok(Op::Routing(RoutingEdit::SetPatchTrim {
                        instrument: i.id,
                        patch: i.patch.id,
                        trim: gain(v)?,
                    }))
                },
                synth_native_render::owned_patch::jobs::LiveParameterTarget::PatchTrim {
                    patch: i.patch.id,
                },
            )?,
            oversampling: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.oversampling,
                |_, i, v| Ok(set(i, P::Oversampling(v))),
            ),
            sidechain: Setting::new(
                ui,
                e,
                i,
                |i| i.performance.sidechain.map(|tap| tap.owner),
                |_, i, owner| {
                    let position = i
                        .performance
                        .sidechain
                        .map_or(TapPosition::PostFader, |tap| tap.position);
                    Ok(Op::Routing(RoutingEdit::SetSidechain {
                        instrument: i.id,
                        tap: owner.map(|owner| AudioTap { owner, position }),
                    }))
                },
            ),
            tap: Setting::new(
                ui,
                e,
                i,
                |i| {
                    let tap = i.performance.sidechain;
                    tap.map_or(TapPosition::PostFader, |tap| tap.position)
                },
                |_, i, position| {
                    let tap = i.performance.sidechain.ok_or("Choose a sidechain source")?;
                    Ok(Op::Routing(RoutingEdit::SetSidechain {
                        instrument: i.id,
                        tap: Some(AudioTap { position, ..tap }),
                    }))
                },
            ),
            formats: Formats::new(),
        })
    }

    /// Brings every control to the project's values.
    pub(in crate::app) fn follow(&self, instance: &InstrumentInstance) -> Result<(), RuntimeError> {
        let all: [&dyn Follow; 34] = [
            &self.name,
            &self.description,
            &self.category,
            &self.color,
            &self.uncolored,
            &self.patch_name,
            &self.patch_version,
            &self.patch_author,
            &self.patch_tags,
            &self.patch_description,
            &self.patch_notes,
            &self.allocation,
            &self.stealing,
            &self.voices,
            &self.detune,
            &self.spread,
            &self.own_glide,
            &self.glide,
            &self.transpose,
            &self.low,
            &self.high,
            &self.tuning,
            &self.velocity_amp,
            &self.velocity_filter,
            &self.midi,
            &self.preview_octave,
            &self.volume,
            &self.pan,
            &self.mute,
            &self.trim,
            &self.patch_trim,
            &self.oversampling,
            &self.sidechain,
            &self.tap,
        ];
        // One refusing control must not leave the others behind.
        all.into_iter()
            .map(|setting| setting.follow(instance))
            .fold(Ok(()), Result::and)
            .and(
                self.pair
                    .set(super::key_range::interval(instance.performance.key_range)?),
            )
    }
}

#[cfg(test)]
mod tests;
