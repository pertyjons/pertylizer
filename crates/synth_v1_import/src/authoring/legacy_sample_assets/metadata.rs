use super::*;
use serde::{
    Deserialize,
    de::{self, DeserializeSeed, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::fmt;
use synth_core::MidiNote;
use synth_project_v2::sampling::{SampleFrame, SampleFrameLength, SampleLoop, SampleRegion};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyMetadataIndex(usize);
impl LegacyMetadataIndex {
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyMetadataPresence {
    Absent,
    Present,
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyMetadataLimits {
    pub bytes: LegacyMetadataBytes,
    pub entries: LegacyMetadataEntryCount,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Loop {
    start: u64,
    end: u64,
    crossfade: u64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Crop {
    start: u64,
    end: u64,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    id: SampleId,
    name: String,
    sample_rate: u32,
    channels: u16,
    frame_count: u64,
    root_note: Option<MidiNote>,
    loop_region: Option<Loop>,
    crop: Option<Crop>,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyMetadataEntry {
    index: LegacyMetadataIndex,
    raw: Box<RawValue>,
    fields: Entry,
}
impl LegacyMetadataEntry {
    pub const fn index(&self) -> LegacyMetadataIndex {
        self.index
    }
    pub const fn source(&self) -> SampleId {
        self.fields.id
    }
    pub fn raw(&self) -> &str {
        self.raw.get()
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyBundleMetadata {
    presence: LegacyMetadataPresence,
    entries: Vec<LegacyMetadataEntry>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Root {
    samples: Box<RawValue>,
}
struct ArraySeed<'a> {
    limit: LegacyMetadataEntryCount,
    failure: &'a mut Option<LegacySampleAssetError>,
}
impl<'de> DeserializeSeed<'de> for ArraySeed<'_> {
    type Value = Vec<LegacyMetadataEntry>;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for ArraySeed<'_> {
    type Value = Vec<LegacyMetadataEntry>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bundle sample metadata array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut entries = Vec::new();
        loop {
            let seed = EntrySeed {
                index: LegacyMetadataIndex(entries.len()),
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
    index: LegacyMetadataIndex,
    limit: LegacyMetadataEntryCount,
    failure: &'a mut Option<LegacySampleAssetError>,
}
impl<'de> DeserializeSeed<'de> for EntrySeed<'_> {
    type Value = LegacyMetadataEntry;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = LegacyMetadataEntryCount::new(
            self.index
                .get()
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("entry count overflow"))?,
        );
        if required > self.limit {
            *self.failure = Some(LegacySampleAssetError::MetadataEntries {
                required,
                limit: self.limit,
            });
            return Err(de::Error::custom("metadata entry limit exceeded"));
        }
        let raw = Box::<RawValue>::deserialize(de)?;
        let fields = synth_project_v2::json::from_str(raw.get()).map_err(|error| {
            de::Error::custom(format!("metadata entry[{}]: {error}", self.index.get()))
        })?;
        Ok(LegacyMetadataEntry {
            index: self.index,
            raw,
            fields,
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyMetadataResolution {
    presence: LegacyMetadataPresence,
    selected: Option<LegacyMetadataIndex>,
    shadowed: Vec<LegacyMetadataIndex>,
    raw: Option<String>,
}
impl LegacyMetadataResolution {
    pub const fn presence(&self) -> LegacyMetadataPresence {
        self.presence
    }
    pub const fn selected(&self) -> Option<LegacyMetadataIndex> {
        self.selected
    }
    pub fn shadowed(&self) -> &[LegacyMetadataIndex] {
        &self.shadowed
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
}
impl LegacyBundleMetadata {
    #[must_use = "retain absence separately from a present empty metadata manifest"]
    pub fn absent() -> Self {
        Self {
            presence: LegacyMetadataPresence::Absent,
            entries: Vec::new(),
        }
    }
    pub fn parse(text: &str, limits: LegacyMetadataLimits) -> Result<Self> {
        let required = LegacyMetadataBytes::new(text.len());
        if required > limits.bytes {
            return Err(LegacySampleAssetError::MetadataBytes {
                required,
                limit: limits.bytes,
            });
        }
        let root: Root = synth_project_v2::json::from_str(text)?;
        let mut de = serde_json::Deserializer::from_str(root.samples.get());
        let mut failure = None;
        let result = ArraySeed {
            limit: limits.entries,
            failure: &mut failure,
        }
        .deserialize(&mut de);
        let entries =
            result.map_err(|error| failure.unwrap_or(LegacySampleAssetError::Metadata(error)))?;
        de.end()?;
        Ok(Self {
            presence: LegacyMetadataPresence::Present,
            entries,
        })
    }
    pub(crate) fn resolution(&self, source: SampleId) -> LegacyMetadataResolution {
        let selected = self.entries.iter().rfind(|entry| entry.source() == source);
        LegacyMetadataResolution {
            presence: self.presence,
            selected: selected.map(|entry| entry.index),
            shadowed: self
                .entries
                .iter()
                .filter(|entry| {
                    entry.source() == source
                        && selected.is_some_and(|last| entry.index != last.index)
                })
                .map(|entry| entry.index)
                .collect(),
            raw: selected.map(|entry| entry.raw().to_owned()),
        }
    }
    pub fn entries(&self) -> &[LegacyMetadataEntry] {
        &self.entries
    }
    pub const fn presence(&self) -> LegacyMetadataPresence {
        self.presence
    }
    /// The target identity must come from the central caller's staged allocation.
    /// This prepares value/assets only, never a library publication or playback plan.
    pub fn prepare_sample(
        &self,
        wave: LegacyWaveCapture,
        target: CanonicalSampleId,
    ) -> Result<LegacyBundleSampleDraft> {
        let selected = self
            .entries
            .iter()
            .rfind(|entry| entry.source() == wave.key.source());
        let mut conflicts = Vec::new();
        let (name, defaults) = if let Some(entry) = selected {
            let fields = &entry.fields;
            for (field, declared, decoded) in [
                (
                    LegacyShapeField::Rate,
                    u64::from(fields.sample_rate),
                    u64::from(wave.shape.rate().as_device_rate().as_u32()),
                ),
                (
                    LegacyShapeField::Channels,
                    u64::from(fields.channels),
                    u64::from(wave.shape.channels().as_u32()),
                ),
                (
                    LegacyShapeField::Frames,
                    fields.frame_count,
                    wave.shape.frames().as_u64(),
                ),
            ] {
                if declared != decoded {
                    conflicts.push(LegacyShapeConflict {
                        field,
                        declared: declared.to_string(),
                        decoded: decoded.to_string(),
                    });
                }
            }
            let crop = fields
                .crop
                .as_ref()
                .map(|c| SampleRegion::new(SampleFrame::new(c.start), SampleFrame::new(c.end)))
                .transpose()?;
            let loop_region = fields
                .loop_region
                .as_ref()
                .map(|l| {
                    Ok::<_, SamplingError>(SampleLoop::new(
                        SampleRegion::new(SampleFrame::new(l.start), SampleFrame::new(l.end))?,
                        SampleFrameLength::new(l.crossfade),
                    ))
                })
                .transpose()?;
            let root_note = fields
                .root_note
                .map(|note| {
                    synth_core_v2::MidiNote::new(note.as_u8())
                        .map_err(|_| LegacySampleAssetError::Shape)
                })
                .transpose()?;
            let defaults = SampleDefaults::new(root_note, crop, loop_region)?;
            if let Some(crop) = defaults.crop() {
                crop.validate_source(wave.shape.frames())?;
            }
            if let Some(loop_region) = defaults.loop_region() {
                loop_region.region().validate_source(wave.shape.frames())?;
            }
            (fields.name.clone(), defaults)
        } else {
            (
                "imported".to_owned(),
                SampleDefaults::new(None, None, None)?,
            )
        };
        let source = SampleSource::new(
            SampleOrigin::Imported { path_hint: None },
            Some(wave.original.id()),
        );
        let sample = SampleAsset::new(target, name, String::new(), wave.pcm.id(), defaults, source);
        let resolution = self.resolution(wave.key.source());
        Ok(LegacyBundleSampleDraft {
            sample,
            wave,
            resolution,
            conflicts,
        })
    }
}
