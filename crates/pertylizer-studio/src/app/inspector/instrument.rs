//! The Inspector's instrument pages: identity, voices, playing and output.
use super::{
    bindings::{Control, Edit, Follow, Number, Setting},
    page, titled,
};
use crate::{
    app::{SongOwner, keyboard::note_name},
    document::Error,
};
use pert_ui::{
    Choice, Color, ColorPicker, InlineDecimal, InlineInteger, InputRejection, NumberFormat,
    NumberInputError, Property, PropertyGrid, Select, StateOwner, TextArea, TextField, Toggle,
    prelude::*,
};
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

struct Formats {
    percent: NumberFormat<f64>,
    pan: NumberFormat<f64>,
    decibels: NumberFormat<f64>,
    key: NumberFormat<i64>,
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
/// Empty text removes an optional one.
fn optional(text: String) -> Option<String> {
    (!text.is_empty()).then_some(text)
}
pub(super) fn key(value: i64) -> Result<MidiNote, Error> {
    Ok(MidiNote::new(u8::try_from(value)?)?)
}
fn gain(value: f32) -> Result<LinearGain, Error> {
    Ok(LinearGain::try_from(Gain::new(value)?)?)
}
fn tags(text: &str) -> Vec<String> {
    text.split(',')
        .map(str::trim)
        .filter(|tag| !tag.is_empty())
        .map(str::to_owned)
        .collect()
}

/// At most two decimals, without trailing zeros.
fn decimals(value: f64) -> String {
    let text = format!("{value:.2}");
    let text = text.trim_end_matches('0').trim_end_matches('.');
    if text == "-0" { "0" } else { text }.to_owned()
}
fn number(text: &str, unit: &str) -> Result<f64, NumberInputError> {
    let text = text.trim();
    text.strip_suffix(unit)
        .unwrap_or(text)
        .trim()
        .parse()
        .map_err(|_| NumberInputError::InvalidNumber)
}

impl Formats {
    fn new() -> Self {
        let decibels = |value: f64| decimals(20.0 * value.log10());
        Self {
            percent: NumberFormat::new(
                "100.00",
                |value| decimals(value * 100.0),
                |text| Ok(number(text, "%")? / 100.0),
            )
            .unit(|_| "%".to_owned()),
            pan: NumberFormat::new(
                "R 100.00",
                |value: f64| match value {
                    v if v < 0.0 => format!("L {}", decimals(-v * 100.0)),
                    v if v > 0.0 => format!("R {}", decimals(v * 100.0)),
                    _ => "Center".to_owned(),
                },
                |text| {
                    let text = text.trim();
                    let side = |prefix: char| {
                        text.strip_prefix([prefix, prefix.to_ascii_lowercase()])
                            .map(|rest| number(rest, "%"))
                    };
                    let value = match (side('L'), side('R')) {
                        (Some(left), _) => -left?,
                        (_, Some(right)) => right?,
                        _ if text.eq_ignore_ascii_case("center") => 0.0,
                        _ => number(text, "%")?,
                    };
                    Ok(value / 100.0)
                },
            ),
            decibels: NumberFormat::new("-100.00", decibels, |text| {
                Ok(10_f64.powf(number(text, "dB")? / 20.0))
            })
            .unit(|_| "dB".to_owned()),
            key: NumberFormat::new(
                "127 · G♯-1",
                |value| match key(value) {
                    Ok(note) => format!("{value} · {}", note_name(note)),
                    Err(_) => value.to_string(),
                },
                |text| {
                    text.trim()
                        .parse()
                        .map_err(|_| NumberInputError::InvalidNumber)
                },
            )
            .edit_text(|value| value.to_string()),
        }
    }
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

    pub(super) fn element(
        &self,
        ui: &impl StateOwner,
        data: &ProjectCandidate,
        id: InstrumentId,
    ) -> Result<Element, Error> {
        let instance = data
            .instruments
            .iter()
            .find(|i| i.id == id)
            .ok_or("Instrument removed")?;
        let tabs = Tabs::new([
            page("general", "General", self.general(ui, instance)?),
            page("voice", "Voice", self.voice(ui, instance)?),
            page("play", "Play", self.play(ui, data)?),
            page("output", "Output", self.output(ui, data, instance)?),
        ])
        .selected("general");
        let title = format!("{} · Instrument {}", instance.name, id.as_u64());
        Ok(titled(
            title,
            tabs.key("inspect-tabs"),
            format!("inspect-instrument-{}", id.as_u64()),
        ))
    }

