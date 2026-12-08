use super::*;
use crate::authoring::saved_modules::OptionalField;
use std::collections::BTreeSet;
pub(super) type Fields = BTreeMap<&'static str, Box<RawValue>>;
macro_rules! object {
    ($name:ident {$($required:ident),* ; $($optional:ident),*})=>{
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name {
            $($required:Box<RawValue>,)*
            $(#[serde(default)] $optional:OptionalField<Box<RawValue>>,)*
        }
        impl $name {
            fn fields(self)->Fields {
                let mut fields=BTreeMap::new();
                $(let _previous=fields.insert(stringify!($required),self.$required);)*
                $(if let OptionalField::Value(value)=self.$optional{let _previous=fields.insert(stringify!($optional),value);})*
                fields
            }
        }
    };
}
object!(Root {patterns,arrangement;});
object!(Pattern {id,name,length,notes,automation,next_note_id;description,processors,note_graph});
object!(Note {id,start,pitch,velocity;duration,track,legato,glide,expression,ornament,lane,note_graph});
object!(Placement {pattern_id,track_id,start,transpose,gain;length_override,loop_mode});
object!(Glide {from,time,interp;});
object!(Expression {;vibrato,accent,gate,ghost,probability});
object!(Vibrato {depth,rate,delay,shape;});
object!(Ornament {;count,spacing,spacing_curve,dynamics,placement,pitch_offset,grace_gate});
#[derive(Debug)]
pub(super) struct Entry {
    pub raw: Box<RawValue>,
    pub fields: Fields,
}
#[derive(Debug)]
pub(super) struct PatternEntry {
    pub entry: Entry,
    pub notes: Vec<(LegacyLocalNoteKey, Entry)>,
    pub cursor: LegacyNoteCursor,
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyTimeline {
    raw: Box<RawValue>,
    pub(super) patterns: Vec<(LegacyPatternKey, PatternEntry)>,
    pub(super) placements: Vec<Entry>,
}
pub(super) fn field<'a>(fields: &'a Fields, key: &str) -> Option<&'a str> {
    fields.get(key).map(|v| v.get())
}
pub(super) fn required<'a>(fields: &'a Fields, key: &str, path: &str) -> TimelineResult<&'a str> {
    field(fields, key)
        .ok_or_else(|| invalid(format!("{path}.{key}"), "required source field absent"))
}
pub(super) fn read<T: serde::de::DeserializeOwned>(text: &str, path: &str) -> TimelineResult<T> {
    synth_project_v2::json::from_str(text).map_err(|e| invalid(path, e.to_string()))
}
macro_rules! nested {
    ($fn:ident,$ty:ty) => {
        pub(super) fn $fn(text: &str, path: &str) -> TimelineResult<Fields> {
            Ok(read::<$ty>(text, path)?.fields())
        }
    };
}
nested!(glide, Glide);
nested!(expression, Expression);
nested!(vibrato, Vibrato);
nested!(ornament, Ornament);
fn array(raw: &str, limit: usize, path: &str) -> TimelineResult<Vec<Box<RawValue>>> {
    super::super::super::source::array(raw, limit, path).map_err(LegacyTimelineError::Mixer)
}
impl SavedLegacyTimeline {
    pub fn raw(&self) -> &str {
        self.raw.get()
    }
    pub fn pattern_raw(&self, key: LegacyPatternKey) -> Option<&str> {
        self.patterns
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, p)| p.entry.raw.get())
    }
    pub fn note_raw(&self, key: LegacyScopedNoteKey) -> Option<&str> {
        self.patterns
            .iter()
            .find(|(k, _)| *k == key.pattern)
            .and_then(|(_, p)| p.notes.iter().find(|(k, _)| *k == key.note))
            .map(|(_, n)| n.raw.get())
    }
    pub fn placement_raw(&self, index: LegacyTimelineIndex) -> Option<&str> {
        self.placements.get(index.get()).map(|e| e.raw.get())
    }
    pub fn parse(text: &str, limits: LegacyTimelineSourceLimits) -> TimelineResult<Self> {
        let required_bytes = LegacyTimelineBytes::new(text.len());
        if required_bytes > limits.bytes {
            return Err(LegacyTimelineError::Bytes {
                required: required_bytes,
                limit: limits.bytes,
            });
        }
        let fields = read::<Root>(text, "timeline")?.fields();
        let mut patterns = Vec::new();
        let mut keys = BTreeSet::new();
        let mut total = 0usize;
        for (index, raw) in array(
            required(&fields, "patterns", "timeline")?,
            limits.patterns.get(),
            "patterns",
        )?
        .into_iter()
        .enumerate()
        {
            let path = format!("patterns[{index}]");
            let fields = read::<Pattern>(raw.get(), &path)?.fields();
            let key: LegacyPatternKey = read(required(&fields, "id", &path)?, &path)?;
            if !keys.insert(key) {
                return Err(invalid(&path, "duplicate source pattern identity"));
            }
            let cursor: LegacyNoteCursor = read(required(&fields, "next_note_id", &path)?, &path)?;
            if cursor.get() == u64::MAX {
                return Err(invalid(
                    format!("{path}.next_note_id"),
                    "exhausted source allocator is unqualified",
                ));
            }
            let mut notes = Vec::new();
            let mut note_keys = BTreeSet::new();
            let cap = limits
                .notes_per_pattern
                .get()
                .min(limits.notes.get().saturating_sub(total));
            for (ni, nraw) in array(
                required(&fields, "notes", &path)?,
                cap,
                &format!("{path}.notes"),
            )?
            .into_iter()
            .enumerate()
            {
                let np = format!("{path}.notes[{ni}]");
                let nf = read::<Note>(nraw.get(), &np)?.fields();
                let nk: LegacyLocalNoteKey = read(required(&nf, "id", &np)?, &np)?;
                if !note_keys.insert(nk) {
                    return Err(invalid(&np, "duplicate source-local note identity"));
                }
                if nk.get() >= cursor.get() {
                    return Err(invalid(
                        format!("{path}.next_note_id"),
                        "exclusive source cursor must exceed every live note identity",
                    ));
                }
                notes.push((
                    nk,
                    Entry {
                        raw: nraw,
                        fields: nf,
                    },
                ));
                total += 1;
            }
            patterns.push((
                key,
                PatternEntry {
                    entry: Entry { raw, fields },
                    notes,
                    cursor,
                },
            ));
        }
        let placements = array(
            required(&fields, "arrangement", "timeline")?,
            limits.placements.get(),
            "arrangement",
        )?
        .into_iter()
        .enumerate()
        .map(|(index, raw)| {
            let fields = read::<Placement>(raw.get(), &format!("arrangement[{index}]"))?.fields();
            Ok(Entry { raw, fields })
        })
        .collect::<TimelineResult<_>>()?;
        Ok(Self {
            raw: read(text, "timeline")?,
            patterns,
            placements,
        })
    }
}

pub(super) fn empty_array(raw: &str, path: &str) -> TimelineResult<()> {
    array(raw, 0, path).map(|_| ()).map_err(|e| {
        invalid(
            path,
            format!("nonempty or invalid source graph/automation join is not integrated: {e}"),
        )
    })
}
