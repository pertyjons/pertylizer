//! Strict JSON dispatch for audited DTOs and explicit legacy source-key decoding.
use serde::{
    Deserializer,
    de::{self, DeserializeSeed, EnumAccess, MapAccess, SeqAccess, VariantAccess, Visitor},
};
use std::fmt;

/// V1's JSON u32 map keys use unsigned decimal integer tokens. Escapes have
/// already been decoded; leading zeros, signs and whitespace are not aliases.
pub(crate) fn legacy_u32_map_key<E: de::Error>(key: &str) -> Result<u32, E> {
    if key.is_empty()
        || !key.bytes().all(|byte| byte.is_ascii_digit())
        || (key.len() > 1 && key.starts_with('0'))
    {
        return Err(E::custom("invalid source u32 map key"));
    }
    key.parse().map_err(E::custom)
}

pub(crate) struct Strict<D>(pub(crate) D);
struct Seed<S>(S);
impl<'de, S: DeserializeSeed<'de>> DeserializeSeed<'de> for Seed<S> {
    type Value = S::Value;
    fn deserialize<D: Deserializer<'de>>(self, de: D) -> Result<Self::Value, D::Error> {
        self.0.deserialize(Strict(de))
    }
}
struct Sequence<A>(A);
impl<'de, A: SeqAccess<'de>> SeqAccess<'de> for Sequence<A> {
    type Error = A::Error;
    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Self::Error> {
        self.0.next_element_seed(Seed(seed))
    }
    fn size_hint(&self) -> Option<usize> {
        self.0.size_hint()
    }
}
struct Map<A>(A);
impl<'de, A: MapAccess<'de>> MapAccess<'de> for Map<A> {
    type Error = A::Error;
    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Self::Error> {
        self.0.next_key_seed(Seed(seed))
    }
    fn next_value_seed<V: DeserializeSeed<'de>>(
        &mut self,
        seed: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.next_value_seed(Seed(seed))
    }
    fn size_hint(&self) -> Option<usize> {
        self.0.size_hint()
    }
}
struct Enum<A>(A);
struct Variant<A>(A);
impl<'de, A: EnumAccess<'de>> EnumAccess<'de> for Enum<A> {
    type Error = A::Error;
    type Variant = Variant<A::Variant>;
    fn variant_seed<V: DeserializeSeed<'de>>(
        self,
        seed: V,
    ) -> Result<(V::Value, Self::Variant), Self::Error> {
        self.0
            .variant_seed(Seed(seed))
            .map(|(value, variant)| (value, Variant(variant)))
    }
}
impl<'de, A: VariantAccess<'de>> VariantAccess<'de> for Variant<A> {
    type Error = A::Error;
    fn unit_variant(self) -> Result<(), Self::Error> {
        self.0.unit_variant()
    }
    fn newtype_variant_seed<T: DeserializeSeed<'de>>(
        self,
        seed: T,
    ) -> Result<T::Value, Self::Error> {
        self.0.newtype_variant_seed(Seed(seed))
    }
    fn tuple_variant<V: Visitor<'de>>(
        self,
        len: usize,
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.tuple_variant(len, Wrapped::typed(visitor))
    }
    fn struct_variant<V: Visitor<'de>>(
        self,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.struct_variant(fields, Object(visitor))
    }
}
struct Object<V>(V);
impl<'de, V: Visitor<'de>> Visitor<'de> for Object<V> {
    type Value = V::Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a named JSON object")
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        self.0.visit_map(Map(map))
    }
}
struct Wrapped<V> {
    inner: V,
    typed_sequence: bool,
}
impl<V> Wrapped<V> {
    fn typed(inner: V) -> Self {
        Self {
            inner,
            typed_sequence: true,
        }
    }
    fn untyped(inner: V) -> Self {
        Self {
            inner,
            typed_sequence: false,
        }
    }
}
macro_rules! scalar_visitors {
    ($($method:ident($($arg:ident:$ty:ty),*)),* $(,)?)=>{$(
        fn $method<E:de::Error>(self,$($arg:$ty),*)->Result<Self::Value,E> {self.inner.$method($($arg),*)}
    )*};
}
impl<'de, V: Visitor<'de>> Visitor<'de> for Wrapped<V> {
    type Value = V::Value;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.inner.expecting(f)
    }
    scalar_visitors! {
        visit_bool(v:bool),visit_i8(v:i8),visit_i16(v:i16),visit_i32(v:i32),visit_i64(v:i64),visit_i128(v:i128),
        visit_u8(v:u8),visit_u16(v:u16),visit_u32(v:u32),visit_u64(v:u64),visit_u128(v:u128),visit_f32(v:f32),visit_f64(v:f64),
        visit_char(v:char),visit_str(v:&str),visit_borrowed_str(v:&'de str),visit_string(v:String),
        visit_bytes(v:&[u8]),visit_borrowed_bytes(v:&'de [u8]),visit_byte_buf(v:Vec<u8>),visit_unit(),visit_none(),
    }
    fn visit_some<D: Deserializer<'de>>(self, de: D) -> Result<Self::Value, D::Error> {
        self.inner.visit_some(Strict(de))
    }
    fn visit_newtype_struct<D: Deserializer<'de>>(self, de: D) -> Result<Self::Value, D::Error> {
        self.inner.visit_newtype_struct(Strict(de))
    }
    fn visit_seq<A: SeqAccess<'de>>(self, seq: A) -> Result<Self::Value, A::Error> {
        if !self.typed_sequence {
            return Err(de::Error::custom(
                "positional JSON arrays are not accepted for this object",
            ));
        }
        self.inner.visit_seq(Sequence(seq))
    }
    fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Self::Value, A::Error> {
        self.inner.visit_map(Map(map))
    }
    fn visit_enum<A: EnumAccess<'de>>(self, value: A) -> Result<Self::Value, A::Error> {
        self.inner.visit_enum(Enum(value))
    }
}
macro_rules! forward {
    ($($method:ident($($arg:ident:$ty:ty),*)),* $(,)?)=>{$(
        fn $method<V:Visitor<'de>>(self,$($arg:$ty,)*visitor:V)->Result<V::Value,Self::Error> {self.0.$method($($arg,)*Wrapped::typed(visitor))}
    )*};
}
impl<'de, D: Deserializer<'de>> Deserializer<'de> for Strict<D> {
    type Error = D::Error;
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Self::Error> {
        self.0.deserialize_any(Wrapped::untyped(visitor))
    }
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _name: &'static str,
        _fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Self::Error> {
        self.0.deserialize_map(Object(visitor))
    }
    forward! {
        deserialize_bool(),deserialize_i8(),deserialize_i16(),deserialize_i32(),deserialize_i64(),deserialize_i128(),
        deserialize_u8(),deserialize_u16(),deserialize_u32(),deserialize_u64(),deserialize_u128(),deserialize_f32(),deserialize_f64(),
        deserialize_char(),deserialize_str(),deserialize_string(),deserialize_bytes(),deserialize_byte_buf(),deserialize_option(),
        deserialize_unit(),deserialize_unit_struct(name:&'static str),deserialize_newtype_struct(name:&'static str),
        deserialize_seq(),deserialize_tuple(len:usize),deserialize_tuple_struct(name:&'static str,len:usize),deserialize_map(),
        deserialize_enum(name:&'static str,variants:&'static [&'static str]),deserialize_identifier(),deserialize_ignored_any(),
    }
    fn is_human_readable(&self) -> bool {
        self.0.is_human_readable()
    }
}

/// Compound raw reparses must retain the same object/enum dispatch policy.
/// Numeric RawValue leaf readers remain untouched and retain their actual lexemes.
pub(crate) fn from_str<T: serde::de::DeserializeOwned>(text: &str) -> Result<T, serde_json::Error> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value = T::deserialize(Strict(&mut de))?;
    de.end()?;
    Ok(value)
}

#[cfg(test)]
mod tests {
    use super::from_str;
    use crate::mod_grid::ModGridDefinition;
    use serde_json::{Value, json};
    fn paths(value: &Value, path: &str, result: &mut Vec<String>) {
        match value {
            Value::Object(fields) => {
                result.push(path.into());
                for (key, value) in fields {
                    paths(value, &format!("{path}/{key}"), result);
                }
            }
            Value::Array(values) => {
                for (index, value) in values.iter().enumerate() {
                    paths(value, &format!("{path}/{index}"), result);
                }
            }
            _ => {}
        }
    }
    #[test]
    fn standalone_mod_vocabulary_uses_typed_arrays_and_named_payloads() {
        // This checks local definition shape, not root bindings or execution.
        let fixture = json!({
            "id":"1","name":"Shape controls","description":"Inert","color":null,
            "version":2,"scope":"track","assigned_tracks":["200","100"],
            "nodes":[
                {"id":"2","description":"Hosted","config":{"module":{"definition":{"lfo":{"waveform":"Triangle","rate":0.5,"depth":0.625,"phase":0.125,"tempo_sync":false,"sync_division":0.25,"retrigger":true}},"seed":"18446744073709551615"}}},
                {"id":"3","description":"Macro","config":{"macro":{"name":"Amount","value":0.375}}},
                {"id":"4","description":"Clock","config":{"transport":{"source":"beat_phase"}}},
                {"id":"5","description":"CC","config":{"midi_cc":{"version":2,"cc":127,"channel":{"channel_request":255}}}},
                {"id":"6","description":"Source tap","config":{"audio_tap":{"source":{"track_source_channel":{"track":"300","position":"pre_fader"}}}}},
                {"id":"7","description":"Pitch","config":{"target":{"target":{"relative":"this_track_pitch"},"amount":12.5,"combine":"add"}}},
                {"id":"8","description":"Bus tap","config":{"audio_tap":{"source":{"point":{"owner":{"bus":"400"},"position":"pre_fader"}}}}},
                {"id":"9","description":"Omni","config":{"midi_cc":{"version":2,"cc":0,"channel":{"omni":{}}}}}
            ],
            "edges":[{"id":"20","from":{"node":"2","port":"out"},"to":{"node":"7","port":"in"}},{"id":"21","from":{"node":"3","port":"out"},"to":{"node":"2","port":"rate_cv"}}]
        });
        let definition = from_str::<ModGridDefinition>(&fixture.to_string()).unwrap();
        let saved = serde_json::to_value(&definition).unwrap();
        assert_eq!(
            from_str::<ModGridDefinition>(&saved.to_string()).unwrap(),
            definition
        );
        let mut objects = Vec::new();
        paths(&saved, "", &mut objects);
        assert!(objects.len() > 30);
        for path in objects {
            let mut value = saved.clone();
            let sequence = value
                .pointer(&path)
                .unwrap()
                .as_object()
                .unwrap()
                .values()
                .cloned()
                .collect();
            *value.pointer_mut(&path).unwrap() = Value::Array(sequence);
            assert!(
                from_str::<ModGridDefinition>(&value.to_string()).is_err(),
                "{path}"
            );
        }
    }
}
