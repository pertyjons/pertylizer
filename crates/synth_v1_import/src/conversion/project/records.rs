//! Source record fields with exact object/sequence coordinates and no defaults.
use crate::conversion::source::{JsonPointer, SourceDocument};
use serde::{
    Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fmt, sync::Arc};
const INSTRUMENT: &[&str] = &[
    "id",
    "name",
    "channel",
    "volume",
    "pan",
    "muted",
    "solo",
    "key_range",
    "transpose",
    "oversampling",
    "category",
    "description",
    "color",
    "allocation_mode",
    "stealing_strategy",
    "unison_detune",
    "unison_spread",
    "max_voices",
    "velocity_amp_sensitivity",
    "velocity_filter_sensitivity",
    "sidechain_source_id",
    "patch",
];

const SONG: &[&str] = &[
    "name",
    "author",
    "description",
    "patterns",
    "next_pattern_id",
    "tracks",
    "next_track_id",
    "arrangement",
    "sections",
    "next_section_id",
    "tempo_changes",
    "time_signature_changes",
    "default_tempo",
    "default_time_signature",
    "row_resolution",
    "return_busses",
    "next_return_bus_id",
    "note_graphs",
    "next_note_graph_id",
    "mod_graphs",
    "next_mod_graph_id",
    "transport_loop",
];

const PATTERN: &[&str] = &[
    "id",
    "name",
    "description",
    "length",
    "notes",
    "automation",
    "processors",
    "note_graph",
    "next_note_id",
];
const AUTOMATION_LANE: &[&str] = &["target", "points"];
const AUTOMATION_POINT: &[&str] = &["tick", "value", "curve"];
const MOD_NODE: &[&str] = &[
    "Module",
    "Macro",
    "Transport",
    "MidiCc",
    "AudioTap",
    "Target",
];
const MOD_MACRO: &[&str] = &["name", "value"];
const MOD_TRANSPORT: &[&str] = &["source"];
const MOD_MIDI: &[&str] = &["cc", "channel"];
const MOD_TAP: &[&str] = &["source"];
const MOD_TAP_SOURCE: &[&str] = &["Track", "Master"];
const MOD_TARGET: &[&str] = &["target", "amount", "combine"];
const MOD_EDGE: &[&str] = &["from", "from_port", "to", "to_port"];
const MOD_TARGET_KIND: &[&str] = &["Instrument", "Track", "Global", "Module"];
const MOD_INSTRUMENT_TARGET: &[&str] = &["instrument", "param"];
const MOD_TRACK_TARGET: &[&str] = &["track", "param"];
const MOD_MODULE_TARGET: &[&str] = &["instrument", "module_type", "instance", "param_id"];
const MOD_MODULE: &[&str] = &["module_type", "params", "seed"];
const PATTERN_PLACEMENT: &[&str] = &[
    "pattern_id",
    "track_id",
    "start",
    "transpose",
    "gain",
    "length_override",
    "loop_mode",
];
const RACK_PROCESSOR: &[&str] = &["ScaleQuantize", "Chord", "Arpeggiator", "Humanize"];
const RACK_SCALE: &[&str] = &["root", "mask"];
const RACK_CHORD: &[&str] = &["intervals", "count", "strum", "direction"];
const RACK_ARP: &[&str] = &[
    "mode",
    "rate",
    "octaves",
    "gate",
    "swing",
    "velocity",
    "latch",
    "legato",
    "continuous_phase",
    "custom",
];
const RACK_HUMANIZE: &[&str] = &["velocity", "gate", "seed"];
const RACK_RATE: &[&str] = &["Ticks", "MilliHz"];
const NOTE_NODE: &[&str] = &[
    "Processor",
    "Euclidean",
    "ProbabilityGate",
    "NoteLfo",
    "StepLfo",
    "NoteEnvelope",
    "NoteScriptTransform",
    "NoteDelay",
    "Ratchet",
];
const NOTE_EUCLIDEAN: &[&str] = &[
    "steps", "pulses", "rotation", "step_len", "pitch", "velocity",
];
const NOTE_PROBABILITY: &[&str] = &["probability", "seed"];
const NOTE_LFO: &[&str] = &["shape", "period", "phase", "depth"];
const NOTE_STEPS: &[&str] = &["steps", "step_len"];
const NOTE_ENVELOPE: &[&str] = &["attack", "decay", "peak", "trigger"];
const NOTE_SCRIPT: &[&str] = &["source"];
const NOTE_DELAY: &[&str] = &["delay_ticks", "repeats", "feedback"];
const NOTE_RATCHET: &[&str] = &["sub_ticks", "count", "decay"];
const NOTE_EDGE: &[&str] = &["from", "to", "port", "to_input"];
const NOTE_POSITION: &[&str] = &["x", "y"];
const NOTE_COLOR: &[&str] = &["r", "g", "b"];

