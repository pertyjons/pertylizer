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
object!(Root {name,author,default_tempo,default_time_signature,tempo_changes,time_signature_changes;description,row_resolution,sections,transport_loop,project_author});
object!(Tempo {tick,bpm;ramp});
object!(Meter {tick,signature;});
object!(Section {id,name,kind,start,length,color;});
object!(Signature {numerator,denominator;});
object!(Grid {rows,ticks_per_row;});
object!(Loop {start,end,enabled;});
object!(Credit {;name,email,website,license});
object!(Color {red,green,blue;});
#[derive(Debug)]
pub(super) struct Entry {
    pub raw: Box<RawValue>,
    pub fields: Fields,
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacySong {
    raw: Box<RawValue>,
    pub(super) fields: Fields,
    pub(super) tempos: Vec<Entry>,
    pub(super) meters: Vec<Entry>,
    pub(super) sections: Vec<(LegacySectionKey, Entry)>,
}
pub(super) fn field<'a>(fields: &'a Fields, key: &str) -> Option<&'a str> {
    fields.get(key).map(|v| v.get())
}
pub(super) fn required<'a>(fields: &'a Fields, key: &str, path: &str) -> SongResult<&'a str> {
    field(fields, key)
        .ok_or_else(|| invalid(format!("{path}.{key}"), "required source field absent"))
}
pub(super) fn read<T: serde::de::DeserializeOwned>(text: &str, path: &str) -> SongResult<T> {
    synth_project_v2::json::from_str(text).map_err(|e| invalid(path, e.to_string()))
}
pub(super) fn signature(text: &str, path: &str) -> SongResult<Fields> {
    let value: Signature = read(text, path)?;
    Ok(value.fields())
}
pub(super) fn grid(text: &str) -> SongResult<Fields> {
    let value: Grid = read(text, "row_resolution")?;
    Ok(value.fields())
}
pub(super) fn loop_region(text: &str) -> SongResult<Fields> {
    let value: Loop = read(text, "transport_loop")?;
    Ok(value.fields())
}
pub(super) fn credit(text: &str) -> SongResult<Fields> {
    let value: Credit = read(text, "project_author")?;
    Ok(value.fields())
}
pub(super) fn color(text: &str, path: &str) -> SongResult<Fields> {
    let value: Color = read(text, path)?;
    Ok(value.fields())
}
fn array(text: &str, limit: usize, path: &str) -> SongResult<Vec<Box<RawValue>>> {
    super::super::source::array(text, limit, path).map_err(|error| match error {
        LegacyMixerError::Count {
            field,
            required,
            limit,
        } => LegacySongError::Count {
            field,
            required: LegacySongEntryCount::new(required.get()),
            limit: LegacySongEntryCount::new(limit.get()),
        },
        LegacyMixerError::Field { field, reason } => invalid(field, reason),
        other => LegacySongError::Mixer(other),
    })
}
impl SavedLegacySong {
    pub fn raw(&self) -> &str {
        self.raw.get()
    }
    pub fn tempo_raw(&self, index: LegacySongEntryIndex) -> Option<&str> {
        self.tempos.get(index.get()).map(|e| e.raw.get())
    }
    pub fn meter_raw(&self, index: LegacySongEntryIndex) -> Option<&str> {
        self.meters.get(index.get()).map(|e| e.raw.get())
    }
    pub fn section_raw(&self, key: LegacySectionKey) -> Option<&str> {
        self.sections
            .iter()
            .find(|(id, _)| *id == key)
            .map(|(_, e)| e.raw.get())
    }
    pub fn parse(text: &str, limits: LegacySongSourceLimits) -> SongResult<Self> {
        let required_bytes = LegacySongBytes::new(text.len());
        if required_bytes > limits.bytes {
            return Err(LegacySongError::Bytes {
                required: required_bytes,
                limit: limits.bytes,
            });
        }
        let raw = read(text, "capture")?;
        let root: Root = read(text, "capture")?;
        let fields = root.fields();
        let mut tempos = Vec::new();
        for (index, raw) in array(
            required(&fields, "tempo_changes", "song")?,
            limits.tempo_changes.get(),
            "tempo_changes",
        )?
        .into_iter()
        .enumerate()
        {
            let value: Tempo = read(raw.get(), &format!("tempo_changes[{index}]"))?;
            tempos.push(Entry {
                raw,
                fields: value.fields(),
            });
        }
        let mut meters = Vec::new();
        for (index, raw) in array(
            required(&fields, "time_signature_changes", "song")?,
            limits.meter_changes.get(),
            "time_signature_changes",
        )?
        .into_iter()
        .enumerate()
        {
            let value: Meter = read(raw.get(), &format!("time_signature_changes[{index}]"))?;
            meters.push(Entry {
                raw,
                fields: value.fields(),
            });
        }
        let mut sections = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, raw) in array(
            field(&fields, "sections").unwrap_or("[]"),
            limits.sections.get(),
            "sections",
        )?
        .into_iter()
        .enumerate()
        {
            let path = format!("sections[{index}]");
            let value: Section = read(raw.get(), &path)?;
            let fields = value.fields();
            let key: LegacySectionKey =
                read(required(&fields, "id", &path)?, &format!("{path}.id"))?;
            if !seen.insert(key) {
                return Err(invalid(path, "duplicate source SectionId"));
            }
            sections.push((key, Entry { raw, fields }));
        }
        Ok(Self {
            raw,
            fields,
            tempos,
            meters,
            sections,
        })
    }
}