    fn general(
        &self,
        ui: &impl StateOwner,
        instance: &InstrumentInstance,
    ) -> Result<Vec<Element>, Error> {
        let clear = self.uncolored.clone();
        let color = self.color.clone();
        let picker = ColorPicker::new(self.color.value.clone())
            .name("Instrument color")
            .on_change(move |_, value| color.save(value));
        let color = Row::new([
            picker.into_popover().key("color-picker"),
            Button::new("No color", move |_| clear.save(true))
                .enabled(instance.color.is_some())
                .key("clear-color"),
        ])
        .gap(6);
        let patch = PropertyGrid::new([
            text("patch-name", "Name", &self.patch_name),
            text("patch-version", "Version", &self.patch_version),
            text("patch-author", "Author", &self.patch_author),
            text("patch-tags", "Tags", &self.patch_tags).help("Separate tags with commas."),
            area("patch-description", "Description", &self.patch_description),
            area("patch-notes", "Notes", &self.patch_notes),
        ]);
        Ok(vec![
            PropertyGrid::new([
                name(&self.name),
                choice(ui, "category", "Category", &self.category, categories())?,
                Property::new("color", "Color", color.key("value")),
                area("description", "Description", &self.description),
            ])
            .key("instrument-identity"),
            Collapsible::new("Patch info", patch.key("patch-fields"))
                .expanded(false)
                .key("patch-info"),
        ])
    }

    fn voice(
        &self,
        ui: &impl StateOwner,
        instance: &InstrumentInstance,
    ) -> Result<Vec<Element>, Error> {
        use AllocationMode::{Legato, Mono, Polyphonic, Unison};
        use StealingStrategy as S;
        let performance = &instance.performance;
        let modes = [
            (Polyphonic, "Polyphonic"),
            (Mono, "Mono"),
            (Legato, "Legato"),
            (Unison, "Unison"),
        ];
        let strategies = [
            (S::None, "None"),
            (S::Oldest, "Oldest"),
            (S::Quietest, "Quietest"),
            (S::LowestPriority, "Lowest priority"),
            (S::SameNote, "Same note"),
        ];
        let mut stealing = choice(ui, "stealing", "Voice stealing", &self.stealing, strategies)?;
        if matches!(
            performance.stealing_strategy,
            S::Quietest | S::LowestPriority
        ) {
            stealing = stealing.help("Plays as Oldest for now.");
        }
        let mut rows = vec![
            choice(ui, "allocation", "Allocation", &self.allocation, modes)?,
            Property::new(
                "voices",
                "Voices",
                InlineInteger::for_parameter(self.voices.parameter.clone()).key("value"),
            ),
            stealing,
        ];
        if performance.allocation_mode == Unison {
            rows.push(Property::new(
                "detune",
                "Unison detune",
                InlineDecimal::for_parameter(self.detune.parameter.clone())
                    .step(1.0)?
                    .unit("ct")
                    .key("value"),
            ));
            rows.push(self.percent("spread", "Unison spread", &self.spread)?);
        }
        rows.push(switch("own-glide", "Own glide", &self.own_glide).help(
            if performance.glide_override.is_some() {
                "Replaces the project's glide."
            } else {
                "Follows the project's glide."
            },
        ));
        if performance.glide_override.is_some() {
            rows.push(Property::new(
                "glide",
                "Glide time",
                InlineDecimal::for_parameter(self.glide.parameter.clone())
                    .step(0.01)?
                    .unit("s")
                    .key("value"),
            ));
        }
        Ok(vec![PropertyGrid::new(rows).key("instrument-voice")])
    }