const TRACK: &[&str] = &[
    "id",
    "name",
    "description",
    "instrument",
    "volume",
    "pan",
    "mute",
    "solo",
    "color",
    "mode",
    "sends",
];

const RETURN: &[&str] = &[
    "id",
    "name",
    "volume",
    "pan",
    "mute",
    "solo",
    "color",
    "description",
    "sends",
];

const TEMPO_CHANGE: &[&str] = &["tick", "bpm", "ramp"];
const METER_CHANGE: &[&str] = &["tick", "signature"];
const TIME_SIGNATURE: &[&str] = &["numerator", "denominator"];
const TRANSPORT_LOOP: &[&str] = &["start", "end", "enabled"];
const ROW_RESOLUTION: &[&str] = &["rows", "ticks_per_row"];

const SECTION_COLOR: &[&str] = &["red", "green", "blue"];
const SECTION: &[&str] = &["id", "name", "kind", "start", "length", "color"];

const NOTE: &[&str] = &[
    "id",
    "name",
    "description",
    "color",
    "nodes",
    "node_descriptions",
    "connections",
    "node_positions",
];
const PATTERN_NOTE: &[&str] = &[
    "id",
    "start",
    "duration",
    "pitch",
    "velocity",
    "track",
    "legato",
    "glide",
    "expression",
    "ornament",
    "lane",
    "note_graph",
];
const NOTE_GLIDE: &[&str] = &["from", "time", "interp"];
const NOTE_GLIDE_FROM: &[&str] = &["Semitones", "Pitch"];
const NOTE_EXPRESSION: &[&str] = &["vibrato", "accent", "gate", "ghost", "probability"];
const NOTE_VIBRATO: &[&str] = &["depth", "rate", "delay", "shape"];
const NOTE_ORNAMENT: &[&str] = &[
    "count",
    "spacing",
    "spacing_curve",
    "dynamics",
    "placement",
    "pitch_offset",
    "grace_gate",
];

