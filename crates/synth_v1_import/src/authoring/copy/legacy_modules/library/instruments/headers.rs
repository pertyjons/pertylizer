use super::*;
use serde::{Deserialize, Serialize};
use synth_core::{BipolarValue, MidiChannel, MidiNote, NormalizedValue, VoiceCount};
use synth_project_v2::{
    document::{
        AllocationMode, InstrumentCategory, MidiChannelSelection, Oversampling, StealingStrategy,
    },
    sampling::{KeyRange, UnitValue},
    tuning::TuningSelection,
    values::{AuthoredCents, LinearGain, Pan, Transpose, VoiceLimit},
};
#[derive(Deserialize)]
enum Mode {
    Polyphonic,
    Mono,
    Legato,
    Unison,
}
#[derive(Deserialize)]
enum Stealing {
    None,
    Oldest,
    Quietest,
    LowestPriority,
    SameNote,
}
fn scalar(entry: &SavedLegacyInstrument, key: &str, default: &str) -> Result<f32> {
    crate::legacy_json::parse_legacy_scalar(entry.field(key).unwrap_or(default))
        .map_err(|e| field(entry.source(), key, e.to_string()))
}
fn record<T: Serialize>(
    entry: &SavedLegacyInstrument,
    rows: &mut Vec<LegacyInstrumentFieldResolution>,
    key: &'static str,
    value: &T,
    disposition: LegacyInstrumentFieldDisposition,
) -> Result<()> {
    rows.push(LegacyInstrumentFieldResolution {
        key,
        raw: entry.field(key).map(str::to_owned),
        projected: serde_json::to_string(value)
            .map_err(|e| field(entry.source(), key, e.to_string()))?,
        disposition: if disposition == LegacyInstrumentFieldDisposition::NativeDefault {
            disposition
        } else if entry.field(key).is_none() {
            LegacyInstrumentFieldDisposition::Defaulted
        } else {
            disposition
        },
    });
    Ok(())
}
fn normalized(
    entry: &SavedLegacyInstrument,
    rows: &mut Vec<LegacyInstrumentFieldResolution>,
    key: &'static str,
    default: &str,
) -> Result<UnitValue> {
    let value = UnitValue::try_from(NormalizedValue::new(scalar(entry, key, default)?).as_f32())
        .map_err(|e| field(entry.source(), key, e.to_string()))?;
    record(
        entry,
        rows,
        key,
        &value,
        if key == "velocity_filter_sensitivity" && value.as_normalized().as_f32() != 0.0 {
            LegacyInstrumentFieldDisposition::NativeFilterVelocityResponse
        } else {
            LegacyInstrumentFieldDisposition::InterpretedV1
        },
    )?;
    Ok(value)
}
fn category(value: u8) -> InstrumentCategory {
    match value {
        1 => InstrumentCategory::Drums,
        2 => InstrumentCategory::Bass,
        3 => InstrumentCategory::Pad,
        4 => InstrumentCategory::Lead,
        5 => InstrumentCategory::Arp,
        6 => InstrumentCategory::Keys,
        7 => InstrumentCategory::Fx,
        _ => InstrumentCategory::Uncategorized,
    }
}
pub(super) fn prepare(
    entry: &SavedLegacyInstrument,
    binding: LegacyInstrumentBinding,
    limits: LegacyInstrumentImportLimits,
) -> Result<(InstrumentInstance, LegacyInstrumentReport)> {
    let source = entry.source();
    let sidechain: Option<LegacyId> = entry.read("sidechain_source_id", "null")?;
    if sidechain.is_some() {
        return Err(field(
            source,
            "sidechain_source_id",
            "previous-callback sidechain timing is not qualified for ordinary import",
        ));
    }
    let groups = groups::parse(entry)?;
    let metadata =
        SavedPatchMetadata::parse(binding.instance, &entry.metadata_text()?, limits.metadata)
            .map_err(|e| field(source, "patch.metadata", e.to_string()))?;
    let settings = SavedEmbeddedPatchSettings::parse(
        binding.instance,
        entry.patch("settings"),
        limits.settings,
    )
    .map_err(|e| field(source, "patch.settings", e.to_string()))?;
    let mut rows = Vec::new();
    use LegacyInstrumentFieldDisposition::{
        InterpretedV1, RemappedIdentity, RemovedSession, Retained,
    };
    record(entry, &mut rows, "id", &binding.instance, RemappedIdentity)?;
    let name: String = entry.read("name", "\"\"")?;
    record(entry, &mut rows, "name", &name, Retained)?;
    let description: String = entry.read("description", "\"\"")?;
    record(entry, &mut rows, "description", &description, Retained)?;
    let raw_channel: u8 = entry.read("channel", "0")?;
    let channel = if raw_channel == 0 {
        MidiChannelSelection::Omni {}
    } else {
        let clamped = MidiChannel::new(raw_channel).as_u8();
        MidiChannelSelection::Channel(
            synth_core_v2::MidiChannel::new(clamped)
                .map_err(|e| field(source, "channel", e.to_string()))?,
        )
    };
    record(entry, &mut rows, "channel", &channel, InterpretedV1)?;
    let volume: UnitValue =
        crate::legacy_json::parse_legacy_value(entry.field("volume").unwrap_or("1.0"))
            .map_err(|e| field(source, "volume", e.to_string()))?;
    record(entry, &mut rows, "volume", &volume, Retained)?;
    let pan = Pan::try_from(BipolarValue::new(scalar(entry, "pan", "0.0")?).as_f32())
        .map_err(|e| field(source, "pan", e.to_string()))?;
    record(entry, &mut rows, "pan", &pan, InterpretedV1)?;
    let mute: bool = entry.read("muted", "false")?;
    record(entry, &mut rows, "muted", &mute, Retained)?;
    let _solo: bool = entry.read("solo", "false")?;
    record(
        entry,
        &mut rows,
        "solo",
        &Option::<bool>::None,
        RemovedSession,
    )?;
    let raw_range: [u8; 2] = entry.read("key_range", "[0,127]")?;
    let a = synth_core_v2::MidiNote::new(MidiNote::new(raw_range[0]).as_u8())
        .map_err(|e| field(source, "key_range", e.to_string()))?;
    let b = synth_core_v2::MidiNote::new(MidiNote::new(raw_range[1]).as_u8())
        .map_err(|e| field(source, "key_range", e.to_string()))?;
    let (low, high) = if a.as_u8() <= b.as_u8() {
        (a, b)
    } else {
        (b, a)
    };
    let key_range =
        KeyRange::new(low, high).map_err(|e| field(source, "key_range", e.to_string()))?;
    record(entry, &mut rows, "key_range", &key_range, InterpretedV1)?;
    let transpose_raw = synth_core_v2::Semitones::new(scalar(entry, "transpose", "0.0")?)
        .map_err(|e| field(source, "transpose", e.to_string()))?;
    let transpose = Transpose::try_from(transpose_raw)
        .map_err(|e| field(source, "transpose", e.to_string()))?;
    record(entry, &mut rows, "transpose", &transpose, Retained)?;
    let code: u8 = entry.read("oversampling", "1")?;
    let oversampling = match code {
        2 => Oversampling::Two,
        4 => Oversampling::Four,
        _ => Oversampling::One,
    };
    record(
        entry,
        &mut rows,
        "oversampling",
        &oversampling,
        InterpretedV1,
    )?;
    let category = category(entry.read("category", "0")?);
    record(entry, &mut rows, "category", &category, InterpretedV1)?;
    let mode = match entry.read::<Mode>("allocation_mode", "\"Polyphonic\"")? {
        Mode::Polyphonic => AllocationMode::Polyphonic,
        Mode::Mono => AllocationMode::Mono,
        Mode::Legato => AllocationMode::Legato,
        Mode::Unison => AllocationMode::Unison,
    };
    record(entry, &mut rows, "allocation_mode", &mode, InterpretedV1)?;
    let stealing = match entry.read::<Stealing>("stealing_strategy", "\"Oldest\"")? {
        Stealing::None => StealingStrategy::None,
        Stealing::Oldest => StealingStrategy::Oldest,
        Stealing::Quietest => StealingStrategy::Quietest,
        Stealing::LowestPriority => StealingStrategy::LowestPriority,
        Stealing::SameNote => StealingStrategy::SameNote,
    };
    record(
        entry,
        &mut rows,
        "stealing_strategy",
        &stealing,
        InterpretedV1,
    )?;
    let detune_raw = synth_core_v2::Cents::new(scalar(entry, "unison_detune", "10.0")?)
        .map_err(|e| field(source, "unison_detune", e.to_string()))?;
    let detune = AuthoredCents::try_from(detune_raw)
        .map_err(|e| field(source, "unison_detune", e.to_string()))?;
    record(entry, &mut rows, "unison_detune", &detune, Retained)?;
    let spread = normalized(entry, &mut rows, "unison_spread", "0.0")?;
    let voices: VoiceCount = entry.read("max_voices", "8")?;
    let voices = VoiceLimit::try_from(u32::from(voices.as_u8()))
        .map_err(|e| field(source, "max_voices", e.to_string()))?;
    record(entry, &mut rows, "max_voices", &voices, InterpretedV1)?;
    let velocity_amp = normalized(entry, &mut rows, "velocity_amp_sensitivity", "1.0")?;
    let velocity_filter = normalized(entry, &mut rows, "velocity_filter_sensitivity", "0.0")?;
    record(
        entry,
        &mut rows,
        "sidechain_source_id",
        &Option::<LegacyId>::None,
        Retained,
    )?;
    let color: Option<String> = entry.read("color", "null")?;
    let color = match color.as_deref() {
        None | Some("") => None,
        Some(value) => Some(
            crate::authoring::saved_metadata::color(binding.instance, value)
                .map_err(|e| field(source, "color", e.to_string()))?,
        ),
    };
    record(entry, &mut rows, "color", &color, InterpretedV1)?;
    record(entry, &mut rows, "patch", &binding.patch, RemappedIdentity)?;
    let unity = LinearGain::try_from(synth_core_v2::Gain::UNITY)
        .map_err(|e| field(source, "trim", e.to_string()))?;
    record(
        entry,
        &mut rows,
        "instance.trim",
        &unity,
        LegacyInstrumentFieldDisposition::NativeDefault,
    )?;
    record(
        entry,
        &mut rows,
        "patch.output_trim",
        &unity,
        LegacyInstrumentFieldDisposition::NativeDefault,
    )?;
    record(
        entry,
        &mut rows,
        "performance.tuning",
        &TuningSelection::ProjectDefault {},
        LegacyInstrumentFieldDisposition::NativeDefault,
    )?;
    record(
        entry,
        &mut rows,
        "performance.glide_override",
        &Option::<synth_project_v2::values::GlideTime>::None,
        LegacyInstrumentFieldDisposition::NativeDefault,
    )?;
    let instrument = InstrumentInstance {
        id: binding.instance,
        name,
        description,
        category,
        color,
        trim: unity,
        performance: PerformanceSettings {
            midi_channel: channel,
            key_range,
            transpose,
            max_voices: voices,
            allocation_mode: mode,
            stealing_strategy: stealing,
            oversampling,
            unison_detune: detune,
            unison_spread: spread,
            velocity_amp_sensitivity: velocity_amp,
            velocity_filter_sensitivity: velocity_filter,
            tuning: TuningSelection::ProjectDefault {},
            preview_octave: settings.preview_octave(),
            glide_override: None,
            sidechain: None,
        },
        patch: PatchDefinition {
            id: binding.patch,
            metadata: metadata.metadata().clone(),
            graph: GraphDefinition {
                id: binding.voice,
                nodes: Vec::new(),
                edges: Vec::new(),
                output: None,
            },
            output_trim: unity,
        },
        channel: ChannelStrip {
            id: binding.channel,
            mix: ChannelMix { volume, pan, mute },
            inserts: GraphDefinition {
                id: binding.effects,
                nodes: Vec::new(),
                edges: Vec::new(),
                output: None,
            },
            insert_order: Vec::new(),
        },
    };
    Ok((
        instrument,
        LegacyInstrumentReport {
            binding,
            index: entry.index(),
            fields: rows,
            metadata,
            settings,
            groups,
        },
    ))
}