    fn play(&self, ui: &impl StateOwner, data: &ProjectCandidate) -> Result<Vec<Element>, Error> {
        let key = |row: &str, label: &str, number: &Number<i64>| {
            Property::new(
                row,
                label.to_owned(),
                InlineInteger::for_parameter(number.parameter.clone())
                    .format(self.formats.key.clone())
                    .key("value"),
            )
        };
        let standard = data.tunings.iter().find(|t| t.id() == data.default_tuning);
        let mut tunings = vec![(
            TuningSelection::ProjectDefault {},
            "Project default".to_owned(),
        )];
        tunings.extend(data.tunings.iter().map(|t| {
            let tuning = TuningSelection::Definition { tuning: t.id() };
            (tuning, t.name().to_owned())
        }));
        let mut tuning = choice(ui, "tuning", "Tuning", &self.tuning, tunings)?;
        if let (TuningSelection::ProjectDefault {}, Some(standard)) =
            (self.tuning.value.get()?, standard)
        {
            tuning = tuning.help(format!("Plays {}.", standard.name()));
        }
        let mut channels = vec![(MidiChannelSelection::Omni {}, "All channels".to_owned())];
        for number in 1..=16 {
            channels.push((
                MidiChannelSelection::Channel(MidiChannel::new(number)?),
                format!("Channel {number}"),
            ));
        }
        Ok(vec![
            PropertyGrid::new([
                Property::new(
                    "transpose",
                    "Transpose",
                    InlineDecimal::for_parameter(self.transpose.parameter.clone())
                        .step(1.0)?
                        .unit("st")
                        .key("value"),
                ),
                Property::new("range", "Key range", {
                    let edit = Rc::clone(&self.edit);
                    super::key_range::slider(
                        ui,
                        self.pair.clone(),
                        self.formats.key.clone(),
                        move |keys| {
                            edit.save(
                                |i| i.performance.key_range,
                                |_, i, range| Ok(set(i, P::KeyRange(range))),
                                keys,
                            )
                        },
                    )?
                }),
                key("lowest-key", "Lowest key", &self.low),
                key("highest-key", "Highest key", &self.high),
                tuning,
                self.percent("velocity-amp", "Velocity to volume", &self.velocity_amp)?,
                self.percent(
                    "velocity-filter",
                    "Velocity to filter",
                    &self.velocity_filter,
                )?
                .help("Affects Multimode Filter modules only."),
                choice(ui, "midi-channel", "MIDI channel", &self.midi, channels)?.help(UNUSED),
                Property::new(
                    "preview-octave",
                    "Preview octave",
                    InlineInteger::for_parameter(self.preview_octave.parameter.clone())
                        .key("value"),
                )
                .help(UNUSED),
            ])
            .key("instrument-play"),
        ])
    }

    fn output(
        &self,
        ui: &impl StateOwner,
        data: &ProjectCandidate,
        instance: &InstrumentInstance,
    ) -> Result<Vec<Element>, Error> {
        use TapPosition::{PostEffects, PostFader, PreEffects, PreFader};
        let trim = |row: &str, label: &str, number: &Number<f32>| -> Result<Property, Error> {
            Ok(Property::new(
                row,
                label.to_owned(),
                InlineDecimal::for_parameter(number.parameter.clone())
                    .step(0.01)?
                    .format(self.formats.decibels.clone())
                    .key("value"),
            ))
        };
        let sources = std::iter::once((None, "None".to_owned()))
            .chain(
                data.instruments
                    .iter()
                    .filter(|other| other.id != instance.id)
                    .map(|other| {
                        (
                            Some(AudioTapOwner::Channel(other.channel.id)),
                            other.name.clone(),
                        )
                    }),
            )
            .chain(data.returns.iter().map(|bus| {
                (
                    Some(AudioTapOwner::Bus(bus.id)),
                    format!("Return · {}", bus.metadata.name),
                )
            }));
        let mut rows = vec![
            self.percent("volume", "Volume", &self.volume)?,
            Property::new(
                "pan",
                "Pan",
                InlineDecimal::for_parameter(self.pan.parameter.clone())
                    .step(0.01)?
                    .format(self.formats.pan.clone())
                    .key("value"),
            ),
            switch("mute", "Mute", &self.mute),
            trim("trim", "Trim", &self.trim)?,
            trim("patch-trim", "Patch trim", &self.patch_trim)?,
            choice(
                ui,
                "oversampling",
                "Oversampling",
                &self.oversampling,
                [
                    (Oversampling::One, "Off"),
                    (Oversampling::Two, "2×"),
                    (Oversampling::Four, "4×"),
                ],
            )?,
            choice(ui, "sidechain", "Sidechain", &self.sidechain, sources)?,
        ];
        if instance.performance.sidechain.is_some() {
            let positions = [
                (PreEffects, "Before effects"),
                (PostEffects, "After effects"),
                (PreFader, "Before fader"),
                (PostFader, "After fader"),
            ];
            rows.push(choice(
                ui,
                "sidechain-tap",
                "Sidechain tap",
                &self.tap,
                positions,
            )?);
        }
        Ok(vec![PropertyGrid::new(rows).key("instrument-output")])
    }

