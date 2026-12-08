//! Actual V1 record-sequence admission and source owner coordinates.
use pertylizer::{
    patch::{Author, InstrumentState, Patch, PatchSettings, parse_hex_rgba},
    project::{GlobalProjectState, ProjectFile},
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use std::sync::Arc;
use synth_project_v2::{
    authoring::AllocationAuthority,
    format::FormatReadLimits,
    identity::{AllocationState, ProjectNamespace},
};
use synth_sequencer::{
    ArrangementSection, Duration, ModGraph, ModGraphId, NoteGraph, NoteGraphId, Pattern, PatternId,
    ReturnBus, ReturnBusId, SectionId, SectionKind, SequencerTrack, Song, Tick, TrackId,
};
use synth_v1_import::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyTrackCount,
                song::{LegacySectionCount, timeline::LegacyPatternCount},
            },
        },
        copy::legacy_modules::{
            connections::LegacyConnectionCount, effects::LegacyEffectOrderCount,
        },
        saved_metadata::SavedMetadataTagCount,
        saved_mod_pool::LegacyModGraphCount,
        saved_modules::SavedModuleCount,
        saved_note_pool::LegacyNotePoolGraphCount,
    },
    conversion::{catalogue::Catalogue, graph_parts::*, project::*, source::*},
};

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
const MODULE_FIELDS: &[&str] = &[
    "id",
    "type",
    "position",
    "description",
    "parameters",
    "scripts",
];
const CONNECTION_FIELDS: &[&str] = &["from", "to"];
const POSITION_FIELDS: &[&str] = &["x", "y"];
const GROUP_FIELDS: &[&str] = &[
    "id",
    "name",
    "color",
    "members",
    "collapsed",
    "position",
    "exposed_inputs",
    "exposed_outputs",
];
const EXPOSED_PORT_FIELDS: &[&str] = &["label", "module_id", "port"];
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

fn record_fields(
    source: &Arc<SourceDocument>,
    path: &str,
    kind: ProjectRecordKind,
    layout: &[&str],
    expected: &Value,
) {
    let record = ProjectSourceRecord::capture(
        Arc::clone(source),
        JsonPointer::parse(path.to_owned()).unwrap(),
        kind,
        SourceRecordFieldCount::new(layout.len()),
    )
    .unwrap();
    assert_eq!(record.unknown_fields().count(), 0);
    for (index, name) in layout.iter().enumerate() {
        let field = record.field(name).unwrap();
        let (coordinate, value) = if let Some(sequence) = expected.as_array() {
            assert_eq!(record.shape(), SourceRecordShape::Sequence);
            (index.to_string(), Some(&sequence[index]))
        } else {
            assert_eq!(record.shape(), SourceRecordShape::Object);
            ((*name).to_owned(), expected.get(*name))
        };
        match value {
            Some(value) => {
                let field = field.unwrap();
                assert_eq!(field.path().as_str(), format!("{path}/{coordinate}"));
                assert_eq!(field.raw(), serde_json::to_string(value).unwrap());
            }
            None => assert!(field.is_none()),
        }
    }
}

fn project_record_fields(census: &ProjectOwnerCensus, root: &Value) {
    let source = census.source();
    record_fields(source, "", ProjectRecordKind::Project, PROJECT, root);
    record_fields(
        source,
        "/song",
        ProjectRecordKind::Song,
        SONG,
        &root["song"],
    );
    record_fields(
        source,
        "/instruments/0",
        ProjectRecordKind::Instrument,
        INSTRUMENT,
        &root["instruments"][0],
    );
    record_fields(
        source,
        "/instruments/0/21",
        ProjectRecordKind::Patch,
        PATCH,
        &root["instruments"][0][21],
    );
    record_fields(
        source,
        "/instruments/0/21/10",
        ProjectRecordKind::PatchSettings,
        PATCH_SETTINGS,
        &root["instruments"][0][21][10],
    );
    record_fields(
        source,
        "/author",
        ProjectRecordKind::Author,
        AUTHOR,
        &root["author"],
    );
    record_fields(
        source,
        "/global",
        ProjectRecordKind::Global,
        GLOBAL,
        &root["global"],
    );
    for (index, kind, layout) in [
        (3, ProjectRecordKind::Pattern, PATTERN),
        (5, ProjectRecordKind::Track, TRACK),
        (8, ProjectRecordKind::Section, SECTION),
        (15, ProjectRecordKind::ReturnBus, RETURN),
        (17, ProjectRecordKind::NoteGraph, NOTE),
        (19, ProjectRecordKind::ModGraph, MOD),
    ] {
        record_fields(
            source,
            &format!("/song/{index}/0"),
            kind,
            layout,
            &root["song"][index][0],
        );
    }
}

// This deliberately narrow declaration guard complements actual deserialization:
// equal-valued fields cannot conceal a shared swap in the two layout tables.
// Unsupported field-body syntax/address rules are rejected. Container attributes
// and custom deserializers require independent source review: this guard asserts
// declaration order, not the complete deserializer behavior.
fn declaration_fields<'a>(source: &'a str, declaration: &str) -> Vec<&'a str> {
    assert_eq!(source.matches(declaration).count(), 1);
    let body = source.split_once(declaration).unwrap().1;
    let mut skipped = false;
    let mut fields = Vec::new();
    let mut closed = false;
    for line in body.lines().map(str::trim) {
        if line == "}" {
            closed = true;
            break;
        }
        if line.is_empty() || line.starts_with("//") {
            continue;
        }
        if line.starts_with("#[") {
            assert!(
                line.ends_with(']'),
                "unqualified multiline attribute: {line}"
            );
            assert!(
                ![
                    "rename",
                    "alias",
                    "flatten",
                    "skip_deserializing",
                    "skip_serializing)"
                ]
                .iter()
                .any(|rule| line.contains(rule)),
                "unqualified field rule: {line}"
            );
            if line == "#[serde(skip)]" {
                skipped = true;
            } else {
                assert!(!line.contains("skip)"), "unqualified skip rule: {line}");
            }
            continue;
        }
        let field = line
            .strip_prefix("pub(crate) ")
            .or_else(|| line.strip_prefix("pub "))
            .unwrap_or(line);
        let (name, _) = field.split_once(':').expect("named field declaration");
        assert!(
            !name.is_empty()
                && name
                    .bytes()
                    .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
        );
        assert!(field.ends_with(','), "unqualified multiline field: {line}");
        if !skipped {
            fields.push(name);
        }
        skipped = false;
    }
    assert!(closed);
    assert!(!skipped);
    fields
}
fn source_declaration_layouts() {
    const PATCH_SOURCE: &str = include_str!("../../src/patch.rs");
    assert!(PATCH_SOURCE.contains("pub enum ParamValue {\n    Bool(bool),\n    Int(i32),\n    Float(f32),\n    Choice(String),\n    SampleId { sample_id: u64 },\n}"));
    const PROJECT_SOURCE: &str = include_str!("../../src/project.rs");
    const SONG_SOURCE: &str = include_str!("../../../synth_sequencer/src/song.rs");
    const TRACK_SOURCE: &str = include_str!("../../../synth_sequencer/src/track.rs");
    for (source, declaration, layout) in [
        (PATCH_SOURCE, "struct Raw {", INSTRUMENT),
        (PATCH_SOURCE, "pub struct Patch {", PATCH),
        (PATCH_SOURCE, "pub struct PatchSettings {", PATCH_SETTINGS),
        (
            PATCH_SOURCE,
            "pub struct ConnectionState {",
            CONNECTION_FIELDS,
        ),
        (PATCH_SOURCE, "pub struct Position {", POSITION_FIELDS),
        (PATCH_SOURCE, "pub struct ModuleGroupState {", GROUP_FIELDS),
        (
            PATCH_SOURCE,
            "pub struct ExposedPortState {",
            EXPOSED_PORT_FIELDS,
        ),
        (PATCH_SOURCE, "pub struct Author {", AUTHOR),
        (PROJECT_SOURCE, "pub struct ProjectFile {", PROJECT),
        (PROJECT_SOURCE, "pub struct GlobalProjectState {", GLOBAL),
        (SONG_SOURCE, "pub struct Song {", SONG),
        (SONG_SOURCE, "pub struct ArrangementSection {", SECTION),
        (TRACK_SOURCE, "pub struct SequencerTrack {", TRACK),
        (TRACK_SOURCE, "pub struct ReturnBus {", RETURN),
        (
            include_str!("../../../synth_sequencer/src/pattern.rs"),
            "pub struct Pattern {",
            PATTERN,
        ),
        (
            include_str!("../../../synth_sequencer/src/note_graph.rs"),
            "pub struct NoteGraph {",
            NOTE,
        ),
        (
            include_str!("../../../synth_sequencer/src/mod_grid.rs"),
            "pub struct ModGraph {",
            MOD,
        ),
    ] {
        assert_eq!(
            declaration_fields(source, declaration),
            layout,
            "{declaration}"
        );
    }
    // ModuleState has one explicitly qualified field rename. All other
    // redirection/body restrictions stay with declaration_fields.
    let rename = "#[serde(rename = \"type\")]";
    assert_eq!(PATCH_SOURCE.matches(rename).count(), 1);
    let without_rename = PATCH_SOURCE.replace(rename, "");
    let declared: Vec<_> = declaration_fields(&without_rename, "pub struct ModuleState {")
        .into_iter()
        .map(|name| if name == "module_type" { "type" } else { name })
        .collect();
    assert_eq!(declared, MODULE_FIELDS);
    // Both of the review's shared-table swap falsifiers fail this independent
    // declaration check even when every affected fixture value is equal.
    for (source, declaration, layout, first, second) in [
        (TRACK_SOURCE, "pub struct SequencerTrack {", TRACK, 6, 7),
        (
            include_str!("../../../synth_sequencer/src/pattern.rs"),
            "pub struct Pattern {",
            PATTERN,
            4,
            5,
        ),
    ] {
        let mut swapped = layout.to_vec();
        swapped.swap(first, second);
        assert_ne!(declaration_fields(source, declaration), swapped);
    }
}