const MOD: &[&str] = &[
    "id",
    "name",
    "scope",
    "assigned_tracks",
    "description",
    "color",
    "nodes",
    "node_descriptions",
    "connections",
    "node_positions",
];
const PATCH: &[&str] = &[
    "name",
    "author",
    "version",
    "description",
    "color",
    "notes",
    "tags",
    "modules",
    "connections",
    "groups",
    "settings",
];
const PATCH_SETTINGS: &[&str] = &[
    "master_volume",
    "bpm",
    "octave_offset",
    "glide_time",
    "canvas_size",
    "effect_chain_order",
];
const MODULE: &[&str] = &[
    "id",
    "type",
    "position",
    "description",
    "parameters",
    "scripts",
];
const CONNECTION: &[&str] = &["from", "to"];
const POSITION: &[&str] = &["x", "y"];
const GROUP: &[&str] = &[
    "id",
    "name",
    "color",
    "members",
    "collapsed",
    "position",
    "exposed_inputs",
    "exposed_outputs",
];
const EXPOSED_PORT: &[&str] = &["label", "module_id", "port"];
const TRACK_SEND: &[&str] = &["target", "level", "pre_fader", "enabled"];
const RETURN_EFFECTS: &[&str] = &["id", "effects"];
const RETURN_SEND: &[&str] = &["target", "level", "enabled"];
const GLOBAL: &[&str] = &[
    "master_volume",
    "octave_offset",
    "glide_time",
    "return_bus_effects",
    "master_effects",
];
const AUTHOR: &[&str] = &["name", "email", "website", "license"];
const PROJECT: &[&str] = &[
    "file_type",
    "version",
    "instruments",
    "active_instrument_id",
    "author",
    "song",
    "global",
];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectRecordKind {
    GroupTemplate,
    Project,
    Song,
    TempoChange,
    MeterChange,
    TimeSignature,
    TransportLoop,
    RowResolution,
    Instrument,
    Pattern,
    AutomationLane,
    AutomationPoint,
    PatternPlacement,
    RackProcessor,
    RackScale,
    RackChord,
    RackArpeggiator,
    RackHumanize,
    RackRate,
    RackUnknown,
    NoteNode,
    NoteEuclidean,
    NoteProbability,
    NoteLfo,
    NoteSteps,
    NoteEnvelope,
    NoteScript,
    NoteDelay,
    NoteRatchet,
    NoteEdge,
    NotePosition,
    NoteColor,
    PatternNote,
    NoteGlide,
    NoteGlideFrom,
    NoteExpression,
    NoteVibrato,
    NoteOrnament,
    Track,
    ReturnBus,
    Section,
    SectionColor,
    NoteGraph,
    ModGraph,
    Patch,
    PatchSettings,
    Module,
    ModModule,
    ModNode,
    ModMacro,
    ModTransport,
    ModMidi,
    ModTap,
    ModTapSource,
    ModTarget,
    ModEdge,
    ModTargetKind,
    ModInstrumentTarget,
    ModTrackTarget,
    ModModuleTarget,
    Connection,
    Position,
    Group,
    ExposedPort,
    TrackSend,
    ReturnSend,
    ReturnEffects,
    Global,
    Author,
}
impl ProjectRecordKind {
    pub(crate) const fn fields(self) -> &'static [&'static str] {
        match self {
            Self::GroupTemplate => &[
                "name",
                "author",
                "description",
                "category",
                "tags",
                "color",
                "modules",
                "connections",
                "exposed_inputs",
                "exposed_outputs",
            ],
            Self::Project => PROJECT,
            Self::Song => SONG,
            Self::TempoChange => TEMPO_CHANGE,
            Self::MeterChange => METER_CHANGE,
            Self::TimeSignature => TIME_SIGNATURE,
            Self::TransportLoop => TRANSPORT_LOOP,
            Self::RowResolution => ROW_RESOLUTION,
            Self::Instrument => INSTRUMENT,
            Self::Pattern => PATTERN,
            Self::AutomationLane => AUTOMATION_LANE,
            Self::AutomationPoint => AUTOMATION_POINT,
            Self::PatternPlacement => PATTERN_PLACEMENT,
            Self::RackProcessor => RACK_PROCESSOR,
            Self::RackScale => RACK_SCALE,
            Self::RackChord => RACK_CHORD,
            Self::RackArpeggiator => RACK_ARP,
            Self::RackHumanize => RACK_HUMANIZE,
            Self::RackRate => RACK_RATE,
            Self::RackUnknown => &[],
            Self::NoteNode => NOTE_NODE,
            Self::NoteEuclidean => NOTE_EUCLIDEAN,
            Self::NoteProbability => NOTE_PROBABILITY,
            Self::NoteLfo => NOTE_LFO,
            Self::NoteSteps => NOTE_STEPS,
            Self::NoteEnvelope => NOTE_ENVELOPE,
            Self::NoteScript => NOTE_SCRIPT,
            Self::NoteDelay => NOTE_DELAY,
            Self::NoteRatchet => NOTE_RATCHET,
            Self::NoteEdge => NOTE_EDGE,
            Self::NotePosition => NOTE_POSITION,
            Self::NoteColor => NOTE_COLOR,
            Self::PatternNote => PATTERN_NOTE,
            Self::NoteGlide => NOTE_GLIDE,
            Self::NoteGlideFrom => NOTE_GLIDE_FROM,
            Self::NoteExpression => NOTE_EXPRESSION,
            Self::NoteVibrato => NOTE_VIBRATO,
            Self::NoteOrnament => NOTE_ORNAMENT,
            Self::Track => TRACK,
            Self::ReturnBus => RETURN,
            Self::Section => SECTION,
            Self::SectionColor => SECTION_COLOR,
            Self::NoteGraph => NOTE,
            Self::ModGraph => MOD,
            Self::Patch => PATCH,
            Self::PatchSettings => PATCH_SETTINGS,
            Self::Module => MODULE,
            Self::ModModule => MOD_MODULE,
            Self::ModNode => MOD_NODE,
            Self::ModMacro => MOD_MACRO,
            Self::ModTransport => MOD_TRANSPORT,
            Self::ModMidi => MOD_MIDI,
            Self::ModTap => MOD_TAP,
            Self::ModTapSource => MOD_TAP_SOURCE,
            Self::ModTarget => MOD_TARGET,
            Self::ModEdge => MOD_EDGE,
            Self::ModTargetKind => MOD_TARGET_KIND,
            Self::ModInstrumentTarget => MOD_INSTRUMENT_TARGET,
            Self::ModTrackTarget => MOD_TRACK_TARGET,
            Self::ModModuleTarget => MOD_MODULE_TARGET,
            Self::Connection => CONNECTION,
            Self::Position => POSITION,
            Self::Group => GROUP,
            Self::ExposedPort => EXPOSED_PORT,
            Self::TrackSend => TRACK_SEND,
            Self::ReturnSend => RETURN_SEND,
            Self::ReturnEffects => RETURN_EFFECTS,
            Self::Global => GLOBAL,
            Self::Author => AUTHOR,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceRecordShape {
    Object,
    Sequence,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SourceRecordFieldCount(usize);
impl SourceRecordFieldCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, thiserror::Error)]
pub enum SourceRecordError {
    #[error("a standalone source cannot be interpreted as a project root")]
    ProjectSourceRequired,
    #[error("source record does not exist")]
    Missing,
    #[error("source value is not an object or positional record")]
    Shape,
    #[error("source record exceeds its trusted field limit")]
    Limit,
    #[error("field is not declared by this source record profile")]
    Field,
    #[error("record fields do not agree with their immutable source index")]
    Context,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug)]
