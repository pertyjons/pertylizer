use super::*;
use crate::authoring::saved_modules::OptionalField;
use serde::de::{self, DeserializeSeed, SeqAccess, Visitor};
use serde_json::value::RawValue;
use std::{collections::BTreeSet, fmt};
type Fields = BTreeMap<&'static str, Box<RawValue>>;
macro_rules! object {
    ($name:ident {$($required:ident),* ; $($optional:ident),*})=> {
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
                $(if let OptionalField::Value(value)=self.$optional {let _previous=fields.insert(stringify!($optional),value);})*
                fields
            }
        }
    };
}
object!(Root {tracks;return_busses,global});
object!(Track {id,name,volume,pan,mute,solo,color,mode;description,instrument,sends});
object!(Return {id,name,volume,pan;mute,solo,color,description,sends});
object!(TrackSend {target,level;pre_fader,enabled});
object!(ReturnSend {target,level;enabled});
object!(Global {;master_volume,octave_offset,glide_time,return_bus_effects,master_effects});
object!(Carrier {id,effects;});
#[derive(Debug)]
pub(super) struct Entry {
    pub raw: Box<RawValue>,
    pub fields: Fields,
    pub sends: Vec<Fields>,
}
impl Entry {
    pub fn field(&self, key: &str) -> Option<&str> {
        field(&self.fields, key)
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyMixer {
    raw: Box<RawValue>,
    pub(super) root: Fields,
    pub(super) tracks: Vec<(LegacyTrackKey, Entry)>,
    pub(super) returns: Vec<(LegacyReturnKey, Entry)>,
    pub(super) global: Fields,
    pub(super) carriers: BTreeMap<LegacyReturnKey, (LegacyMixerSourceIndex, Fields)>,
}
pub(super) fn field<'a>(fields: &'a Fields, key: &str) -> Option<&'a str> {
    fields.get(key).map(|v| v.get())
}
pub(super) fn read<T: serde::de::DeserializeOwned>(raw: &str, path: &str) -> MixerResult<T> {
    synth_project_v2::json::from_str(raw).map_err(|e| invalid(path, e.to_string()))
}
impl SavedLegacyMixer {
    pub fn raw(&self) -> &str {
        self.raw.get()
    }
    pub fn track_keys(&self) -> impl ExactSizeIterator<Item = LegacyTrackKey> + '_ {
        self.tracks.iter().map(|(key, _)| *key)
    }
    pub fn return_keys(&self) -> impl ExactSizeIterator<Item = LegacyReturnKey> + '_ {
        self.returns.iter().map(|(key, _)| *key)
    }
    pub fn track_raw(&self, key: LegacyTrackKey) -> Option<&str> {
        self.tracks
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, e)| e.raw.get())
    }
    pub fn return_raw(&self, key: LegacyReturnKey) -> Option<&str> {
        self.returns
            .iter()
            .find(|(k, _)| *k == key)
            .map(|(_, e)| e.raw.get())
    }
    pub fn global_raw(&self) -> Option<&str> {
        field(&self.root, "global")
    }
    pub fn parse(text: &str, limits: LegacyMixerSourceLimits) -> MixerResult<Self> {
        let required = LegacyMixerBytes::new(text.len());
        if required > limits.bytes {
            return Err(LegacyMixerError::Bytes {
                required,
                limit: limits.bytes,
            });
        }
        let raw = read(text, "capture")?;
        let root: Root = read(text, "capture")?;
        let root = root.fields();
        let mut tracks = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, raw) in array(
            field(&root, "tracks").ok_or_else(|| invalid("tracks", "required field absent"))?,
            limits.tracks.get(),
            "tracks",
        )?
        .into_iter()
        .enumerate()
        {
            let path = format!("tracks[{index}]");
            let fields: Track = read(raw.get(), &path)?;
            let fields = fields.fields();
            let key: LegacyTrackKey = read(
                field(&fields, "id").ok_or_else(|| invalid(&path, "required id absent"))?,
                &path,
            )?;
            if !seen.insert(key) {
                return Err(invalid(&path, "duplicate source TrackId"));
            }
            let mut sends = Vec::new();
            for (index, raw) in array(
                field(&fields, "sends").unwrap_or("[]"),
                limits.sends.get(),
                &format!("{path}.sends"),
            )?
            .into_iter()
            .enumerate()
            {
                let value: TrackSend = read(raw.get(), &format!("{path}.sends[{index}]"))?;
                sends.push(value.fields());
            }
            tracks.push((key, Entry { raw, fields, sends }));
        }
        let mut returns = Vec::new();
        let mut seen = BTreeSet::new();
        for (index, raw) in array(
            field(&root, "return_busses").unwrap_or("[]"),
            limits.returns.get(),
            "return_busses",
        )?
        .into_iter()
        .enumerate()
        {
            let path = format!("return_busses[{index}]");
            let fields: Return = read(raw.get(), &path)?;
            let fields = fields.fields();
            let key: LegacyReturnKey = read(
                field(&fields, "id").ok_or_else(|| invalid(&path, "required id absent"))?,
                &path,
            )?;
            if !seen.insert(key) {
                return Err(invalid(&path, "duplicate source ReturnBusId"));
            }
            let mut sends = Vec::new();
            for (index, raw) in array(
                field(&fields, "sends").unwrap_or("[]"),
                limits.sends.get(),
                &format!("{path}.sends"),
            )?
            .into_iter()
            .enumerate()
            {
                let value: ReturnSend = read(raw.get(), &format!("{path}.sends[{index}]"))?;
                sends.push(value.fields());
            }
            returns.push((key, Entry { raw, fields, sends }));
        }
        let global: Global = read(field(&root, "global").unwrap_or("{}"), "global")?;
        let global = global.fields();
        let mut carriers = BTreeMap::new();
        for (index, raw) in array(
            field(&global, "return_bus_effects").unwrap_or("[]"),
            limits.return_effects.get(),
            "global.return_bus_effects",
        )?
        .into_iter()
        .enumerate()
        {
            let path = format!("global.return_bus_effects[{index}]");
            let fields: Carrier = read(raw.get(), &path)?;
            let fields = fields.fields();
            let key: LegacyReturnKey = read(
                field(&fields, "id").ok_or_else(|| invalid(&path, "required id absent"))?,
                &path,
            )?;
            if carriers
                .insert(key, (LegacyMixerSourceIndex::new(index), fields))
                .is_some()
            {
                return Err(invalid(path, "duplicate source return effect carrier"));
            }
        }
        Ok(Self {
            raw,
            root,
            tracks,
            returns,
            global,
            carriers,
        })
    }
}
struct ArraySeed<'a> {
    limit: usize,
    path: &'a str,
    failure: &'a mut Option<LegacyMixerError>,
}
impl<'de> DeserializeSeed<'de> for ArraySeed<'_> {
    type Value = Vec<Box<RawValue>>;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for ArraySeed<'_> {
    type Value = Vec<Box<RawValue>>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bounded source array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        loop {
            let Some(value) = access.next_element_seed(ItemSeed {
                index: values.len(),
                limit: self.limit,
                path: self.path,
                failure: self.failure,
            })?
            else {
                break;
            };
            values.push(value);
        }
        Ok(values)
    }
}
struct ItemSeed<'a> {
    index: usize,
    limit: usize,
    path: &'a str,
    failure: &'a mut Option<LegacyMixerError>,
}
impl<'de> DeserializeSeed<'de> for ItemSeed<'_> {
    type Value = Box<RawValue>;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = self
            .index
            .checked_add(1)
            .ok_or_else(|| de::Error::custom("source count overflow"))?;
        if required > self.limit {
            *self.failure = Some(LegacyMixerError::Count {
                field: self.path.to_owned(),
                required: LegacyMixerEntryCount::new(required),
                limit: LegacyMixerEntryCount::new(self.limit),
            });
            return Err(de::Error::custom("source count exceeds capacity"));
        }
        Box::<RawValue>::deserialize(de)
    }
}
pub(super) fn array(text: &str, limit: usize, path: &str) -> MixerResult<Vec<Box<RawValue>>> {
    let mut failure = None;
    let mut de = serde_json::Deserializer::from_str(text);
    let values = ArraySeed {
        limit,
        path,
        failure: &mut failure,
    }
    .deserialize(&mut de)
    .map_err(|e| failure.unwrap_or_else(|| invalid(path, e.to_string())))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(values)
}