fn omitted(key: &str) -> Value {
    match key {
        "description" => json!(""),
        "color"
        | "note_graph"
        | "sidechain_source_id"
        | "transport_loop"
        | "bpm"
        | "canvas_size" => Value::Null,
        "sections" | "return_busses" | "note_graphs" | "mod_graphs" | "assigned_tracks"
        | "sends" | "groups" | "return_bus_effects" | "master_effects" | "effect_chain_order" => {
            json!([])
        }
        "node_descriptions" | "node_positions" | "scripts" => json!({}),
        _ => panic!("unqualified omitted V1 field {key}"),
    }
}
fn sequence<T: Serialize + DeserializeOwned>(value: T, layout: &[&str]) -> Value {
    let expected = serde_json::to_value(&value).unwrap();
    let mut fields = expected.as_object().unwrap().clone();
    let sequence = Value::Array(
        layout
            .iter()
            .map(|key| fields.remove(*key).unwrap_or_else(|| omitted(key)))
            .collect(),
    );
    assert!(fields.is_empty(), "unqualified V1 fields: {fields:?}");
    let actual: T = serde_json::from_value(sequence.clone()).unwrap();
    assert_eq!(serde_json::to_value(actual).unwrap(), expected);
    sequence
}
fn owner_rows() -> (Value, Vec<(&'static str, usize, Value)>) {
    let instrument: InstrumentState = serde_json::from_value(json!({
        "id":0,"name":"Source instrument","channel":0,"volume":1.0,"pan":0.0,
        "muted":true,"solo":false,"patch":Patch::new("Source patch"),
    }))
    .unwrap();
    let instrument = sequence(instrument, INSTRUMENT);
    let mut track = SequencerTrack::new(TrackId(5), "Source track");
    track.mute = true;
    let mut return_bus = ReturnBus::new(ReturnBusId(15), "Source return");
    return_bus.mute = true;
    let rows = vec![
        (
            "patterns",
            3,
            sequence(Pattern::new(PatternId(3), Duration(960)), PATTERN),
        ),
        ("tracks", 5, sequence(track, TRACK)),
        (
            "sections",
            8,
            sequence(
                ArrangementSection::new(
                    SectionId(8),
                    "Source section",
                    SectionKind::Intro,
                    Tick(0),
                    Duration(960),
                ),
                SECTION,
            ),
        ),
        ("return_busses", 15, sequence(return_bus, RETURN)),
        (
            "note_graphs",
            17,
            sequence(NoteGraph::new(NoteGraphId(17), "Source notes"), NOTE),
        ),
        (
            "mod_graphs",
            19,
            sequence(ModGraph::new(ModGraphId(19), "Source modulation"), MOD),
        ),
    ];
    (instrument, rows)
}
fn census(value: &Value) -> ProjectOwnerCensus {
    let source = Arc::new(
        SourceDocument::decode(
            Arc::from(serde_json::to_string(value).unwrap()),
            SourceLimits {
                envelope: FormatReadLimits::DEFAULT,
                values: JsonValueCount::new(20_000),
                pointer_bytes: JsonPointerBytes::new(2_000_000),
            },
        )
        .unwrap(),
    );
    ProjectOwnerCensus::capture(
        source,
        ProjectCensusLimits {
            instruments: LegacyInstrumentCount::new(100),
            tracks: LegacyTrackCount::new(100),
            patterns: LegacyPatternCount::new(100),
            returns: LegacyReturnCount::new(100),
            sections: LegacySectionCount::new(100),
            note_graphs: LegacyNotePoolGraphCount::new(100),
            mod_graphs: LegacyModGraphCount::new(100),
            total: ProjectOwnerCount::new(700),
        },
    )
    .unwrap()
}
fn patch_metadata_source_control(root: &Value) {
    let actual: ProjectFile = serde_json::from_value(root.clone()).unwrap();
    let source_patch = &actual.instruments[0].patch;
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([43; 16])));
    let reserved = reserve_project_owners(census(root), authority.begin(), &authority).unwrap();
    let converted = convert_instrument_patch_metadata(
        reserved.owners(),
        reserved.allocation_batch(),
        &authority,
        actual.instruments[0].id,
        PatchMetadataLimits {
            fields: SourceRecordFieldCount::new(50),
            tags: SavedMetadataTagCount::new(100),
        },
    )
    .unwrap();
    let metadata = converted.metadata();
    assert_eq!(metadata.name, source_patch.name);
    assert_eq!(metadata.version, source_patch.version);
    assert_eq!(metadata.description, source_patch.description);
    assert_eq!(metadata.notes, source_patch.notes);
    assert_eq!(metadata.tags, source_patch.tags);
    match (&metadata.author, &source_patch.author) {
        (Some(credit), Some(actual_credit)) => {
            assert_eq!(credit.name, actual_credit.name);
            assert_eq!(credit.email, actual_credit.email);
            assert_eq!(credit.website, actual_credit.website);
            assert_eq!(credit.license, actual_credit.license);
        }
        (None, None) => {}
        _ => panic!("source and native credit presence disagree"),
    }
    let expected = source_patch
        .color
        .as_deref()
        .and_then(parse_hex_rgba)
        .map(|(r, g, b, a)| [r, g, b, a]);
    assert_eq!(metadata.color.map(|color| color.as_rgba()), expected);
}
fn patch_metadata_source_controls(root: &Value, normalized: &Value) {
    patch_metadata_source_control(root);
    patch_metadata_source_control(normalized);
    let mut absent = normalized.clone();
    for field in ["version", "author", "description", "notes", "color", "tags"] {
        let _removed = absent["instruments"][0]["patch"]
            .as_object_mut()
            .unwrap()
            .remove(field);
    }
    patch_metadata_source_control(&absent);
    let mut null = absent.clone();
    for field in ["author", "description", "notes", "color"] {
        null["instruments"][0]["patch"][field] = Value::Null;
    }
    patch_metadata_source_control(&null);

    for color in [
        None,
        Some("abcdef"),
        Some(" #12aBcD80 "),
        Some("###123456"),
        Some("bad"),
        Some("+12345"),
        Some("å12345"),
        Some(""),
    ] {
        let mut colored = normalized.clone();
        colored["instruments"][0]["patch"]["color"] = json!(color);
        patch_metadata_source_control(&colored);
    }
}