    fn percent(&self, row: &str, label: &str, number: &Number<f32>) -> Result<Property, Error> {
        Ok(Property::new(
            row,
            label.to_owned(),
            InlineDecimal::for_parameter(number.parameter.clone())
                .step(0.01)?
                .format(self.formats.percent.clone())
                .key("value"),
        ))
    }
}

fn categories() -> [(InstrumentCategory, &'static str); 8] {
    use InstrumentCategory::{Arp, Bass, Drums, Fx, Keys, Lead, Pad, Uncategorized};
    [
        (Uncategorized, "Uncategorized"),
        (Drums, "Drums"),
        (Bass, "Bass"),
        (Pad, "Pad"),
        (Lead, "Lead"),
        (Arp, "Arp"),
        (Keys, "Keys"),
        (Fx, "FX"),
    ]
}

fn name(setting: &Setting<String>) -> Property {
    let save = setting.clone();
    let field = TextField::new(setting.value.clone())
        .normalize(|text| match text.trim() {
            "" => Err(InputRejection::new("Enter a name")),
            name => Ok(name.to_owned()),
        })
        .on_save(move |_, value| save.save(value.to_owned()));
    Property::new("name", "Name", field.key("value"))
}

fn text(row: &str, label: &str, setting: &Setting<String>) -> Property {
    let save = setting.clone();
    let field = TextField::new(setting.value.clone())
        .normalize(Ok)
        .on_save(move |_, value| save.save(value.to_owned()));
    Property::new(row, label.to_owned(), field.key("value"))
}

fn area(row: &str, label: &str, setting: &Setting<String>) -> Property {
    let save = setting.clone();
    let field = TextArea::new(setting.value.clone())
        .style(pert_ui::TextStyle::Body)
        .normalize(Ok)
        .on_save(move |_, value| save.save(value.to_owned()));
    Property::new(row, label.to_owned(), field.key("value"))
}

fn switch(row: &str, label: &str, setting: &Setting<bool>) -> Property {
    let save = setting.clone();
    let toggle =
        Toggle::new(setting.value.clone(), String::new()).on_change(move |_, on| save.save(on));
    Property::new(row, label.to_owned(), toggle.key("value"))
}

fn choice<T: Clone + Eq + 'static, L: Into<String>>(
    ui: &impl StateOwner,
    row: &str,
    label: &str,
    setting: &Setting<T>,
    options: impl IntoIterator<Item = (T, L)>,
) -> Result<Property, Error> {
    let save = setting.clone();
    let select = Select::new(
        ui,
        setting.value.clone(),
        options
            .into_iter()
            .map(|(value, label)| Choice::new(value, label)),
    )?
    .on_change(move |_, value| save.save(value.clone()));
    Ok(Property::new(row, label.to_owned(), select.key("value")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refused_key_range_restores_the_slider_without_another_edit() -> Result<(), Error> {
        use pert_ui::{Viewport, testing::Driver};
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(360., 80., 1.)?)?;
        let held = KeyRange::new(key(48)?, key(72)?)?;
        let range = super::super::key_range::interval(held)?;
        let pair = ui.signal(range);
        let attempts = Rc::new(std::cell::Cell::new(0));
        let count = attempts.clone();
        let slider = super::super::key_range::slider(
            &ui,
            pair.clone(),
            Formats::new().key,
            move |proposed| {
                assert_ne!(proposed, held);
                count.set(count.get() + 1);
                Ok(Some(held))
            },
        )?;
        let id = ui.mount_tree(slider)?;
        Driver::new(&mut ui).settle().map_err(|e| e.to_string())?;
        ui.focus(&id)?;
        Driver::new(&mut ui)
            .key(KeyCode::ArrowRight)
            .map_err(|e| e.to_string())?;
        assert_eq!(pair.get()?, range);
        assert_eq!(attempts.get(), 1);
        Ok(())
    }

    #[test]
    fn shown_numbers_are_short_and_tags_are_clean() {
        assert_eq!(decimals(-0.001), "0");
        assert_eq!(decimals(100.0), "100");
        assert_eq!(decimals(12.5), "12.5");
        assert_eq!(tags(" bass, , warm "), ["bass", "warm"]);
    }
}
