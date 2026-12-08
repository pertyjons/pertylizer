use super::*;
use crate::authoring::saved_modules::OptionalField;
use serde::de::{DeserializeSeed, SeqAccess, Visitor};
use std::{collections::BTreeMap, fmt};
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
object!(Scale {;root,mask});
object!(Chord {;intervals,count,strum,direction});
object!(Arp {;mode,rate,octaves,gate,swing,velocity,latch,legato,continuous_phase,custom});
object!(Humanize {;velocity,gate,seed});
object!(Euclidean {;steps,pulses,rotation,step_len,pitch,velocity});
object!(Probability {;probability,seed});
object!(Lfo {;shape,period,phase,depth});
object!(Steps {;steps,step_len});
object!(Envelope {;attack,decay,peak,trigger});
object!(Script {source;});
object!(Delay {;delay_ticks,repeats,feedback});
object!(Ratchet {;sub_ticks,count,decay});
#[derive(Deserialize)]
enum Tagged {
    Processor(Box<RawValue>),
    Euclidean(Box<RawValue>),
    ProbabilityGate(Box<RawValue>),
    NoteLfo(Box<RawValue>),
    StepLfo(Box<RawValue>),
    NoteEnvelope(Box<RawValue>),
    NoteScriptTransform(Box<RawValue>),
    NoteDelay(Box<RawValue>),
    Ratchet(Box<RawValue>),
}
#[derive(Deserialize)]
enum Processor {
    ScaleQuantize(Box<RawValue>),
    Chord(Box<RawValue>),
    Arpeggiator(Box<RawValue>),
    Humanize(Box<RawValue>),
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyNoteConfig {
    raw: String,
    pub(super) kind: LegacyNoteKind,
    pub(super) fields: Fields,
    pub(super) values: Vec<Box<RawValue>>,
}
pub(super) fn field<'a>(f: &'a Fields, key: &str) -> Option<&'a str> {
    f.get(key).map(|v| v.get())
}
pub(super) fn read<T: serde::de::DeserializeOwned>(text: &str, path: &str) -> ConfigResult<T> {
    synth_project_v2::json::from_str(text).map_err(|e| invalid(path, e.to_string()))
}
struct Bounded<'a> {
    limit: LegacyNoteConfigEntries,
    path: &'a str,
    excess: &'a mut Option<LegacyNoteConfigEntries>,
}
impl<'de> DeserializeSeed<'de> for Bounded<'_> {
    type Value = Vec<Box<RawValue>>;
    fn deserialize<D: serde::Deserializer<'de>>(self, d: D) -> Result<Self::Value, D::Error> {
        d.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for Bounded<'_> {
    type Value = Vec<Box<RawValue>>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "bounded {} array", self.path)
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut values = Vec::new();
        while let Some(raw) = seq.next_element::<&RawValue>()? {
            if values.len() == self.limit.get() {
                *self.excess = Some(LegacyNoteConfigEntries::new(values.len().saturating_add(1)));
                return Err(serde::de::Error::custom("source array capacity"));
            }
            values.push(raw.to_owned());
        }
        Ok(values)
    }
}
fn array(
    raw: &str,
    limit: LegacyNoteConfigEntries,
    path: &str,
) -> ConfigResult<Vec<Box<RawValue>>> {
    let mut excess = None;
    let mut d = serde_json::Deserializer::from_str(raw);
    let result = Bounded {
        limit,
        path,
        excess: &mut excess,
    }
    .deserialize(&mut d);
    if let Some(required) = excess {
        return Err(LegacyNoteConfigError::Entries {
            field: path.to_owned(),
            required,
            limit,
        });
    }
    let values = result.map_err(|e| invalid(path, e.to_string()))?;
    d.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(values)
}
fn capture(tag: Tagged) -> ConfigResult<(LegacyNoteKind, Fields)> {
    use LegacyNoteKind as K;
    Ok(match tag {
        Tagged::Processor(raw) => match read::<Processor>(raw.get(), "Processor")? {
            Processor::ScaleQuantize(raw) => (
                K::ScaleQuantize,
                read::<Scale>(raw.get(), "ScaleQuantize")?.fields(),
            ),
            Processor::Chord(raw) => (K::Chord, read::<Chord>(raw.get(), "Chord")?.fields()),
            Processor::Arpeggiator(raw) => (
                K::Arpeggiator,
                read::<Arp>(raw.get(), "Arpeggiator")?.fields(),
            ),
            Processor::Humanize(raw) => (
                K::Humanize,
                read::<Humanize>(raw.get(), "Humanize")?.fields(),
            ),
        },
        Tagged::Euclidean(raw) => (
            K::Euclidean,
            read::<Euclidean>(raw.get(), "Euclidean")?.fields(),
        ),
        Tagged::ProbabilityGate(raw) => (
            K::ProbabilityGate,
            read::<Probability>(raw.get(), "ProbabilityGate")?.fields(),
        ),
        Tagged::NoteLfo(raw) => (K::NoteLfo, read::<Lfo>(raw.get(), "NoteLfo")?.fields()),
        Tagged::StepLfo(raw) => (K::StepLfo, read::<Steps>(raw.get(), "StepLfo")?.fields()),
        Tagged::NoteEnvelope(raw) => (
            K::Envelope,
            read::<Envelope>(raw.get(), "NoteEnvelope")?.fields(),
        ),
        Tagged::NoteScriptTransform(raw) => (
            K::Script,
            read::<Script>(raw.get(), "NoteScriptTransform")?.fields(),
        ),
        Tagged::NoteDelay(raw) => (K::Delay, read::<Delay>(raw.get(), "NoteDelay")?.fields()),
        Tagged::Ratchet(raw) => (K::Ratchet, read::<Ratchet>(raw.get(), "Ratchet")?.fields()),
    })
}
impl SavedLegacyNoteConfig {
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn kind(&self) -> LegacyNoteKind {
        self.kind
    }
    pub fn parse(text: &str, limits: LegacyNoteConfigLimits) -> ConfigResult<Self> {
        let required = LegacyNoteConfigBytes::new(text.len());
        if required > limits.bytes {
            return Err(LegacyNoteConfigError::Bytes {
                required,
                limit: limits.bytes,
            });
        }
        let (kind, fields) = capture(read(text, "NoteModuleConfig")?)?;
        let values = match kind {
            LegacyNoteKind::StepLfo => array(
                field(&fields, "steps").unwrap_or("[1.0,0.5,0.75,0.25]"),
                limits.step_levels,
                "steps",
            )?,
            LegacyNoteKind::Arpeggiator => array(
                field(&fields, "custom").unwrap_or("[]"),
                LegacyNoteConfigEntries::new(limits.custom_offsets.get().min(16)),
                "custom",
            )?,
            _ => Vec::new(),
        };
        Ok(Self {
            raw: text.to_owned(),
            kind,
            fields,
            values,
        })
    }
    pub fn project(self) -> ConfigResult<LegacyNoteConfigProjection> {
        projection::project(self)
    }
}