fn snake_case(value: impl std::fmt::Display) -> String {
    let mut result = String::new();
    for (index, letter) in value.to_string().chars().enumerate() {
        if index > 0 && letter.is_ascii_uppercase() {
            result.push('_');
        }
        result.push(letter.to_ascii_lowercase());
    }
    result
}
fn instrument_controls_source_control(root: &Value) {
    // ProjectFile::load reads the wire directly. from_value would use a distinct
    // intermediate numeric decoder under float_roundtrip/arbitrary_precision.
    let actual = match serde_json::from_str::<ProjectFile>(&serde_json::to_string(root).unwrap()) {
        Ok(actual) => actual,
        Err(error) => {
            assert!(error.to_string().contains("number out of range"), "{error}");
            // Qualify source decoder rejection independently of the native
            // converter, then compare the explicitly declared leaf defaults.
            let mut repaired = root.clone();
            let row = repaired["instruments"][0].as_object_mut().unwrap();
            let mut rejected = 0;
            for (field, default) in [
                ("volume", 1.0),
                ("pan", 0.0),
                ("transpose", 0.0),
                ("unison_detune", 10.0),
                ("unison_spread", 0.0),
                ("velocity_amp_sensitivity", 1.0),
                ("velocity_filter_sensitivity", 0.0),
            ] {
                if let Some(value) = row.get(field)
                    && serde_json::from_str::<f32>(&value.to_string()).is_err()
                {
                    assert!(value.is_number());
                    row.insert(field.to_owned(), json!(default));
                    rejected += 1;
                }
            }
            assert!(
                rejected > 0,
                "source rejection must be explained by the direct scalar decoder"
            );
            serde_json::from_str::<ProjectFile>(&serde_json::to_string(&repaired).unwrap()).unwrap()
        }
    };
    let legacy = &actual.instruments[0];
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([44; 16])));
    let reserved = reserve_project_owners(census(root), authority.begin(), &authority).unwrap();
    let converted = convert_instrument_controls(
        reserved.owners(),
        reserved.allocation_batch(),
        &authority,
        legacy.id,
        SourceRecordFieldCount::new(50),
    )
    .unwrap();
    let v = converted.values();
    assert_eq!(v.name, legacy.name);
    assert_eq!(v.description, legacy.description);
    let category = synth_engine::InstrumentCategory::from_u8(legacy.category);
    assert_eq!(
        serde_json::to_value(v.category).unwrap(),
        category.name().to_ascii_lowercase()
    );
    assert_eq!(
        v.color.map(|value| value.as_rgba()),
        legacy
            .color
            .as_deref()
            .and_then(parse_hex_rgba)
            .map(|(r, g, b, a)| [r, g, b, a])
    );
    match v.midi_channel {
        synth_project_v2::document::MidiChannelSelection::Omni {} => assert_eq!(legacy.channel, 0),
        synth_project_v2::document::MidiChannelSelection::Channel(value) => {
            assert_eq!(value.as_u8(), legacy.channel)
        }
    }
    let range = synth_engine::instrument::KeyRange::new(
        synth_core::MidiNote::new(legacy.key_range.0),
        synth_core::MidiNote::new(legacy.key_range.1),
    );
    assert_eq!(v.key_range.low().as_u8(), range.low.as_u8());
    assert_eq!(v.key_range.high().as_u8(), range.high.as_u8());
    let requested_transpose = legacy.transpose.as_f32();
    if requested_transpose.is_finite() {
        assert_eq!(
            v.transpose.as_semitones().as_f32().to_bits(),
            requested_transpose.to_bits()
        );
    }
    if !requested_transpose.is_finite() || requested_transpose.abs() > 24.0 {
        let mut engine = synth_engine::Instrument::new(legacy.id, "Source setter control");
        engine.set_transpose(legacy.transpose);
        if requested_transpose.is_finite() {
            assert_ne!(
                v.transpose.as_semitones().as_f32(),
                engine.transpose().as_f32()
            );
        } else {
            assert_eq!(
                v.transpose.as_semitones().as_f32(),
                engine.transpose().as_f32()
            );
        }
    }
    let row = &root["instruments"][0];
    let raw_voices = if row.is_array() {
        row.get(17)
    } else {
        row.get("max_voices")
    };
    let request = raw_voices
        .and_then(Value::as_u64)
        .and_then(|value| u8::try_from(value).ok());
    let expected_voices = request
        .filter(|value| *value > 0)
        .unwrap_or(legacy.max_voices.as_u8());
    assert_eq!(v.max_voices.as_u32(), u32::from(expected_voices));
    if expected_voices > 128 {
        assert_eq!(legacy.max_voices.as_u8(), 128);
    }
    assert_eq!(
        serde_json::to_value(v.allocation_mode).unwrap(),
        snake_case(legacy.allocation_mode)
    );
    assert_eq!(
        serde_json::to_value(v.stealing_strategy).unwrap(),
        snake_case(legacy.stealing_strategy)
    );
    // This is the frozen three-arm mapping in project_apply::saved_oversampling_factor;
    // the source-code correspondence is a review obligation, not an engine getter claim.
    assert_eq!(
        serde_json::to_value(v.oversampling).unwrap(),
        match legacy.oversampling {
            2 => "two",
            4 => "four",
            _ => "one",
        }
    );
    let expected_detune = if legacy.unison_detune.as_f32().is_finite() {
        legacy.unison_detune.as_f32()
    } else {
        10.0
    };
    assert_eq!(
        v.unison_detune.as_cents().as_f32().to_bits(),
        expected_detune.to_bits()
    );
    let canonical = |value: f32| if value == 0.0 { 0.0_f32 } else { value };
    assert_eq!(
        v.unison_spread.as_normalized().as_f32().to_bits(),
        canonical(legacy.unison_spread.as_f32()).to_bits()
    );
    assert_eq!(
        v.velocity_amp_sensitivity
            .as_normalized()
            .as_f32()
            .to_bits(),
        canonical(legacy.velocity_amp_sensitivity.as_f32()).to_bits()
    );
    assert_eq!(
        v.velocity_filter_sensitivity
            .as_normalized()
            .as_f32()
            .to_bits(),
        canonical(legacy.velocity_filter_sensitivity.as_f32()).to_bits()
    );
    let gain = legacy.volume.as_f32();
    let expected_volume = if gain.is_finite() && (0.0..=1.0).contains(&gain) {
        canonical(gain)
    } else {
        1.0
    };
    assert_eq!(
        v.mix.volume.as_normalized().as_f32().to_bits(),
        expected_volume.to_bits()
    );
    assert_eq!(
        v.mix.pan.as_f32().to_bits(),
        canonical(legacy.pan.as_f32()).to_bits()
    );
    assert_eq!(v.mix.mute, legacy.muted);
}
fn instrument_controls_source_controls(root: &Value, normalized: &Value) {
    instrument_controls_source_control(root);
    instrument_controls_source_control(normalized);
    for code in u8::MIN..=u8::MAX {
        let mut variant = normalized.clone();
        for field in ["category", "channel", "oversampling", "max_voices"] {
            variant["instruments"][0][field] = json!(code);
        }
        variant["instruments"][0]["key_range"] = json!([code, 12]);
        instrument_controls_source_control(&variant);
    }
    for scalar in [0.1, -0.0, -2.0, 2.0, 40.0, -40.0, 1e40, -1e40, 1e-100] {
        let mut variant = normalized.clone();
        for field in [
            "volume",
            "pan",
            "transpose",
            "unison_detune",
            "unison_spread",
            "velocity_amp_sensitivity",
            "velocity_filter_sensitivity",
        ] {
            variant["instruments"][0][field] = json!(scalar);
        }
        instrument_controls_source_control(&variant);
    }
    let mut variant = normalized.clone();
    variant["instruments"][0]["allocation_mode"] = json!({"Unison":null});
    variant["instruments"][0]["stealing_strategy"] = json!({"SameNote":null});
    instrument_controls_source_control(&variant);
    for field in [
        "description",
        "color",
        "key_range",
        "transpose",
        "oversampling",
        "category",
        "allocation_mode",
        "stealing_strategy",
        "unison_detune",
        "unison_spread",
        "max_voices",
        "velocity_amp_sensitivity",
        "velocity_filter_sensitivity",
        "sidechain_source_id",
    ] {
        let _removed = variant["instruments"][0]
            .as_object_mut()
            .unwrap()
            .remove(field);
    }
    instrument_controls_source_control(&variant);
}