#[must_use]
pub struct SourceRecordField<'a> {
    path: &'a JsonPointer,
    raw: &'a str,
}
impl SourceRecordField<'_> {
    /// Only an admitted typed enum and its single null payload can provide a
    /// unit-variant child coordinate; arbitrary object descendants are excluded.
    pub(crate) fn unit_variant_path<T: serde::de::DeserializeOwned>(&self) -> Option<JsonPointer> {
        if !self.raw().starts_with('{') || serde_json::from_str::<T>(self.raw()).is_err() {
            return None;
        }
        struct UnitTag(String);
        impl<'de> serde::Deserialize<'de> for UnitTag {
            fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
                struct Visitor;
                impl<'de> serde::de::Visitor<'de> for Visitor {
                    type Value = UnitTag;
                    fn expecting(
                        &self,
                        formatter: &mut std::fmt::Formatter<'_>,
                    ) -> std::fmt::Result {
                        formatter.write_str("one source unit variant")
                    }
                    fn visit_enum<A: serde::de::EnumAccess<'de>>(
                        self,
                        value: A,
                    ) -> Result<Self::Value, A::Error> {
                        let (tag, payload) = value.variant::<String>()?;
                        serde::de::VariantAccess::unit_variant(payload)?;
                        Ok(UnitTag(tag))
                    }
                }
                deserializer.deserialize_enum("SourceUnitVariant", &[], Visitor)
            }
        }
        let tag = serde_json::from_str::<UnitTag>(self.raw()).ok()?;
        Some(self.path().member(&tag.0))
    }

    pub const fn path(&self) -> &JsonPointer {
        self.path
    }
    pub const fn raw(&self) -> &str {
        self.raw
    }
}
/// Raw record interpretation only: partial records stay partial. Parent validity,
/// missing-field defaults, field domains and native projection are not inferred.
#[derive(Debug)]
#[must_use]
pub struct ProjectSourceRecord {
    source: Arc<SourceDocument>,
    path: JsonPointer,
    kind: ProjectRecordKind,
    shape: SourceRecordShape,
    fields: BTreeMap<&'static str, JsonPointer>,
    unknown: Vec<JsonPointer>,
}
impl ProjectSourceRecord {
    pub fn capture(
        source: Arc<SourceDocument>,
        path: JsonPointer,
        kind: ProjectRecordKind,
        limit: SourceRecordFieldCount,
    ) -> Result<Self, SourceRecordError> {
        if kind == ProjectRecordKind::Project
            && source.kind() != crate::conversion::source::ConversionSourceKind::Project
        {
            return Err(SourceRecordError::ProjectSourceRequired);
        }
        let raw = source.value(&path).ok_or(SourceRecordError::Missing)?;
        let shape = match raw.as_bytes().first() {
            Some(b'{') => SourceRecordShape::Object,
            Some(b'[') => SourceRecordShape::Sequence,
            _ => return Err(SourceRecordError::Shape),
        };
        let mut names = RecordMembers {
            limit: limit.get(),
            exceeded: false,
        };
        let mut reader = serde_json::Deserializer::from_str(raw);
        let entries = reader.deserialize_any(&mut names);
        if names.exceeded {
            return Err(SourceRecordError::Limit);
        }
        let entries = entries?;
        reader.end()?;
        let mut fields = BTreeMap::new();
        let mut unknown = Vec::new();
        for (index, name) in entries.into_iter().enumerate() {
            let (field, path) = match name {
                Some(name) => (
                    kind.fields().iter().find(|field| **field == name).copied(),
                    path.member(&name),
                ),
                None => (
                    kind.fields().get(index).copied(),
                    path.member(&index.to_string()),
                ),
            };
            if source.value(&path).is_none() {
                return Err(SourceRecordError::Context);
            }
            if let Some(field) = field {
                if fields.insert(field, path).is_some() {
                    return Err(SourceRecordError::Context);
                }
            } else {
                unknown.push(path);
            }
        }
        Ok(Self {
            source,
            path,
            kind,
            shape,
            fields,
            unknown,
        })
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn kind(&self) -> ProjectRecordKind {
        self.kind
    }
    pub const fn shape(&self) -> SourceRecordShape {
        self.shape
    }
    pub fn field(&self, name: &str) -> Result<Option<SourceRecordField<'_>>, SourceRecordError> {
        if !self.kind.fields().contains(&name) {
            return Err(SourceRecordError::Field);
        }
        self.fields
            .get(name)
            .map(|path| {
                let raw = self.source.value(path).ok_or(SourceRecordError::Context)?;
                Ok(SourceRecordField { path, raw })
            })
            .transpose()
    }
    pub(crate) fn is_empty(&self) -> bool {
        self.fields.is_empty() && self.unknown.is_empty()
    }
    pub fn unknown_fields(&self) -> impl Iterator<Item = &JsonPointer> {
        self.unknown.iter()
    }
}
struct RecordMembers {
    limit: usize,
    exceeded: bool,
}
impl<'de> Visitor<'de> for &mut RecordMembers {
    type Value = Vec<Option<String>>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bounded source record")
    }
    fn visit_map<A: MapAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut fields = Vec::new();
        while let Some(name) = access.next_key::<String>()? {
            if fields.len() >= self.limit {
                self.exceeded = true;
                return Err(de::Error::custom("source field limit"));
            }
            let _raw: &RawValue = access.next_value()?;
            fields.push(Some(name));
        }
        Ok(fields)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut access: A) -> Result<Self::Value, A::Error> {
        let mut fields = Vec::new();
        while let Some(_raw) = access.next_element::<&RawValue>()? {
            if fields.len() >= self.limit {
                self.exceeded = true;
                return Err(de::Error::custom("source field limit"));
            }
            fields.push(None);
        }
        Ok(fields)
    }
}

