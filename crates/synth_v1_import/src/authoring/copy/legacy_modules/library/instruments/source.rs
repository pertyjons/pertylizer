use super::*;
use crate::authoring::saved_modules::OptionalField;
use serde::{
    Deserialize,
    de::{self, DeserializeSeed, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::fmt;
macro_rules! closed_object {
    ($name:ident { $($required:ident),* ; $($optional:ident),* }) => {
        #[derive(Debug,Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name {
            $($required:Box<RawValue>,)*
            $(#[serde(default)] $optional:OptionalField<Box<RawValue>>,)*
        }
        impl $name {
            fn into_map(self)->BTreeMap<&'static str,Box<RawValue>> {
                let mut map=BTreeMap::new();
                $(let _previous=map.insert(stringify!($required),self.$required);)*
                $(if let OptionalField::Value(value)=self.$optional {let _previous=map.insert(stringify!($optional),value);})*
                map
            }
        }
    };
}
closed_object!(RawInstrument {
    id,name,channel,volume,pan,muted,solo,patch;
    key_range,transpose,oversampling,category,description,color,allocation_mode,stealing_strategy,
    unison_detune,unison_spread,max_voices,velocity_amp_sensitivity,velocity_filter_sensitivity,sidechain_source_id
});
closed_object!(RawPatch { name,modules,connections; version,description,notes,author,color,tags,groups,settings });
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyInstrument {
    id: LegacyId,
    index: LegacyInstrumentIndex,
    raw: Box<RawValue>,
    fields: BTreeMap<&'static str, Box<RawValue>>,
    patch: BTreeMap<&'static str, Box<RawValue>>,
}
impl SavedLegacyInstrument {
    pub const fn source(&self) -> LegacyId {
        self.id
    }
    pub const fn index(&self) -> LegacyInstrumentIndex {
        self.index
    }
    pub fn raw(&self) -> &str {
        self.raw.get()
    }
    pub(super) fn field(&self, key: &str) -> Option<&str> {
        self.fields.get(key).map(|v| v.get())
    }
    pub(super) fn patch(&self, key: &str) -> Option<&str> {
        self.patch.get(key).map(|v| v.get())
    }
    pub(super) fn read<T: serde::de::DeserializeOwned>(
        &self,
        key: &str,
        default: &str,
    ) -> Result<T> {
        synth_project_v2::json::from_str(self.field(key).unwrap_or(default))
            .map_err(|e| field(self.id, key, e.to_string()))
    }
    pub(super) fn metadata_text(&self) -> Result<String> {
        let values: BTreeMap<_, _> = self
            .patch
            .iter()
            .filter(|(key, _)| {
                matches!(
                    **key,
                    "name" | "version" | "description" | "notes" | "author" | "color" | "tags"
                )
            })
            .collect();
        serde_json::to_string(&values).map_err(|e| field(self.id, "patch.metadata", e.to_string()))
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyInstruments {
    entries: Vec<SavedLegacyInstrument>,
}
impl SavedLegacyInstruments {
    pub fn entries(&self) -> &[SavedLegacyInstrument] {
        &self.entries
    }
    pub fn parse(text: &str, limits: LegacyInstrumentSourceLimits) -> Result<Self> {
        let required = LegacyInstrumentBytes::new(text.len());
        if required > limits.bytes {
            return Err(LegacyInstrumentError::Bytes {
                required,
                limit: limits.bytes,
            });
        }
        let mut failure = None;
        let mut de = serde_json::Deserializer::from_str(text);
        let entries = ArraySeed {
            limit: limits.entries,
            failure: &mut failure,
        }
        .deserialize(&mut de)
        .map_err(|source| {
            failure.unwrap_or(LegacyInstrumentError::Json {
                index: None,
                source,
            })
        })?;
        de.end().map_err(|source| LegacyInstrumentError::Json {
            index: None,
            source,
        })?;
        let mut seen = BTreeMap::new();
        for entry in &entries {
            if seen
                .insert(OrderedInstrument(entry.id), entry.index)
                .is_some()
            {
                return Err(LegacyInstrumentError::Duplicate(entry.id));
            }
        }
        Ok(Self { entries })
    }
}
struct ArraySeed<'a> {
    limit: LegacyInstrumentCount,
    failure: &'a mut Option<LegacyInstrumentError>,
}
impl<'de> DeserializeSeed<'de> for ArraySeed<'_> {
    type Value = Vec<SavedLegacyInstrument>;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for ArraySeed<'_> {
    type Value = Vec<SavedLegacyInstrument>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bounded legacy instrument array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut entries = Vec::new();
        loop {
            let seed = EntrySeed {
                index: LegacyInstrumentIndex::new(entries.len()),
                limit: self.limit,
                failure: self.failure,
            };
            let Some(entry) = access.next_element_seed(seed)? else {
                break;
            };
            entries.push(entry);
        }
        Ok(entries)
    }
}
struct EntrySeed<'a> {
    index: LegacyInstrumentIndex,
    limit: LegacyInstrumentCount,
    failure: &'a mut Option<LegacyInstrumentError>,
}
impl<'de> DeserializeSeed<'de> for EntrySeed<'_> {
    type Value = SavedLegacyInstrument;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = LegacyInstrumentCount::new(
            self.index
                .get()
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("instrument count overflow"))?,
        );
        if required > self.limit {
            *self.failure = Some(LegacyInstrumentError::Count {
                required,
                limit: self.limit,
            });
            return Err(de::Error::custom("instrument count exceeds capacity"));
        }
        let raw = Box::<RawValue>::deserialize(de)?;
        let decoded: RawInstrument = synth_project_v2::json::from_str(raw.get())
            .map_err(|source| entry_error(self.index, self.failure, source))?;
        let fields = decoded.into_map();
        let id = fields
            .get("id")
            .ok_or_else(|| de::Error::custom("missing instrument id"))?;
        let id = synth_project_v2::json::from_str(id.get())
            .map_err(|source| entry_error(self.index, self.failure, source))?;
        let patch = fields
            .get("patch")
            .ok_or_else(|| de::Error::custom("missing patch"))?;
        let patch: RawPatch = synth_project_v2::json::from_str(patch.get())
            .map_err(|source| entry_error(self.index, self.failure, source))?;
        Ok(SavedLegacyInstrument {
            id,
            index: self.index,
            raw,
            fields,
            patch: patch.into_map(),
        })
    }
}

fn entry_error<E: de::Error>(
    index: LegacyInstrumentIndex,
    failure: &mut Option<LegacyInstrumentError>,
    source: serde_json::Error,
) -> E {
    let message = source.to_string();
    *failure = Some(LegacyInstrumentError::Json {
        index: Some(index),
        source,
    });
    E::custom(message)
}