fn patch_settings_source_control(root: &Value) {
    let actual: ProjectFile = serde_json::from_str(&serde_json::to_string(root).unwrap()).unwrap();
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([45; 16])));
    let reserved = reserve_project_owners(census(root), authority.begin(), &authority).unwrap();
    let prepared = prepare_instrument_patch_settings(
        reserved.owners(),
        reserved.allocation_batch(),
        &authority,
        actual.instruments[0].id,
        PatchSettingsLimits {
            fields: SourceRecordFieldCount::new(100),
            order: LegacyEffectOrderCount::new(100),
        },
    )
    .unwrap();
    assert_eq!(
        prepared.preview_octave().as_i32(),
        actual.instruments[0].patch.settings.octave_offset
    );
}
fn patch_order_source_control(root: &Value) {
    let actual: ProjectFile = serde_json::from_str(&serde_json::to_string(root).unwrap()).unwrap();
    let patch = &actual.instruments[0].patch;
    let mut chain = synth_engine::effect_chain::EffectChain::new();
    for module in &patch.modules {
        let id = module.id.parse::<synth_engine::ModuleId>().unwrap();
        let (effect, _descriptor) =
            pertylizer::module_factory::create_effect(module.module_type).unwrap();
        chain.add_effect(id, effect, synth_core::SampleRate::CD_QUALITY);
    }
    let requested: Vec<_> = patch
        .settings
        .effect_chain_order
        .iter()
        .filter_map(|key| key.parse::<synth_engine::ModuleId>().ok())
        .collect();
    if !requested.is_empty() {
        chain.set_slot_order(&requested);
    }
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([46; 16])));
    let (owners, allocation) = reserve_project_owners(census(root), authority.begin(), &authority)
        .unwrap()
        .into_parts();
    let prepared = prepare_instrument_patch_settings(
        &owners,
        &allocation,
        &authority,
        actual.instruments[0].id,
        PatchSettingsLimits {
            fields: SourceRecordFieldCount::new(100),
            order: LegacyEffectOrderCount::new(100),
        },
    )
    .unwrap();
    let source = owners.census().source();
    let scope = prepared.patch_path().clone();
    let graph = convert_graph_parts(
        source.clone(),
        scope.clone(),
        prepared.owner().graphs(),
        &Catalogue::builtin().unwrap(),
        allocation,
        GraphSourceLimits {
            modules: SavedModuleCount::new(100),
            connections: LegacyConnectionCount::new(100),
        },
    )
    .unwrap();
    let GraphConversionOutcome::Retained { mut parts, .. } = graph.outcome else {
        panic!("retained graph")
    };
    assert_eq!(parts.effects.nodes.len(), patch.modules.len());
    let expected: Vec<_> = chain
        .slot_order()
        .iter()
        .map(|id| {
            let ModuleResolution::Retained(binding) = parts
                .bindings
                .resolve(source, &scope, &id.to_string())
                .unwrap()
            else {
                panic!("actual source slot needs a retained native binding")
            };
            binding.node()
        })
        .collect();
    parts.effects.nodes.reverse();
    let converted = prepared.bind_graph(&parts).unwrap();
    assert_eq!(converted.insert_order(), expected);
}
fn patch_settings_source_controls(root: &Value, normalized: &Value) {
    patch_settings_source_control(root);
    patch_settings_source_control(normalized);
    for settings in [
        json!({}),
        json!([]),
        json!({"octave_offset":i32::MIN}),
        json!({"octave_offset":i32::MAX}),
    ] {
        let mut variant = normalized.clone();
        variant["instruments"][0]["patch"]["settings"] = settings;
        patch_settings_source_control(&variant);
    }
    let mut absent = normalized.clone();
    assert!(
        absent["instruments"][0]["patch"]
            .as_object_mut()
            .unwrap()
            .remove("settings")
            .is_some()
    );
    patch_settings_source_control(&absent);
    for requested in [
        vec![],
        vec!["chr-2"],
        vec!["chr-3", "chr-1", "chr-3"],
        vec!["bad", "chr-+2", "chr-99", "osc-1"],
        vec!["chr-0"],
        vec!["chr-3", "chr-2", "chr-1"],
    ] {
        let mut variant = normalized.clone();
        variant["instruments"][0]["patch"]["modules"] = json!([3,1,2].map(|index|
            json!({"id":format!("chr-{index}"),"type":"chorus","position":{"x":0,"y":0},"parameters":{}})));
        variant["instruments"][0]["patch"]["settings"]["effect_chain_order"] = json!(requested);
        patch_order_source_control(&variant);
    }
}

// This fixture supplies actual constructed records, not reserved-only targets.
fn sidechain_native(
    owner: ReservedInstrumentOwner,
) -> synth_project_v2::document::InstrumentInstance {
    serde_json::from_value(json!({
        "id":owner.instrument(),"name":"Source","description":"","category":"keys","color":null,
        "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},"transpose":0.0,"max_voices":8,"allocation_mode":"polyphonic","stealing_strategy":"none","oversampling":"one","unison_detune":0.0,"unison_spread":0.0,"velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,"tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
        "trim":1.0,"patch":{"id":owner.patch(),"metadata":{"name":"Source","version":"1","description":null,"notes":null,"author":null,"color":null,"tags":[]},
        "graph":{"id":owner.graphs().voice(),"nodes":[],"edges":[],"output":null},"output_trim":1.0},
        "channel":{"id":owner.channel(),"mix":{"volume":1.0,"pan":0.0,"mute":false},
        "inserts":{"id":owner.graphs().effects(),"nodes":[],"edges":[],"output":null},"insert_order":[]}
    })).unwrap()
}
fn sidechain_reserved(
    reserved: &ProjectOwnerReservation,
    authority: &AllocationAuthority,
    id: synth_core::InstrumentId,
) -> Option<ReservedInstrumentOwner> {
    match reserved
        .owners()
        .resolve(
            reserved.owners().census().source(),
            reserved.allocation_batch(),
            authority,
            ProjectOwnerKey::Instrument(id),
        )
        .unwrap()
    {
        ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) => Some(*owner),
        ReservedOwnerResolution::Ambiguous(_) => None,
        _ => panic!("expected declared instrument"),
    }
}
fn sidechain_source_control(variant: &Value) {
    let actual: ProjectFile = serde_json::from_str(&variant.to_string()).unwrap();
    let authority =
        AllocationAuthority::open(AllocationState::new(ProjectNamespace::from_bytes([46; 16])));
    let reserved = reserve_project_owners(census(variant), authority.begin(), &authority).unwrap();
    let mut records = Vec::new();
    // Real command publication updates the control snapshot that V1 saves.
    // A plain Instrument setter bypasses the cycle guard and is not an oracle.
    let (_engine, mut handle) = synth_engine::SynthEngine::new();
    for source in &actual.instruments {
        if let Some(owner) = sidechain_reserved(&reserved, &authority, source.id) {
            records.push(sidechain_native(owner));
        }
        assert!(handle.send(synth_engine::EngineCommand::AddInstrument {
            instrument: Box::new(synth_engine::instrument::Instrument::new(
                source.id, "Source"
            )),
        }));
        if let Some(target) = source.sidechain_source_id {
            assert!(
                handle.send(synth_engine::EngineCommand::SetSidechainSource {
                    instrument_id: source.id,
                    source: Some(synth_core::InstrumentId::new(target)),
                })
            );
        }
    }
    let saved = handle.state.instrument_snapshots.read();
    for source in &actual.instruments {
        if sidechain_reserved(&reserved, &authority, source.id).is_none() {
            continue;
        }
        let converted = convert_instrument_sidechain(
            reserved.owners(),
            reserved.allocation_batch(),
            &authority,
            source.id,
            &records,
            SourceRecordFieldCount::new(100),
        )
        .unwrap();
        let installed = saved
            .iter()
            .find(|row| row.id == source.id)
            .unwrap()
            .sidechain_source_id;
        assert_eq!(
            converted.saved_control_cycle_rejected(),
            source.sidechain_source_id.is_some() && installed.is_none()
        );
        let expected = source
            .sidechain_source_id
            .and_then(|target| {
                sidechain_reserved(&reserved, &authority, synth_core::InstrumentId::new(target))
            })
            .map(|owner| synth_project_v2::document::AudioTap {
                owner: synth_project_v2::document::AudioTapOwner::Channel(owner.channel()),
                position: synth_project_v2::document::TapPosition::PreFader,
            });
        assert_eq!(converted.tap(), expected);
    }
}
fn sidechain_source_controls(root: &Value, normalized: &Value) {
    // Qualify the real custom Raw deserializer, including positional fields.
    for positional in [false, true] {
        for target in [None, Some(0), Some(7), Some(u64::MAX)] {
            let mut variant = if positional {
                root.clone()
            } else {
                normalized.clone()
            };
            let source_id = if positional {
                variant["instruments"][0][0].clone()
            } else {
                variant["instruments"][0]["id"].clone()
            };
            if positional {
                variant["instruments"][0][20] = json!(target);
            } else {
                variant["instruments"][0]["sidechain_source_id"] = json!(target);
            }
            let mut target_row = normalized["instruments"][0].clone();
            target_row["id"] = json!(target.unwrap_or(99));
            target_row
                .as_object_mut()
                .unwrap()
                .remove("sidechain_source_id");
            if target_row["id"] != source_id {
                variant["instruments"]
                    .as_array_mut()
                    .unwrap()
                    .push(target_row);
            }
            sidechain_source_control(&variant);
        }
    }
    // Both directions and a three-owner cycle distinguish the source-order
    // command guard from a blanket diagnostic on every cyclic participant.
    for ids in [vec![0, 7], vec![7, 0], vec![3, 1, 2], vec![2, 1, 3]] {
        let mut variant = normalized.clone();
        variant["instruments"] = Value::Array(
            ids.iter()
                .enumerate()
                .map(|(index, id)| {
                    let mut row = normalized["instruments"][0].clone();
                    row["id"] = json!(id);
                    row["sidechain_source_id"] = json!(ids[(index + 1) % ids.len()]);
                    row
                })
                .collect(),
        );
        sidechain_source_control(&variant);
    }
    for rows in [
        vec![(1, Some(2)), (2, None), (2, Some(3)), (3, Some(1))],
        vec![(1, Some(2)), (2, Some(3)), (2, None), (3, Some(1))],
    ] {
        let mut variant = normalized.clone();
        variant["instruments"] = Value::Array(
            rows.into_iter()
                .map(|(id, target)| {
                    let mut row = normalized["instruments"][0].clone();
                    row["id"] = json!(id);
                    row["sidechain_source_id"] = json!(target);
                    row
                })
                .collect(),
        );
        sidechain_source_control(&variant);
    }
}