/// Borrow fields only from an already admitted SourceDocument value. The source
/// value/payload budgets bound object members and sequence tails before this
/// view is built. No values or source coordinates are rewritten.
pub(crate) fn graph_record_fields(
    text: &str,
    kind: ProjectRecordKind,
) -> Option<BTreeMap<String, &RawValue>> {
    if text.starts_with('{') {
        serde_json::from_str(text).ok()
    } else if text.starts_with('[') {
        let values: Vec<&RawValue> = serde_json::from_str(text).ok()?;
        Some(
            values
                .into_iter()
                .enumerate()
                .map(|(index, value)| {
                    (
                        kind.fields()
                            .get(index)
                            .map_or_else(|| index.to_string(), |name| (*name).to_owned()),
                        value,
                    )
                })
                .collect(),
        )
    } else {
        None
    }
}
/// Lookup coordinate, which may be missing. Reporting a missing positional
/// member must instead anchor at the containing record (graph_field_anchor).
pub(crate) fn graph_field_path(
    source: &SourceDocument,
    path: &JsonPointer,
    kind: ProjectRecordKind,
    field: &str,
) -> JsonPointer {
    if source.value(path).is_some_and(|raw| raw.starts_with('['))
        && let Some(index) = kind.fields().iter().position(|name| *name == field)
    {
        return path.member(&index.to_string());
    }
    path.member(field)
}
/// Use the admitted graph record coordinate without rebuilding or rewriting it.
pub(crate) fn graph_unit_variant_path<T: serde::de::DeserializeOwned>(
    source: &SourceDocument,
    record: &JsonPointer,
    kind: ProjectRecordKind,
    key: &str,
) -> Option<JsonPointer> {
    let path = graph_field_path(source, record, kind, key);
    SourceRecordField {
        path: &path,
        raw: source.value(&path)?,
    }
    .unit_variant_path::<T>()
}

pub(crate) fn graph_field_anchor(
    source: &SourceDocument,
    path: &JsonPointer,
    kind: ProjectRecordKind,
    field: &str,
) -> JsonPointer {
    let member = graph_field_path(source, path, kind, field);
    if source.value(&member).is_none() && source.value(path).is_some_and(|raw| raw.starts_with('['))
    {
        path.clone()
    } else {
        member
    }
}
