//! Bounded legacy metadata fragments; no whole Patch reader or publication authority.
use super::saved_modules::OptionalField;
use serde::{
    Deserialize, Deserializer,
    de::{self, DeserializeSeed, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::fmt;
use synth_project_v2::{
    document::{Author, PatchMetadata},
    identity::InstrumentId,
    values::ProjectColor,
};
use thiserror::Error;

macro_rules! quantity {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
        #[must_use]
        pub struct $name(usize);
        impl $name {
            pub const fn new(value: usize) -> Self {
                Self(value)
            }
            pub const fn get(self) -> usize {
                self.0
            }
        }
    };
}
quantity!(SavedMetadataBytes);
quantity!(SavedMetadataTagCount);
#[derive(Debug, Clone, Copy)]
pub struct SavedMetadataLimits {
    pub bytes: SavedMetadataBytes,
    pub tags: SavedMetadataTagCount,
}
#[derive(Debug, Error)]
pub enum SavedMetadataError {
    #[error("instrument {instrument}: metadata needs {required:?} bytes, limit {limit:?}")]
    Bytes {
        instrument: InstrumentId,
        required: SavedMetadataBytes,
        limit: SavedMetadataBytes,
    },
    #[error("instrument {instrument}: metadata needs {required:?} tags, limit {limit:?}")]
    Tags {
        instrument: InstrumentId,
        required: SavedMetadataTagCount,
        limit: SavedMetadataTagCount,
    },
    #[error("instrument {instrument}: metadata.{field}: {reason}")]
    Input {
        instrument: InstrumentId,
        field: &'static str,
        reason: &'static str,
    },
    #[error("instrument {instrument}: metadata.{field}: {source}")]
    Json {
        instrument: InstrumentId,
        field: String,
        #[source]
        source: serde_json::Error,
    },
}
type Result<T> = std::result::Result<T, SavedMetadataError>;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMetadataField {
    Name,
    Version,
    Description,
    Notes,
    Author,
    Color,
    Tags,
    AuthorName,
    AuthorEmail,
    AuthorWebsite,
    AuthorLicense,
}
impl SavedMetadataField {
    const fn path(self) -> &'static str {
        match self {
            Self::Name => "name",
            Self::Version => "version",
            Self::Description => "description",
            Self::Notes => "notes",
            Self::Author => "author",
            Self::Color => "color",
            Self::Tags => "tags",
            Self::AuthorName => "author.name",
            Self::AuthorEmail => "author.email",
            Self::AuthorWebsite => "author.website",
            Self::AuthorLicense => "author.license",
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMetadataPresence {
    Absent,
    Null,
    Value,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedMetadataDisposition {
    Retained,
    AbsentOption,
    DefaultVersion,
    DefaultEmptyTags,
    DefaultEmptyAuthorMember,
    NormalizedColor,
}
#[derive(Debug)]
#[must_use]
pub struct SavedMetadataResolution {
    field: SavedMetadataField,
    raw: Option<String>,
    presence: SavedMetadataPresence,
    disposition: SavedMetadataDisposition,
}
impl SavedMetadataResolution {
    pub const fn field(&self) -> SavedMetadataField {
        self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub const fn presence(&self) -> SavedMetadataPresence {
        self.presence
    }
    pub const fn disposition(&self) -> SavedMetadataDisposition {
        self.disposition
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedPatchMetadata {
    instrument: InstrumentId,
    metadata: PatchMetadata,
    report: Vec<SavedMetadataResolution>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawMetadata {
    name: Box<RawValue>,
    #[serde(default)]
    version: OptionalField<Box<RawValue>>,
    #[serde(default)]
    description: OptionalField<Box<RawValue>>,
    #[serde(default)]
    notes: OptionalField<Box<RawValue>>,
    #[serde(default)]
    author: OptionalField<Box<RawValue>>,
    #[serde(default)]
    color: OptionalField<Box<RawValue>>,
    #[serde(default)]
    tags: OptionalField<Box<RawValue>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawAuthor {
    #[serde(default)]
    name: OptionalField<Box<RawValue>>,
    #[serde(default)]
    email: OptionalField<Box<RawValue>>,
    #[serde(default)]
    website: OptionalField<Box<RawValue>>,
    #[serde(default)]
    license: OptionalField<Box<RawValue>>,
}
fn input(
    instrument: InstrumentId,
    field: &'static str,
    reason: &'static str,
) -> SavedMetadataError {
    SavedMetadataError::Input {
        instrument,
        field,
        reason,
    }
}
fn decode<T: serde::de::DeserializeOwned>(
    instrument: InstrumentId,
    field: &'static str,
    text: &str,
) -> Result<T> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value =
        serde_path_to_error::deserialize(&mut de).map_err(|error| SavedMetadataError::Json {
            instrument,
            field: format!("{field}.{}", error.path()),
            source: error.into_inner(),
        })?;
    de.end().map_err(|source| SavedMetadataError::Json {
        instrument,
        field: field.into(),
        source,
    })?;
    Ok(value)
}
fn object<T: serde::de::DeserializeOwned>(
    instrument: InstrumentId,
    field: &'static str,
    text: &str,
) -> Result<T> {
    if !text.trim_start().starts_with('{') {
        return Err(input(instrument, field, "expected a JSON object"));
    }
    decode(instrument, field, text)
}
fn present(raw: &OptionalField<Box<RawValue>>) -> Option<&str> {
    match raw {
        OptionalField::Absent => None,
        OptionalField::Value(value) => Some(value.get()),
    }
}
fn report(
    reports: &mut Vec<SavedMetadataResolution>,
    field: SavedMetadataField,
    raw: Option<&str>,
    disposition: SavedMetadataDisposition,
) {
    reports.push(SavedMetadataResolution {
        field,
        raw: raw.map(str::to_owned),
        presence: match raw {
            None => SavedMetadataPresence::Absent,
            Some("null") => SavedMetadataPresence::Null,
            Some(_) => SavedMetadataPresence::Value,
        },
        disposition,
    });
}
fn optional_string(
    instrument: InstrumentId,
    field: SavedMetadataField,
    raw: &OptionalField<Box<RawValue>>,
    reports: &mut Vec<SavedMetadataResolution>,
) -> Result<Option<String>> {
    let text = present(raw);
    let value = match text {
        None | Some("null") => None,
        Some(text) => Some(decode(instrument, field.path(), text)?),
    };
    report(
        reports,
        field,
        text,
        if value.is_some() {
            SavedMetadataDisposition::Retained
        } else {
            SavedMetadataDisposition::AbsentOption
        },
    );
    Ok(value)
}
fn author_member(
    instrument: InstrumentId,
    field: SavedMetadataField,
    raw: &OptionalField<Box<RawValue>>,
    reports: &mut Vec<SavedMetadataResolution>,
) -> Result<String> {
    let text = present(raw);
    let value = match text {
        None => String::new(),
        Some(text) => decode(instrument, field.path(), text)?,
    };
    report(
        reports,
        field,
        text,
        if text.is_some() {
            SavedMetadataDisposition::Retained
        } else {
            SavedMetadataDisposition::DefaultEmptyAuthorMember
        },
    );
    Ok(value)
}
/// The same six/eight-digit law as the shared V1 GUI/MCP color parser.
/// Original source text remains in the separate resolution record.
pub(crate) fn color(instrument: InstrumentId, text: &str) -> Result<ProjectColor> {
    parse_color(text).map_err(|reason| input(instrument, "color", reason))
}
/// Owner-independent color law shared by project and standalone conversion.
pub(crate) fn parse_color(text: &str) -> std::result::Result<ProjectColor, &'static str> {
    let digits = text.trim().trim_start_matches('#');
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return Err("expected six or eight ASCII hex digits");
    }
    let mut rgba = [0, 0, 0, 255];
    for (slot, pair) in rgba.iter_mut().zip(digits.as_bytes().as_chunks::<2>().0) {
        let pair = std::str::from_utf8(pair).map_err(|_| "invalid ASCII hex pair")?;
        *slot = u8::from_str_radix(pair, 16).map_err(|_| "invalid ASCII hex pair")?;
    }
    Ok(ProjectColor::new(rgba))
}

impl SavedPatchMetadata {
    /// Owner is diagnostic context, not a verified destination/custody capability.
    /// Accepts exactly a metadata fragment, never an entire legacy Patch object.
    pub fn parse(
        instrument: InstrumentId,
        text: &str,
        limits: SavedMetadataLimits,
    ) -> Result<Self> {
        if text.len() > limits.bytes.get() {
            return Err(SavedMetadataError::Bytes {
                instrument,
                required: SavedMetadataBytes::new(text.len()),
                limit: limits.bytes,
            });
        }
        let raw: RawMetadata = object(instrument, "root", text)?;
        let mut reports = Vec::new();
        let name = decode(instrument, "name", raw.name.get())?;
        report(
            &mut reports,
            SavedMetadataField::Name,
            Some(raw.name.get()),
            SavedMetadataDisposition::Retained,
        );
        let version_text = present(&raw.version);
        let version = match version_text {
            Some(text) => decode(instrument, "version", text)?,
            None => "1.0".to_owned(),
        };
        report(
            &mut reports,
            SavedMetadataField::Version,
            version_text,
            if version_text.is_some() {
                SavedMetadataDisposition::Retained
            } else {
                SavedMetadataDisposition::DefaultVersion
            },
        );
        let description = optional_string(
            instrument,
            SavedMetadataField::Description,
            &raw.description,
            &mut reports,
        )?;
        let notes = optional_string(
            instrument,
            SavedMetadataField::Notes,
            &raw.notes,
            &mut reports,
        )?;
        let author_text = present(&raw.author);
        let author = match author_text {
            None | Some("null") => None,
            Some(text) => {
                let author: RawAuthor = object(instrument, "author", text)?;
                Some(Author {
                    name: author_member(
                        instrument,
                        SavedMetadataField::AuthorName,
                        &author.name,
                        &mut reports,
                    )?,
                    email: author_member(
                        instrument,
                        SavedMetadataField::AuthorEmail,
                        &author.email,
                        &mut reports,
                    )?,
                    website: author_member(
                        instrument,
                        SavedMetadataField::AuthorWebsite,
                        &author.website,
                        &mut reports,
                    )?,
                    license: author_member(
                        instrument,
                        SavedMetadataField::AuthorLicense,
                        &author.license,
                        &mut reports,
                    )?,
                })
            }
        };
        report(
            &mut reports,
            SavedMetadataField::Author,
            author_text,
            if author.is_some() {
                SavedMetadataDisposition::Retained
            } else {
                SavedMetadataDisposition::AbsentOption
            },
        );
        let color_text = present(&raw.color);
        let color = match color_text {
            None | Some("null") => None,
            Some(text) => Some(color(
                instrument,
                &decode::<String>(instrument, "color", text)?,
            )?),
        };
        report(
            &mut reports,
            SavedMetadataField::Color,
            color_text,
            if color.is_some() {
                SavedMetadataDisposition::NormalizedColor
            } else {
                SavedMetadataDisposition::AbsentOption
            },
        );
        let tags_text = present(&raw.tags);
        let tags = match tags_text {
            None => Vec::new(),
            Some(text) => tags(instrument, text, limits.tags)?,
        };
        report(
            &mut reports,
            SavedMetadataField::Tags,
            tags_text,
            if tags_text.is_some() {
                SavedMetadataDisposition::Retained
            } else {
                SavedMetadataDisposition::DefaultEmptyTags
            },
        );
        Ok(Self {
            instrument,
            metadata: PatchMetadata {
                name,
                version,
                description,
                notes,
                author,
                color,
                tags,
            },
            report: reports,
        })
    }
    pub const fn instrument(&self) -> InstrumentId {
        self.instrument
    }
    pub const fn metadata(&self) -> &PatchMetadata {
        &self.metadata
    }
    pub fn report(&self) -> &[SavedMetadataResolution] {
        &self.report
    }
    #[must_use]
    pub fn into_metadata(self) -> PatchMetadata {
        self.metadata
    }
}
fn tags(instrument: InstrumentId, text: &str, limit: SavedMetadataTagCount) -> Result<Vec<String>> {
    let mut de = serde_json::Deserializer::from_str(text);
    let mut failure = None;
    let result = TagsSeed {
        instrument,
        limit,
        failure: &mut failure,
    }
    .deserialize(&mut de);
    if let Some(error) = failure {
        return Err(error);
    }
    let tags = result.map_err(|source| SavedMetadataError::Json {
        instrument,
        field: "tags".into(),
        source,
    })?;
    de.end().map_err(|source| SavedMetadataError::Json {
        instrument,
        field: "tags".into(),
        source,
    })?;
    Ok(tags)
}
struct TagsSeed<'a> {
    instrument: InstrumentId,
    limit: SavedMetadataTagCount,
    failure: &'a mut Option<SavedMetadataError>,
}
impl<'de> DeserializeSeed<'de> for TagsSeed<'_> {
    type Value = Vec<String>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for TagsSeed<'_> {
    type Value = Vec<String>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a bounded metadata tag array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut tags = Vec::new();
        loop {
            let seed = TagSeed {
                instrument: self.instrument,
                limit: self.limit,
                count: tags.len(),
                failure: self.failure,
            };
            let Some(tag) = access.next_element_seed(seed)? else {
                break;
            };
            tags.push(tag);
        }
        Ok(tags)
    }
}
struct TagSeed<'a> {
    instrument: InstrumentId,
    limit: SavedMetadataTagCount,
    count: usize,
    failure: &'a mut Option<SavedMetadataError>,
}
impl<'de> DeserializeSeed<'de> for TagSeed<'_> {
    type Value = String;
    fn deserialize<D: Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = SavedMetadataTagCount::new(
            self.count
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("metadata tag count overflow"))?,
        );
        if required > self.limit {
            *self.failure = Some(SavedMetadataError::Tags {
                instrument: self.instrument,
                required,
                limit: self.limit,
            });
            return Err(de::Error::custom("metadata tag capacity exceeded"));
        }
        String::deserialize(de)
    }
}