fn graph_record_source_controls(normalized: &Value) {
    use pertylizer::patch::{ConnectionState, ModuleState, Position};
    use synth_core::ModuleType;
    // These controls qualify nested wire records and coordinates; they do
    // not claim a valid/runtime-executable connection for every source kind.
    // An integer marker isolates record binding from V1's feature-dependent
    // untagged float ParamValue decoding; scalar semantics have separate controls.
    for kind in [
        ModuleType::Oscillator,
        ModuleType::Script,
        ModuleType::AudioScript,
        ModuleType::ModMatrix,
        ModuleType::Sampler,
    ] {
        let node: ModuleState = serde_json::from_value(json!({
            "id":format!("{}-1",kind.prefix()),"type":kind,"position":{"x":0.125,"y":-0.25},
            "description":"Source","parameters":{"marker":125},"scripts":{"1":"out = 0.5"}
        }))
        .unwrap();
        let mut tagged = serde_json::to_value(&node).unwrap();
        let label = serde_json::to_value(kind)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned();
        tagged["type"] = json!({label:null});
        let actual_tagged: ModuleState = serde_json::from_str(&tagged.to_string()).unwrap();
        assert_eq!(actual_tagged.module_type, kind);
        let edge = ConnectionState {
            from: (node.id.clone(), "out".into()),
            to: ("amp-2".into(), "in".into()),
        };
        let position = sequence(Position::new(0.125, -0.25), POSITION_FIELDS);
        let mut node_sequence = sequence(node.clone(), MODULE_FIELDS);
        node_sequence[2] = position;
        let short = serde_json::Value::Array(node_sequence.as_array().unwrap()[..3].to_vec());
        let actual_short: ModuleState = serde_json::from_str(&short.to_string()).unwrap();
        assert_eq!(actual_short.module_type, kind);
        assert!(actual_short.description.is_empty());
        assert!(actual_short.parameters.is_empty());
        assert!(actual_short.scripts.is_empty());
        let edge_sequence = sequence(edge.clone(), CONNECTION_FIELDS);
        for positional in [false, true] {
            let mut variant = normalized.clone();
            variant["instruments"][0]["patch"]["modules"] = json!([node]);
            variant["instruments"][0]["patch"]["connections"] = json!([edge]);
            if positional {
                let patch: Patch =
                    serde_json::from_value(variant["instruments"][0]["patch"].clone()).unwrap();
                let mut patch = sequence(patch, PATCH);
                patch[7] = json!([node_sequence]);
                patch[8] = json!([edge_sequence]);
                variant["instruments"][0]["patch"] = patch;
            }
            let actual: ProjectFile = serde_json::from_str(&variant.to_string()).unwrap();
            assert_eq!(actual.instruments[0].patch.modules[0].id, node.id);
            assert_eq!(actual.instruments[0].patch.modules[0].module_type, kind);
            assert_eq!(actual.instruments[0].patch.modules[0].position.x, 0.125);
            assert_eq!(actual.instruments[0].patch.connections[0].from, edge.from);
            let census = census(&variant);
            let (modules, connections, position) = if positional {
                ("7", "8", "2")
            } else {
                ("modules", "connections", "position")
            };
            let path = format!("/instruments/0/patch/{modules}/0");
            let node_raw = if positional {
                &variant["instruments"][0]["patch"][7][0]
            } else {
                &variant["instruments"][0]["patch"]["modules"][0]
            };
            let edge_raw = if positional {
                &variant["instruments"][0]["patch"][8][0]
            } else {
                &variant["instruments"][0]["patch"]["connections"][0]
            };
            record_fields(
                census.source(),
                &path,
                ProjectRecordKind::Module,
                MODULE_FIELDS,
                node_raw,
            );
            record_fields(
                census.source(),
                &format!("{path}/{position}"),
                ProjectRecordKind::Position,
                POSITION_FIELDS,
                if positional {
                    &node_raw[2]
                } else {
                    &node_raw["position"]
                },
            );
            record_fields(
                census.source(),
                &format!("/instruments/0/patch/{connections}/0"),
                ProjectRecordKind::Connection,
                CONNECTION_FIELDS,
                edge_raw,
            );
        }
    }
}

// All-kind factory conformance, with an optional cold snapshot export.
fn output_source_metadata_dump() {
    let export = std::env::var_os("PERTYLIZER_OUTPUT_SOURCE_SNAPSHOT").is_some();
    let rows: Vec<_> = synth_core::ModuleType::all().map(|kind| {
        let voice = if !kind.is_voice_module() || kind.is_visualizer() || kind == synth_core::ModuleType::SignalMonitor {
            None
        } else { pertylizer::module_factory::create_voice_module(kind) };
        for version in [synth_project_v2::format::LegacyProjectVersion::V1_0,synth_project_v2::format::LegacyProjectVersion::V1_1] {
            let frozen = output_source::source_voice_descriptor(version,kind);
            match (&voice,frozen) {
                (None,None)=>(),
                (Some((_,actual)),Some(frozen))=>{
                    assert_eq!(frozen.kind(),kind);
                    assert_eq!(frozen.output_category(),actual.category == synth_core::ModuleCategory::Output);
                    let expected:Vec<_>=actual.ports.iter().map(|port|(port.name,port.direction,port.port_type)).collect();
                    let stored:Vec<_>=frozen.ports().iter().map(|port|(port.name(),port.direction(),port.signal())).collect();
                    assert_eq!(stored,expected,"{kind:?}");
                }
                _=>panic!("source voice admission mismatch: {kind:?}"),
            }
        }
        match voice {
            None => json!({"kind":format!("{kind:?}"),"voice":false}),
            Some((_,descriptor)) => json!({"kind":format!("{kind:?}"),"voice":true,
                "output_category":descriptor.category == synth_core::ModuleCategory::Output,
                "ports":descriptor.ports.iter().map(|port| json!({"name":port.name.as_str(),"direction":format!("{:?}",port.direction),"signal":format!("{:?}",port.port_type)})).collect::<Vec<_>>() }),
        }
    }).collect();
    if export {
        println!(
            "OUTPUT_SOURCE_SNAPSHOT={}",
            serde_json::to_string(&rows).unwrap()
        );
    }
}

/// Constant, distinct output labels witness the real graph/voice selectors.
/// The descriptors come from actual factories; this does not qualify DSP parity.
#[derive(Clone)]
struct OutputLabels {
    descriptor: synth_core::ModuleDescriptor,
    kind: synth_core::ModuleType,
    label: u16,
}
impl synth_core::Describable for OutputLabels {
    fn descriptor(&self) -> synth_core::ModuleDescriptor {
        self.descriptor.clone()
    }
}
impl synth_core::PolyModule for OutputLabels {
    fn process(
        &mut self,
        _: synth_core::InputPorts<'_>,
        outputs: &mut std::collections::HashMap<synth_core::PortName, synth_core::AudioBuffer>,
        _: &synth_core::ProcessContext<'_>,
    ) {
        for (index, port) in self.descriptor.ports.iter().enumerate() {
            if let Some(buffer) = outputs.get_mut(&port.name) {
                let label = self.label + u16::try_from(index).unwrap();
                buffer.as_mut_slice().fill(f32::from(label));
            }
        }
    }
    fn set_param(&mut self, _: synth_core::Param) {}
    fn get_param(&self, _: &synth_core::Param) -> Option<f32> {
        None
    }
    fn get_params(&self) -> Vec<synth_core::Param> {
        Vec::new()
    }
    fn module_type(&self) -> synth_core::ModuleType {
        self.kind
    }
    fn reset(&mut self) {}
    fn box_clone(&self) -> Box<dyn synth_core::PolyModule> {
        Box::new(self.clone())
    }
}

