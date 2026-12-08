//! Bounded immutable V1 source text and exact RFC 6901 value locations.
mod arrays;
mod capture;
mod standalone_capture;
pub(crate) use arrays::{SourceArrayError, bounded_array};
pub use capture::{
    CaptureError, CaptureLimits, CapturedMember, SourceCapture, SourceCaptureBuilder,
    SourceCoordinate, SourceMemberCount, SourceMemberKind, SourceMemberName, SourceMemberOrdinal,
    SourceNameBytes, SourcePayloadBytes, SourcePayloadDigest,
};
use serde::{
    Deserializer,
    de::{self, MapAccess, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
pub use standalone_capture::StandaloneSamplerCapture;
use std::{collections::BTreeMap, fmt, sync::Arc};
use synth_project_v2::format::{
    EnvelopeKind, FormatReadLimits, LegacyProjectVersion, dispatch_envelope,
};

/// A JSON coordinate, never a persisted entity identity or filesystem path.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct JsonPointer(String);
impl std::borrow::Borrow<str> for JsonPointer {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}
impl JsonPointer {
    pub fn parse(text: String) -> Result<Self, SourceError> {
        if !text.is_empty() && !text.starts_with('/') {
            return Err(SourceError::Pointer);
        }
        let mut bytes = text.bytes();
        while let Some(byte) = bytes.next() {
            if byte == b'~' && !matches!(bytes.next(), Some(b'0' | b'1')) {
                return Err(SourceError::Pointer);
            }
        }
        Ok(Self(text))
    }
    pub fn root() -> Self {
        Self(String::new())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn member(&self, key: &str) -> Self {
        Self(format!(
            "{}/{}",
            self.0,
            key.replace('~', "~0").replace('/', "~1")
        ))
    }
    pub fn parent(&self) -> Option<Self> {
        self.0
            .rsplit_once('/')
            .map(|(parent, _)| Self(parent.to_owned()))
    }
}
macro_rules! count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
count!(JsonValueCount);
count!(JsonPointerBytes);
#[derive(Debug, Clone, Copy)]
pub struct SourceLimits {
    pub envelope: FormatReadLimits,
    pub values: JsonValueCount,
    pub pointer_bytes: JsonPointerBytes,
}
#[derive(Debug, thiserror::Error)]
pub enum SourceError {
    #[error("source JSON bytes exceed the trusted limit")]
    Bytes,
    #[error("source JSON exceeds the trusted depth")]
    Depth,
    #[error("source value or pointer index exceeds its trusted limit")]
    Index,
    #[error("invalid JSON pointer")]
    Pointer,
    #[error("source repeats decoded JSON key at {0:?}")]
    Duplicate(JsonPointer),
    #[error("source slice does not belong to its immutable text")]
    Span,
    #[error("invalid source JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("source payload is not UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),
    #[error("invalid source envelope: {0}")]
    Format(#[from] synth_project_v2::format::FormatError),
    #[error("conversion source must be a V1 ProjectFile 1.0 or 1.1")]
    Version,
    #[error("standalone source must be an object without a project/native envelope marker")]
    StandaloneKind,
}
/// Explicit source category; standalone data carries no source-project context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversionSourceKind {
    Project,
    Standalone(StandaloneSourceKind),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StandaloneSourceKind {
    Patch,
    GroupTemplate,
}
#[derive(Debug, Clone)]
struct Span(std::ops::Range<usize>);
/// Immutable original bytes and index. Cloning the Arc retains the entire source.
#[derive(Debug)]
#[must_use]
pub struct SourceDocument {
    json: JsonIndex,
    version: LegacyProjectVersion,
    kind: ConversionSourceKind,
}
impl SourceDocument {
    /// Admit an exact decompressed member or plain-file payload, without text repair.
    /// Callers must bound I/O and decompression before supplying this slice.
    pub fn decode_bytes(bytes: &[u8], limits: SourceLimits) -> Result<Self, SourceError> {
        Self::check_bytes(bytes.len(), limits)?;
        let text = std::str::from_utf8(bytes)?;
        Self::decode(Arc::from(text), limits)
    }
    pub fn decode(text: Arc<str>, limits: SourceLimits) -> Result<Self, SourceError> {
        Self::check_bytes(text.len(), limits)?;
        let json = JsonIndex::decode(
            text,
            JsonIndexLimits {
                json: limits.envelope.json,
                values: limits.values,
                pointer_bytes: limits.pointer_bytes,
            },
        )?;
        let EnvelopeKind::LegacyProject(version) = dispatch_envelope(json.text(), limits.envelope)?
        else {
            return Err(SourceError::Version);
        };
        Ok(Self {
            json,
            version,
            kind: ConversionSourceKind::Project,
        })
    }
    /// Bound bytes before allocating standalone source text, without project dispatch.
    pub fn decode_standalone_bytes(
        bytes: &[u8],
        kind: StandaloneSourceKind,
        limits: SourceLimits,
    ) -> Result<Self, SourceError> {
        Self::check_bytes(bytes.len(), limits)?;
        Self::decode_standalone(Arc::from(std::str::from_utf8(bytes)?), kind, limits)
    }
    /// Opt in to current V1 standalone constructor/setter semantics for object
    /// roots only; positional records are not admitted here. Input stays at its
    /// actual root, without project defaults, envelopes or owner creation.
    /// Patch.version remains authored data; it is not project-format dispatch.
    /// This admits source data only, not a converted/validated native package.
    pub fn decode_standalone(
        text: Arc<str>,
        kind: StandaloneSourceKind,
        limits: SourceLimits,
    ) -> Result<Self, SourceError> {
        Self::check_bytes(text.len(), limits)?;
        let json = JsonIndex::decode(
            text,
            JsonIndexLimits {
                json: limits.envelope.json,
                values: limits.values,
                pointer_bytes: limits.pointer_bytes,
            },
        )?;
        if !json.text().trim_start().starts_with('{')
            || ["file_type", "format"]
                .iter()
                .any(|key| json.value(&JsonPointer::root().member(key)).is_some())
        {
            return Err(SourceError::StandaloneKind);
        }
        Ok(Self {
            json,
            version: LegacyProjectVersion::V1_1,
            kind: ConversionSourceKind::Standalone(kind),
        })
    }
    fn check_bytes(length: usize, limits: SourceLimits) -> Result<(), SourceError> {
        if length > limits.envelope.json.bytes.get() {
            return Err(SourceError::Bytes);
        }
        limits.envelope.check_manifest(
            synth_project_v2::format::ByteLength::new(
                u64::try_from(length).map_err(|_| SourceError::Bytes)?,
            ),
            &[],
        )?;
        Ok(())
    }
    pub fn text(&self) -> &str {
        self.json.text()
    }
    /// Frozen module/setter catalogue selector. For project sources this is the
    /// actual envelope version. Explicit current-V1 standalone admission uses
    /// the V1.1 catalogue; it does not establish a project version or context.
    pub const fn version(&self) -> LegacyProjectVersion {
        self.version
    }
    pub const fn kind(&self) -> ConversionSourceKind {
        self.kind
    }
    pub fn value(&self, path: &JsonPointer) -> Option<&str> {
        self.json.value(path)
    }
    pub fn locations(&self) -> impl Iterator<Item = &JsonPointer> {
        self.json.values.keys()
    }
    pub(crate) fn missing_member(&self, path: &JsonPointer) -> bool {
        self.value(path).is_none()
            && path
                .parent()
                .and_then(|parent| self.value(&parent))
                .is_some_and(|value| value.starts_with('{'))
    }
}
#[derive(Debug)]
pub(crate) struct JsonIndex {
    text: Arc<str>,
    values: BTreeMap<JsonPointer, Span>,
    pointer_bytes: usize,
}
#[derive(Clone, Copy)]
pub(crate) struct JsonIndexLimits {
    pub json: synth_project_v2::json::CanonicalJsonLimits,
    pub values: JsonValueCount,
    pub pointer_bytes: JsonPointerBytes,
}
impl JsonIndex {
    pub(crate) fn decode(text: Arc<str>, limits: JsonIndexLimits) -> Result<Self, SourceError> {
        if text.len() > limits.json.bytes.get() {
            return Err(SourceError::Bytes);
        }
        let raw: &RawValue = serde_json::from_str(&text)?;
        let mut indexer = Indexer {
            text: &text,
            values: BTreeMap::new(),
            pointer_bytes: 0,
            limits,
        };
        indexer.walk(raw, JsonPointer::root(), 0)?;
        let values = indexer.values;
        let pointer_bytes = indexer.pointer_bytes;
        Ok(Self {
            text,
            values,
            pointer_bytes,
        })
    }
    pub(crate) fn text(&self) -> &str {
        &self.text
    }
    pub(crate) fn value(&self, path: &JsonPointer) -> Option<&str> {
        self.values
            .get(path)
            .and_then(|span| self.text.get(span.0.clone()))
    }
    pub(crate) fn locations(&self) -> impl Iterator<Item = &JsonPointer> {
        self.values.keys()
    }
    pub(crate) fn leaf_locations(&self) -> impl Iterator<Item = &JsonPointer> {
        self.values.iter().filter_map(|(path, span)| {
            // Indexer::walk checks every span against this immutable text.
            let raw = self.text.get(span.0.clone())?;
            let contents = raw
                .strip_prefix('{')
                .and_then(|inside| inside.strip_suffix('}'))
                .or_else(|| {
                    raw.strip_prefix('[')
                        .and_then(|inside| inside.strip_suffix(']'))
                });
            match contents {
                Some(inside) if !inside.trim().is_empty() => None,
                Some(_) | None => Some(path),
            }
        })
    }
    pub(crate) fn leaf_descendants<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = &'a JsonPointer> {
        self.values
            .range::<str, _>((
                std::ops::Bound::Included(prefix),
                std::ops::Bound::Unbounded,
            ))
            .take_while(move |(path, _)| path.as_str().starts_with(prefix))
            .filter_map(|(path, span)| {
                let raw = self.text.get(span.0.clone())?;
                let compound = raw
                    .strip_prefix('{')
                    .and_then(|inside| inside.strip_suffix('}'))
                    .or_else(|| {
                        raw.strip_prefix('[')
                            .and_then(|inside| inside.strip_suffix(']'))
                    });
                compound
                    .is_none_or(|inside| inside.trim().is_empty())
                    .then_some(path)
            })
    }
    pub(crate) fn value_count(&self) -> usize {
        self.values.len()
    }
    pub(crate) fn pointer_bytes(&self) -> usize {
        self.pointer_bytes
    }
}
struct Indexer<'a> {
    text: &'a str,
    values: BTreeMap<JsonPointer, Span>,
    pointer_bytes: usize,
    limits: JsonIndexLimits,
}
impl Indexer<'_> {
    fn child(&self, parent: &JsonPointer, key: &str) -> Result<JsonPointer, SourceError> {
        let escaped = key
            .bytes()
            .filter(|byte| matches!(byte, b'~' | b'/'))
            .count();
        let length = parent
            .0
            .len()
            .checked_add(1)
            .and_then(|v| v.checked_add(key.len()))
            .and_then(|v| v.checked_add(escaped))
            .ok_or(SourceError::Index)?;
        if self
            .pointer_bytes
            .checked_add(length)
            .is_none_or(|v| v > self.limits.pointer_bytes.get())
        {
            return Err(SourceError::Index);
        }
        Ok(parent.member(key))
    }
    fn walk(
        &mut self,
        raw: &RawValue,
        path: JsonPointer,
        parent_depth: usize,
    ) -> Result<(), SourceError> {
        if self.values.contains_key(&path) {
            return Err(SourceError::Duplicate(path));
        }
        if self.values.len() >= self.limits.values.get() {
            return Err(SourceError::Index);
        }
        self.pointer_bytes = self
            .pointer_bytes
            .checked_add(path.0.len())
            .filter(|v| *v <= self.limits.pointer_bytes.get())
            .ok_or(SourceError::Index)?;
        let start = raw
            .get()
            .as_ptr()
            .addr()
            .checked_sub(self.text.as_ptr().addr())
            .ok_or(SourceError::Span)?;
        let end = start
            .checked_add(raw.get().len())
            .ok_or(SourceError::Span)?;
        if self.text.get(start..end) != Some(raw.get()) {
            return Err(SourceError::Span);
        }
        self.values.insert(path.clone(), Span(start..end));
        let container = matches!(raw.get().as_bytes().first(), Some(b'{' | b'['));
        if !container {
            return Ok(());
        }
        let depth = parent_depth
            .checked_add(1)
            .filter(|v| *v <= self.limits.json.depth.get())
            .ok_or(SourceError::Depth)?;
        let mut decoder = serde_json::Deserializer::from_str(raw.get());
        let mut failure = None;
        let visitor = Children {
            index: self,
            path: &path,
            depth,
            failure: &mut failure,
        };
        let result = if raw.get().starts_with('{') {
            decoder.deserialize_map(visitor)
        } else {
            decoder.deserialize_seq(visitor)
        };
        if let Some(error) = failure {
            return Err(error);
        }
        result?;
        decoder.end()?;
        Ok(())
    }
}
struct Children<'a, 'b> {
    index: &'a mut Indexer<'b>,
    path: &'a JsonPointer,
    depth: usize,
    failure: &'a mut Option<SourceError>,
}
impl Children<'_, '_> {
    fn child<E: de::Error>(&mut self, key: &str, raw: &RawValue) -> Result<(), E> {
        let result = self
            .index
            .child(self.path, key)
            .and_then(|path| self.index.walk(raw, path, self.depth));
        if let Err(error) = result {
            *self.failure = Some(error);
            return Err(de::Error::custom("source indexing failed"));
        }
        Ok(())
    }
}
impl<'de> Visitor<'de> for Children<'_, '_> {
    type Value = ();
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a JSON container")
    }
    fn visit_map<A: MapAccess<'de>>(mut self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            let raw: &'de RawValue = map.next_value()?;
            self.child(&key, raw)?;
        }
        Ok(())
    }
    fn visit_seq<A: SeqAccess<'de>>(mut self, mut seq: A) -> Result<(), A::Error> {
        let mut position = 0_usize;
        while let Some(raw) = seq.next_element::<&'de RawValue>()? {
            self.child(&position.to_string(), raw)?;
            position = position
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("source array exceeds address space"))?;
        }
        Ok(())
    }
}
