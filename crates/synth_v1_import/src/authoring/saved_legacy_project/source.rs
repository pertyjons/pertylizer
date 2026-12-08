use super::*;
use crate::authoring::saved_modules::OptionalField;
use serde::{
    Deserialize,
    de::{SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, fmt};
type Fields<'a> = BTreeMap<&'static str, &'a RawValue>;
macro_rules! object {
    ($name:ident {$($required:ident),* ; $($optional:ident),*})=>{
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name<'a>{
            $(#[serde(borrow)] $required:&'a RawValue,)*
            $(#[serde(borrow,default)] $optional:OptionalField<&'a RawValue>,)*
        }
        impl<'a> $name<'a>{
            fn fields(self)->Fields<'a>{
                let mut fields=BTreeMap::new();
                $(let _old=fields.insert(stringify!($required),self.$required);)*
                $(if let OptionalField::Value(value)=self.$optional {let _old=fields.insert(stringify!($optional),value);})*
                fields
            }
        }
    };
}
object!(Root {file_type,version,instruments,active_instrument_id,song;author,global});
object!(Song {name,author,patterns,next_pattern_id,tracks,next_track_id,arrangement,tempo_changes,time_signature_changes,default_tempo,default_time_signature;description,sections,next_section_id,row_resolution,return_busses,next_return_bus_id,note_graphs,next_note_graph_id,mod_graphs,next_mod_graph_id,transport_loop});
fn read<'a, T: Deserialize<'a>>(text: &'a str, path: &str) -> ProjectResult<T> {
    let mut de = serde_json::Deserializer::from_str(text);
    let result = T::deserialize(synth_project_v2::json::Strict(&mut de))
        .map_err(|e| invalid(path, e.to_string()))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(result)
}
fn field<'a>(f: &Fields<'a>, key: &str) -> Option<&'a RawValue> {
    f.get(key).copied()
}
fn required<'a>(f: &Fields<'a>, key: &str) -> ProjectResult<&'a RawValue> {
    field(f, key).ok_or_else(|| invalid(key, "required source field absent"))
}
fn selected<'a>(f: &Fields<'a>, keys: &[&'static str]) -> Fields<'a> {
    keys.iter()
        .filter_map(|key| field(f, key).map(|v| (*key, v)))
        .collect()
}
fn fragment(fields: &Fields<'_>, limit: usize, path: &str) -> ProjectResult<String> {
    // All keys are fixed ASCII identifiers supplied by the closed routing code.
    // RawValue emits its original bytes, so no numeric roundtrip is introduced.
    let mut bytes = 2usize;
    for (index, (key, raw)) in fields.iter().enumerate() {
        let entry = key
            .len()
            .checked_add(3)
            .and_then(|n| n.checked_add(raw.get().len()))
            .and_then(|n| n.checked_add(usize::from(index > 0)))
            .ok_or_else(|| invalid(path, "fragment byte arithmetic"))?;
        bytes = bytes
            .checked_add(entry)
            .ok_or_else(|| invalid(path, "fragment byte arithmetic"))?;
    }
    if bytes > limit {
        return Err(LegacyProjectSourceError::Bytes {
            field: path.to_owned(),
            required: LegacyProjectBytes::new(bytes),
            limit: LegacyProjectBytes::new(limit),
        });
    }
    serde_json::to_string(fields).map_err(|e| invalid(path, e.to_string()))
}
struct EmptyModPool;
impl<'de> Visitor<'de> for EmptyModPool {
    type Value = ();
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("empty source Mod Grid pool until root conversion is qualified")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> std::result::Result<(), A::Error> {
        if seq.next_element::<&RawValue>()?.is_some() {
            return Err(serde::de::Error::custom(
                "nonempty source Mod Grid pool requires the pending root contract and qualified joins",
            ));
        }
        Ok(())
    }
}
fn mod_pool(text: &str) -> ProjectResult<()> {
    use serde::Deserializer;
    let mut de = serde_json::Deserializer::from_str(text);
    de.deserialize_seq(EmptyModPool)
        .map_err(|e| invalid("song.mod_graphs", e.to_string()))?;
    de.end()
        .map_err(|e| invalid("song.mod_graphs", e.to_string()))
}
fn cursors(fields: &Fields<'_>) -> ProjectResult<Vec<LegacyProjectCursorCapture>> {
    let mut rows = Vec::new();
    macro_rules! row {
        ($field:ident,$raw:ty,$ty:ident,$variant:ident) => {
            let raw = field(fields, stringify!($field));
            let value: $raw = read(
                raw.map_or("0", RawValue::get),
                concat!("song.", stringify!($field)),
            )?;
            rows.push(LegacyProjectCursorCapture {
                field: concat!("song.", stringify!($field)),
                raw: raw.map(|v| v.get().to_owned()),
                value: LegacyProjectCursorValue::$variant($ty::new(value)),
            });
        };
    }
    row!(next_pattern_id, u32, LegacyPatternCursor, Pattern);
    row!(next_track_id, u16, LegacyTrackCursor, Track);
    row!(next_section_id, u32, LegacySectionCursor, Section);
    row!(next_return_bus_id, u16, LegacyReturnCursor, Return);
    row!(next_note_graph_id, u32, LegacyNoteGraphCursor, NoteGraph);
    row!(next_mod_graph_id, u32, LegacyModGraphCursor, ModGraph);
    Ok(rows)
}
pub(super) fn parse(
    text: &str,
    limits: LegacyProjectSourceLimits,
    mod_limits: Option<LegacyModPoolLimits>,
) -> ProjectResult<SavedLegacyProject> {
    if text.len() > limits.bytes.get() {
        return Err(LegacyProjectSourceError::Bytes {
            field: "project".to_owned(),
            required: LegacyProjectBytes::new(text.len()),
            limit: limits.bytes,
        });
    }
    let root = read::<Root<'_>>(text, "project")?.fields();
    let kind: String = read(required(&root, "file_type")?.get(), "file_type")?;
    if kind != "project" {
        return Err(invalid("file_type", "expected legacy project container"));
    }
    let version: String = read(required(&root, "version")?.get(), "version")?;
    if version != "1.1" {
        return Err(invalid(
            "version",
            "unsupported legacy project version; expected 1.1",
        ));
    }
    let requested_focus = read(
        required(&root, "active_instrument_id")?.get(),
        "active_instrument_id",
    )?;
    let song = read::<Song<'_>>(required(&root, "song")?.get(), "song")?.fields();
    let mod_raw = field(&song, "mod_graphs").map_or("[]", RawValue::get);
    let mods = if let Some(limits) = mod_limits {
        SavedLegacyModPool::parse(mod_raw, limits)
            .map_err(|e| invalid("song.mod_graphs", e.to_string()))?
    } else {
        mod_pool(mod_raw)?;
        use crate::authoring::saved_mod_pool::*;
        SavedLegacyModPool::parse(
            mod_raw,
            LegacyModPoolLimits {
                bytes: LegacyModPoolBytes::new(mod_raw.len()),
                graphs: LegacyModGraphCount::new(0),
                nodes: LegacyModNodeCount::new(0),
                nodes_per_graph: LegacyModNodeCount::new(0),
                edges: LegacyModEdgeCount::new(0),
                edges_per_graph: LegacyModEdgeCount::new(0),
                assignments: LegacyModAssignmentCount::new(0),
                parameters: LegacyModParameterCount::new(0),
                parameters_per_module: LegacyModParameterCount::new(0),
            },
        )
        .map_err(|e| invalid("song.mod_graphs", e.to_string()))?
    };
    let cursors = cursors(&song)?;
    let instruments =
        SavedLegacyInstruments::parse(required(&root, "instruments")?.get(), limits.instruments)
            .map_err(|e| invalid("instruments", e.to_string()))?;
    let mut mixer = selected(&song, &["tracks", "return_busses"]);
    if let Some(global) = field(&root, "global") {
        let _old = mixer.insert("global", global);
    }
    let mixer = fragment(&mixer, limits.mixer.bytes.get(), "mixer")?;
    let mixer = SavedLegacyMixer::parse(&mixer, limits.mixer)
        .map_err(|e| invalid("mixer", e.to_string()))?;
    let mut header = selected(
        &song,
        &[
            "name",
            "author",
            "description",
            "default_tempo",
            "default_time_signature",
            "tempo_changes",
            "time_signature_changes",
            "row_resolution",
            "sections",
            "transport_loop",
        ],
    );
    if let Some(author) = field(&root, "author") {
        let _old = header.insert("project_author", author);
    }
    let header = fragment(&header, limits.song.bytes.get(), "song.header")?;
    let header = SavedLegacySong::parse(&header, limits.song)
        .map_err(|e| invalid("song.header", e.to_string()))?;
    let timeline = fragment(
        &selected(&song, &["patterns", "arrangement"]),
        limits.timeline.bytes.get(),
        "song.timeline",
    )?;
    let timeline = SavedLegacyTimeline::parse(&timeline, limits.timeline)
        .map_err(|e| invalid("song.timeline", e.to_string()))?;
    let pool = SavedLegacyNotePool::parse(
        field(&song, "note_graphs").map_or("[]", RawValue::get),
        limits.note_pool,
    )
    .map_err(|e| invalid("song.note_graphs", e.to_string()))?;
    Ok(SavedLegacyProject {
        report: Arc::new(LegacyProjectSourceReport {
            raw: text.to_owned(),
            version: LegacyProjectSourceVersion::V1_1,
            requested_focus,
            cursors,
        }),
        instruments,
        mixer,
        song: header,
        timeline,
        pool,
        mods,
    })
}