fn output_source_topology_controls() {
    use synth_core::{AudioBuffer, ModuleType, PortName, ProcessContext};
    use synth_engine::{ModuleGraph, Voice, VoiceId};
    let node = |id: &str, kind| json!({"id":id,"type":kind,"position":[0,0]});
    let edge =
        |from: &str, out: &str, to: &str, input: &str| json!({"from":[from,out],"to":[to,input]});
    let body = format!("{}-1", ModuleType::BodyResonance.prefix());
    let cycle = [
        edge("amp-1", "out", &body, "in"),
        edge(&body, "out", "amp-3", "in"),
        edge("amp-3", "out", "amp-1", "in"),
    ];
    let mut cases = vec![
        (json!([]), json!([])),
        (json!([node("osc-1", ModuleType::Oscillator)]), json!([])),
        (
            json!([
                node("out-9", ModuleType::StereoOutput),
                node("amp-2", ModuleType::StereoOutput)
            ]),
            json!([]),
        ),
        (
            json!([
                node("amp-2", ModuleType::StereoOutput),
                node("out-9", ModuleType::StereoOutput)
            ]),
            json!([]),
        ),
        (
            json!([
                node("out-1", ModuleType::StereoOutput),
                node("out-01", ModuleType::Filter)
            ]),
            json!([]),
        ),
        (
            json!([
                node("out-1", ModuleType::StereoOutput),
                node("out-1", ModuleType::Oscilloscope)
            ]),
            json!([]),
        ),
        (
            json!([
                node("out-1", ModuleType::Envelope),
                node("osc-2", ModuleType::StereoOutput)
            ]),
            json!([]),
        ),
        (
            json!([
                node("osc-1", ModuleType::Oscillator),
                node("flt-2", ModuleType::Filter),
                node("lfo-9", ModuleType::Lfo)
            ]),
            json!([edge("osc-1", "out", "flt-2", "in")]),
        ),
        (
            json!([
                node("amp-1", ModuleType::Amplifier),
                node("flt-2", ModuleType::Filter)
            ]),
            json!([
                edge("amp-1", "left", "flt-2", "in"),
                edge("amp-1", "right", "flt-2", "in"),
                edge("amp-1", "in", "flt-2", "in"),
                edge("amp-1", "unknown", "flt-2", "in"),
                edge("flt-2", "out", "amp-1", "in"),
                edge("amp-1", "left", "flt-2", "in")
            ]),
        ),
    ];
    let panner = format!("{}-1", ModuleType::KeyboardPanner.prefix());
    cases.push((
        json!([
            node("osc-1", ModuleType::Oscillator),
            node(&panner, ModuleType::KeyboardPanner),
            node("lfo-9", ModuleType::Lfo)
        ]),
        json!([edge("osc-1", "out", &panner, "in")]),
    ));
    cases.push((
        json!([
            node("amp-1", ModuleType::Amplifier),
            node("flt-2", ModuleType::Filter)
        ]),
        json!([
            edge("amp-1", "unknown", "flt-2", "in"),
            edge("amp-1", "in", "flt-2", "in")
        ]),
    ));
    for order in [
        [0, 1, 2],
        [0, 2, 1],
        [1, 0, 2],
        [1, 2, 0],
        [2, 0, 1],
        [2, 1, 0],
    ] {
        cases.push((
            json!([
                node("amp-1", ModuleType::Amplifier),
                node(&body, ModuleType::BodyResonance),
                node("amp-3", ModuleType::Amplifier)
            ]),
            json!(order.map(|index| cycle[index].clone())),
        ));
    }
    for kind in ModuleType::all() {
        if kind.is_voice_module() && !kind.is_visualizer() && kind != ModuleType::SignalMonitor {
            // Stale terminal prefixes exercise channel fallback for every
            // admitted descriptor, including source-only kinds and scripts.
            cases.push((
                json!([node("out-1", kind), node("osc-2", ModuleType::StereoOutput)]),
                json!([]),
            ));
        }
    }
    for (nodes, edges) in cases {
        let mut patch = serde_json::to_value(Patch::new("Output oracle")).unwrap();
        patch["modules"] = nodes;
        patch["connections"] = edges;
        let actual: Patch = serde_json::from_value(patch.clone()).unwrap();
        let mut graph = ModuleGraph::new();
        for (index, node) in actual.modules.iter().enumerate() {
            let kind = node.module_type;
            if !kind.is_voice_module() || kind.is_visualizer() || kind == ModuleType::SignalMonitor
            {
                continue;
            }
            let Some((_, descriptor)) = pertylizer::module_factory::create_voice_module(kind)
            else {
                continue;
            };
            graph.add_module_with_id(
                node.id.parse().unwrap(),
                Box::new(OutputLabels {
                    descriptor,
                    kind,
                    label: u16::try_from((index + 1) * 100).unwrap(),
                }),
            );
        }
        for connection in &actual.connections {
            let from: synth_engine::ModuleId = connection.from.0.parse().unwrap();
            let to = connection.to.0.parse().unwrap();
            let output = match (from.module_type, connection.from.1.as_str()) {
                (ModuleType::Amplifier | ModuleType::StereoOutput, "left") => {
                    PortName::OUT_L.as_str()
                }
                (ModuleType::Amplifier | ModuleType::StereoOutput, "right") => {
                    PortName::OUT_R.as_str()
                }
                _ => connection.from.1.as_str(),
            };
            // Rejection is the observation under test, including cycle closure.
            let _accepted = graph
                .connect(from, output, to, connection.to.1.as_str())
                .is_ok();
        }
        let context = ProcessContext::default();
        let mut mono = AudioBuffer::new(context.samples.as_usize());
        graph.process(&mut mono, &context);
        for version in ["1.0", "1.1"] {
            for positional in [false, true] {
                let mut wire_patch = patch.clone();
                if positional {
                    for node in wire_patch["modules"].as_array_mut().unwrap() {
                        *node = json!([node["id"], node["type"], node["position"]]);
                    }
                    for edge in wire_patch["connections"].as_array_mut().unwrap() {
                        *edge = json!([edge["from"], edge["to"]]);
                    }
                }
                let source = Arc::new(
                    SourceDocument::decode(
                        Arc::from(
                            json!({"file_type":"project","version":version,"patch":wire_patch})
                                .to_string(),
                        ),
                        SourceLimits {
                            envelope: FormatReadLimits::DEFAULT,
                            values: JsonValueCount::new(10_000),
                            pointer_bytes: JsonPointerBytes::new(100_000),
                        },
                    )
                    .unwrap(),
                );
                let predicted = output_source::analyze_source_voice_outputs(
                    source,
                    JsonPointer::parse("/patch".into()).unwrap(),
                    GraphSourceLimits {
                        modules: SavedModuleCount::new(100),
                        connections: LegacyConnectionCount::new(100),
                    },
                )
                .unwrap();
                assert_eq!(
                    predicted.knowledge(),
                    output_source::SourceOutputKnowledge::DecodedGraphRows
                );
                let terminal = graph
                    .find_module_by_type(ModuleType::StereoOutput)
                    .or_else(|| graph.find_module_by_type(ModuleType::Amplifier))
                    .or_else(|| graph.find_module_by_type(ModuleType::Mixer));
                assert_eq!(
                    predicted.terminal().map(|address| address.to_string()),
                    terminal.map(|id| id.to_string())
                );
                let label = |endpoint: Option<output_source::SourceOutputEndpoint>| {
                    endpoint.map_or(0.0, |endpoint| {
                        graph
                            .get_module_output(
                                endpoint.module().to_string().parse().unwrap(),
                                endpoint.port(),
                            )
                            .unwrap()
                            .as_slice()[0]
                    })
                };
                assert!(
                    mono.as_slice()
                        .iter()
                        .all(|sample| *sample == label(predicted.mono())),
                    "{patch}"
                );
                assert_eq!(
                    predicted
                        .processing_order()
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>(),
                    graph
                        .processing_order()
                        .iter()
                        .map(ToString::to_string)
                        .collect::<Vec<_>>()
                );
                let expected_edges: std::collections::BTreeSet<_> = graph
                    .connections()
                    .map(|edge| {
                        (
                            edge.from_module.to_string(),
                            edge.from_port,
                            edge.to_module.to_string(),
                            edge.to_port,
                        )
                    })
                    .collect();
                let predicted_edges: std::collections::BTreeSet<_> = predicted
                    .connections()
                    .iter()
                    .map(|edge| {
                        (
                            edge.from().module().to_string(),
                            edge.from().port(),
                            edge.to().module().to_string(),
                            edge.to().port(),
                        )
                    })
                    .collect();
                assert_eq!(predicted_edges, expected_edges);
                let mut voice = Voice::from_graph(VoiceId::new(0), graph.clone_structure());
                let mut left = AudioBuffer::new(context.samples.as_usize());
                let mut right = AudioBuffer::new(context.samples.as_usize());
                voice.process_audio(&mut left, &mut right, &context);
                assert!(
                    left.as_slice()
                        .iter()
                        .all(|sample| *sample == label(predicted.left())),
                    "left: {patch}"
                );
                assert!(
                    right
                        .as_slice()
                        .iter()
                        .all(|sample| *sample == label(predicted.right())),
                    "right: {patch}"
                );
            }
        }
    }
}

fn output_source_row_qualification_controls() {
    use output_source::{SourceOutputKnowledge, analyze_source_voice_outputs};
    use pertylizer::patch::{ConnectionState, ModuleState};
    let modules = [
        r#"{"id":"osc-1","type":"oscillator","position":[0,0]}"#,
        r#"{"id":"unparseable","type":"oscillator","position":[0,0]}"#,
        r#"["osc-1","oscillator",[0,0]]"#,
        r#"["osc-1","oscillator",[0,0],"",{},{} ,0]"#,
        r#"{"id":"osc-1","type":"oscillator"}"#,
        r#"{"id":3,"type":"oscillator","position":[0,0]}"#,
        r#"{"id":"osc-1","type":"unknown_kind","position":[0,0]}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0]}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0,0]}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0],"description":null}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0],"parameters":null}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0],"scripts":{"1":false}}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0],"parameters":{"a":true,"b":125,"c":0.125,"d":"text","e":{"sample_id":18446744073709551615,"extra":1}}}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0],"parameters":{"a":1e1000}}"#,
        r#"{"id":"osc-1","type":"oscillator","position":[0,0],"parameters":{"a":2147483648,"b":[5]}}"#,
        "null",
    ];
    let connections = [
        r#"{"from":["osc-1","out"],"to":["flt-2","in"]}"#,
        r#"[["osc-1","out"],["flt-2","in"]]"#,
        r#"{"from":["osc-1","out",0],"to":["flt-2","in"]}"#,
        r#"[["osc-1","out"],["flt-2","in"],0]"#,
        r#"{"from":["osc-1","out"]}"#,
        r#"{"from":[3,"out"],"to":["flt-2","in"]}"#,
        "null",
    ];
    for version in ["1.0", "1.1"] {
        for (pool, rows) in [
            ("modules", modules.as_slice()),
            ("connections", connections.as_slice()),
        ] {
            for row in rows {
                let admitted = if pool == "modules" {
                    serde_json::from_str::<ModuleState>(row).is_ok()
                } else {
                    serde_json::from_str::<ConnectionState>(row).is_ok()
                };
                let patch = if pool == "modules" {
                    format!(r#"{{"modules":[{row}],"connections":[]}}"#)
                } else {
                    format!(r#"{{"modules":[],"connections":[{row}]}}"#)
                };
                let source = Arc::new(
                    SourceDocument::decode(
                        Arc::from(format!(
                            r#"{{"file_type":"project","version":"{version}","patch":{patch}}}"#
                        )),
                        SourceLimits {
                            envelope: FormatReadLimits::DEFAULT,
                            values: JsonValueCount::new(10_000),
                            pointer_bytes: JsonPointerBytes::new(100_000),
                        },
                    )
                    .unwrap(),
                );
                let result = analyze_source_voice_outputs(
                    source,
                    JsonPointer::parse("/patch".into()).unwrap(),
                    GraphSourceLimits {
                        modules: SavedModuleCount::new(100),
                        connections: LegacyConnectionCount::new(100),
                    },
                )
                .unwrap();
                assert_eq!(
                    result.knowledge() == SourceOutputKnowledge::DecodedGraphRows,
                    admitted,
                    "{row}"
                );
                assert_eq!(result.repaired_rows().len(), usize::from(!admitted));
                if !admitted {
                    assert_eq!(
                        result.repaired_rows()[0].as_str(),
                        format!("/patch/{pool}/0")
                    );
                }
            }
        }
    }
}

fn required_pools(root: &Value, intact: &ProjectOwnerCensus) {
    assert!(serde_json::from_value::<ProjectFile>(root.clone()).is_ok());
    for (kind, field) in [
        (ProjectOwnerKind::Instrument, "instruments"),
        (ProjectOwnerKind::Track, "tracks"),
        (ProjectOwnerKind::Pattern, "patterns"),
    ] {
        let key = intact
            .pools()
            .find(|(actual, _)| *actual == kind)
            .unwrap()
            .1
            .entries()[0]
            .key()
            .unwrap();
        let mut broken = root.clone();
        let parent = if kind == ProjectOwnerKind::Instrument {
            &mut broken
        } else {
            &mut broken["song"]
        };
        assert!(parent.as_object_mut().unwrap().remove(field).is_some());
        let error = serde_json::from_value::<ProjectFile>(broken.clone()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&format!("missing field `{field}`")),
            "{error}"
        );
        let missing = census(&broken);
        let ProjectOwnerResolution::UnavailablePool(pool) =
            missing.resolve(missing.source(), key).unwrap()
        else {
            panic!("required {field}")
        };
        assert_eq!(pool.disposition(), ProjectPoolDisposition::MissingRequired);
    }
}
fn optional_pools(root: &Value, intact: &ProjectOwnerCensus) {
    assert!(serde_json::from_value::<ProjectFile>(root.clone()).is_ok());
    for (kind, field) in [
        (ProjectOwnerKind::Section, "sections"),
        (ProjectOwnerKind::ReturnBus, "return_busses"),
        (ProjectOwnerKind::NoteGraph, "note_graphs"),
        (ProjectOwnerKind::ModGraph, "mod_graphs"),
    ] {
        let mut absent = root.clone();
        assert!(
            absent["song"]
                .as_object_mut()
                .unwrap()
                .remove(field)
                .is_some()
        );
        let actual: ProjectFile = serde_json::from_value(absent.clone()).unwrap();
        assert!(
            serde_json::to_value(actual).unwrap()["song"]
                .as_object()
                .unwrap()
                .get(field)
                .is_none(),
            "{field} must serialize its default empty pool as absent"
        );
        let key = intact
            .pools()
            .find(|(actual, _)| *actual == kind)
            .unwrap()
            .1
            .entries()[0]
            .key()
            .unwrap();
        let observed = census(&absent);
        let ProjectOwnerResolution::AbsentPool(pool) =
            observed.resolve(observed.source(), key).unwrap()
        else {
            panic!("optional {field}")
        };
        assert_eq!(pool.disposition(), ProjectPoolDisposition::Absent);
    }
}
fn truncated_song_pools(root: &Value, intact: &ProjectOwnerCensus) {
    for length in [0, 3, 5, 8, 9, 13, 14, 16, 18, 20] {
        let mut broken = root.clone();
        broken["song"].as_array_mut().unwrap().truncate(length);
        let actual = serde_json::from_value::<ProjectFile>(broken.clone());
        if length < 14 {
            let error = actual.unwrap_err();
            assert!(error.to_string().contains("invalid length"), "{error}");
        } else {
            assert!(actual.is_ok(), "{length}: {actual:?}");
        }
        let observed = census(&broken);
        for (kind, index, required) in [
            (ProjectOwnerKind::Pattern, 3, true),
            (ProjectOwnerKind::Track, 5, true),
            (ProjectOwnerKind::Section, 8, false),
            (ProjectOwnerKind::ReturnBus, 15, false),
            (ProjectOwnerKind::NoteGraph, 17, false),
            (ProjectOwnerKind::ModGraph, 19, false),
        ] {
            let pool = observed
                .pools()
                .find(|(actual, _)| *actual == kind)
                .unwrap()
                .1;
            let expected = if index < length {
                ProjectPoolDisposition::Present
            } else if required {
                ProjectPoolDisposition::MissingRequired
            } else {
                ProjectPoolDisposition::Absent
            };
            assert_eq!(pool.disposition(), expected, "{length}: {kind:?}");
            assert_eq!(pool.path().as_str(), format!("/song/{index}"));
            let key = intact
                .pools()
                .find(|(actual, _)| *actual == kind)
                .unwrap()
                .1
                .entries()[0]
                .key()
                .unwrap();
            let resolution = observed.resolve(observed.source(), key).unwrap();
            match expected {
                ProjectPoolDisposition::Present => {
                    assert_eq!(pool.entries().len(), 1);
                    assert_eq!(pool.entries()[0].key(), Some(key));
                    let ProjectOwnerResolution::Unique(path) = resolution else {
                        panic!("present pool")
                    };
                    assert_eq!(path.as_str(), format!("/song/{index}/0"));
                }
                ProjectPoolDisposition::Absent => {
                    assert!(matches!(resolution, ProjectOwnerResolution::AbsentPool(_)))
                }
                ProjectPoolDisposition::MissingRequired => assert!(matches!(
                    resolution,
                    ProjectOwnerResolution::UnavailablePool(_)
                )),
                disposition => panic!("unexpected expectation {disposition:?}"),
            }
        }
    }
}
#[test]
fn actual_v1_accepts_all_seven_owner_sequences_and_positional_song_pool_coordinates() {
    source_declaration_layouts();
    output_source_metadata_dump();
    output_source_topology_controls();
    output_source_row_qualification_controls();
    let (mut instrument, rows) = owner_rows();
    let author = Author {
        name: "Source author".into(),
        email: "source@example.test".into(),
        website: "https://example.test".into(),
        license: "Source license".into(),
    };
    let mut patch = Patch::new("Source patch");
    patch.author = Some(author.clone());
    patch.description = Some("Source description".into());
    patch.notes = Some("Source notes".into());
    patch.tags = vec!["source".into()];
    let settings = PatchSettings {
        octave_offset: -3,
        ..PatchSettings::default()
    };
    let mut patch = sequence(patch, PATCH);
    patch[10] = sequence(settings, PATCH_SETTINGS);
    instrument[21] = patch;
    let author = sequence(author, AUTHOR);
    let global = sequence(GlobalProjectState::default(), GLOBAL);
    let mut song = Song::new("Source song");
    song.author = "Independent song credit".into();
    song.description = "Source project intent".into();
    let mut song = sequence(song, SONG);
    for (_, index, row) in &rows {
        song[*index] = json!([row]);
    }
    for version in ["1.0", "1.1"] {
        let root = json!({"file_type":"project","version":version,"instruments":[instrument],"active_instrument_id":0,"song":song,"author":author,"global":global});
        let actual: ProjectFile = serde_json::from_value(root.clone()).unwrap();
        assert_eq!(
            actual.resolved_active_instrument(),
            Some(synth_core::InstrumentId::FIRST)
        );
        let normalized = serde_json::to_value(&actual).unwrap();
        patch_metadata_source_controls(&root, &normalized);
        instrument_controls_source_controls(&root, &normalized);
        patch_settings_source_controls(&root, &normalized);
        sidechain_source_controls(&root, &normalized);
        graph_record_source_controls(&normalized);
        group_record_source_controls(&normalized);
        let census = census(&root);
        project_record_fields(&census, &root);
        let metadata =
            convert_project_metadata(census.source().clone(), SourceRecordFieldCount::new(50))
                .unwrap();
        assert_eq!(metadata.metadata().name, actual.song.name);
        assert_eq!(metadata.metadata().description, actual.song.description);
        assert_eq!(metadata.metadata().song_author, actual.song.author);
        let credit = metadata.metadata().author.as_ref().unwrap();
        let actual_credit = actual.author.as_ref().unwrap();
        assert_eq!(credit.name, actual_credit.name);
        assert_eq!(credit.email, actual_credit.email);
        assert_eq!(credit.website, actual_credit.website);
        assert_eq!(credit.license, actual_credit.license);
        required_pools(&normalized, &census);
        optional_pools(&normalized, &census);
        truncated_song_pools(&root, &census);
        let instrument_pool = census
            .pools()
            .find(|(kind, _)| *kind == ProjectOwnerKind::Instrument)
            .unwrap()
            .1;
        assert_eq!(
            instrument_pool.entries()[0]
                .identity_path()
                .unwrap()
                .as_str(),
            "/instruments/0/0"
        );
        for (name, index, _) in &rows {
            let expected = &normalized["song"][name][0]["id"];
            assert_eq!(expected, &json!(index));
            let pool = census
                .pools()
                .find(|(_, pool)| pool.path().as_str() == format!("/song/{index}"))
                .unwrap()
                .1;
            let entry = &pool.entries()[0];
            assert_eq!(entry.disposition(), ProjectOwnerDisposition::Unique);
            assert_eq!(
                entry.identity_path().unwrap().as_str(),
                format!("/song/{index}/0/0")
            );
            assert_eq!(
                census
                    .source()
                    .value(entry.identity_path().unwrap())
                    .unwrap(),
                expected.to_string()
            );
        }
    }
}

// Wire admission and original coordinates only; references are checked by the
// converter controls against both actual native graph owners, not by serde.
fn group_record_source_controls(normalized: &Value) {
    use pertylizer::patch::{ExposedPortState, ModuleGroupState};
    for id in [0, u32::MAX] {
        let group:ModuleGroupState=serde_json::from_value(json!({"id":id,"name":"Group","color":"#12345678","members":["amp-1","dly-2"],"collapsed":true,"position":[0.125,-0.25],"exposed_inputs":[{"label":"Input","module_id":"amp-1","port":"in"}],"exposed_outputs":[{"label":"Output","module_id":"amp-1","port":"left"}]})).unwrap();
        for field in ["id", "name", "members", "collapsed", "position"] {
            let mut wire = serde_json::to_value(&group).unwrap();
            assert!(wire.as_object_mut().unwrap().remove(field).is_some());
            assert!(
                serde_json::from_str::<ModuleGroupState>(&wire.to_string()).is_err(),
                "{field}"
            );
        }
        for field in ["color", "exposed_inputs", "exposed_outputs"] {
            let mut wire = serde_json::to_value(&group).unwrap();
            assert!(wire.as_object_mut().unwrap().remove(field).is_some());
            let actual: ModuleGroupState = serde_json::from_str(&wire.to_string()).unwrap();
            match field {
                "color" => assert!(actual.color.is_none()),
                "exposed_inputs" => assert!(actual.exposed_inputs.is_empty()),
                _ => assert!(actual.exposed_outputs.is_empty()),
            }
        }
        for field in ["label", "module_id", "port"] {
            let mut wire = serde_json::to_value(&group.exposed_inputs[0]).unwrap();
            assert!(wire.as_object_mut().unwrap().remove(field).is_some());
            assert!(
                serde_json::from_str::<ExposedPortState>(&wire.to_string()).is_err(),
                "{field}"
            );
        }
        for positional in [false, true] {
            let mut variant = normalized.clone();
            let mut wire = serde_json::to_value(&group).unwrap();
            if positional {
                wire = sequence(group.clone(), GROUP_FIELDS);
                wire[5] = sequence(group.position, POSITION_FIELDS);
                wire[6] = json!([sequence(
                    group.exposed_inputs[0].clone(),
                    EXPOSED_PORT_FIELDS
                )]);
                wire[7] = json!([sequence(
                    group.exposed_outputs[0].clone(),
                    EXPOSED_PORT_FIELDS
                )]);
            }
            variant["instruments"][0]["patch"]["groups"] = json!([wire]);
            let actual: ProjectFile = serde_json::from_str(&variant.to_string()).unwrap();
            assert_eq!(actual.instruments[0].patch.groups[0].id.0, id);
            let decoded = &actual.instruments[0].patch.groups[0];
            assert_eq!(decoded.name, "Group");
            assert_eq!(decoded.color.as_deref(), Some("#12345678"));
            assert_eq!(decoded.position.x, 0.125);
            assert_eq!(decoded.position.y, -0.25);
            assert_eq!(decoded.exposed_inputs[0].label, "Input");
            assert_eq!(decoded.exposed_outputs[0].label, "Output");
            assert_eq!(
                actual.instruments[0].patch.groups[0].exposed_outputs[0].port,
                "left"
            );
            let source = census(&variant).source().clone();
            record_fields(
                &source,
                "/instruments/0/patch/groups/0",
                ProjectRecordKind::Group,
                GROUP_FIELDS,
                &wire,
            );
            let (position, inputs, outputs) = if positional {
                ("5", "6", "7")
            } else {
                ("position", "exposed_inputs", "exposed_outputs")
            };
            record_fields(
                &source,
                &format!("/instruments/0/patch/groups/0/{position}"),
                ProjectRecordKind::Position,
                POSITION_FIELDS,
                if positional {
                    &wire[5]
                } else {
                    &wire["position"]
                },
            );
            // Index Value's sequence form explicitly for structural comparisons.
            for (field, name) in [(inputs, "exposed_inputs"), (outputs, "exposed_outputs")] {
                let raw = if positional {
                    &wire[field.parse::<usize>().unwrap()][0]
                } else {
                    &wire[name][0]
                };
                record_fields(
                    &source,
                    &format!("/instruments/0/patch/groups/0/{field}/0"),
                    ProjectRecordKind::ExposedPort,
                    EXPOSED_PORT_FIELDS,
                    raw,
                );
                let _: ExposedPortState = serde_json::from_str(&raw.to_string()).unwrap();
            }
            if positional {
                let short = json!([id, "Short", null, ["amp-1"], false, [0, 0]]);
                let actual: ModuleGroupState = serde_json::from_str(&short.to_string()).unwrap();
                assert!(actual.exposed_inputs.is_empty() && actual.exposed_outputs.is_empty());
            }
        }
    }
}
