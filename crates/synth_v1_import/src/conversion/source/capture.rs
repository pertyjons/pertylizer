//! Exact in-memory V1 payload capture. The host owns bounded archive reads and CRC checks.
use super::{
    JsonIndex, JsonIndexLimits, JsonPointer, JsonPointerBytes, JsonValueCount, SourceDocument,
    SourceError, SourceLimits, StandaloneSourceKind,
};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, HashMap},
    fmt,
    sync::Arc,
};
use synth_project_v2::{
    format::FormatReadLimits,
    json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
};

macro_rules! quantity {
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
quantity!(SourceMemberCount);
quantity!(SourceNameBytes);
quantity!(SourcePayloadBytes);
/// Ordinal in the supplied complete inventory, never an entity identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourceMemberOrdinal(usize);
impl SourceMemberOrdinal {
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct CaptureLimits {
    pub members: SourceMemberCount,
    pub names: SourceNameBytes,
    pub payload: SourcePayloadBytes,
    pub values: JsonValueCount,
    pub pointers: JsonPointerBytes,
    pub depth: CanonicalJsonDepth,
    pub primary: FormatReadLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("standalone Sampler capture requires a declared V1 project-bundle library export")]
    ResourceExportRequired,
    #[error("a standalone primary cannot admit supporting members or claim a bundle layout")]
    StandalonePrimaryOnly,
    #[error("source capture exceeds a trusted cumulative limit")]
    Budget,
    #[error("source member name is not a safe relative label")]
    Name,
    #[error("source capture repeats or aliases a reserved member name")]
    Duplicate,
    #[error("source directory has a nonempty payload")]
    Directory,
    #[error("source inventory is incomplete or has no primary source")]
    Incomplete,
    #[error("source coordinate does not name a capturable value or justified absence")]
    Coordinate,
    #[error("source capture cannot finish after a failed admission")]
    Failed,
    #[error(transparent)]
    Source(#[from] SourceError),
    #[error("supporting source JSON is not UTF-8: {0}")]
    Utf8(#[from] std::str::Utf8Error),
}
/// An inert, exact source-relative key. Project primary is `project`;
/// explicitly captured standalone content uses `source`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SourceMemberName(String);
impl SourceMemberName {
    pub fn parse(text: String) -> Result<Self, CaptureError> {
        let body = text.strip_suffix('/').unwrap_or(&text);
        if body.is_empty()
            || text
                .chars()
                .any(|c| c.is_control() || matches!(c, '\\' | ':'))
            || body.split('/').any(|part| matches!(part, "" | "." | ".."))
        {
            return Err(CaptureError::Name);
        }
        Ok(Self(text))
    }
    pub fn primary() -> Self {
        Self("project".into())
    }
    pub fn standalone_primary() -> Self {
        Self("source".into())
    }
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceMemberKind {
    Json,
    Blob,
    Directory,
}
/// Digest of original source payload bytes, not canonical PCM or semantic content.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourcePayloadDigest([u8; 32]);
impl SourcePayloadDigest {
    pub const fn bytes(&self) -> &[u8; 32] {
        &self.0
    }
    pub fn hex(&self) -> String {
        self.0.iter().map(|b| format!("{b:02x}")).collect()
    }
}
#[derive(Debug)]
enum Payload {
    Primary(Arc<SourceDocument>),
    Json(JsonIndex),
    Blob(Arc<[u8]>),
    Directory,
}
#[must_use]
pub struct CapturedMember {
    name: SourceMemberName,
    ordinal: SourceMemberOrdinal,
    digest: SourcePayloadDigest,
    payload: Payload,
}
impl CapturedMember {
    pub fn name(&self) -> &SourceMemberName {
        &self.name
    }
    pub const fn ordinal(&self) -> SourceMemberOrdinal {
        self.ordinal
    }
    pub const fn digest(&self) -> SourcePayloadDigest {
        self.digest
    }
    pub const fn kind(&self) -> SourceMemberKind {
        match &self.payload {
            Payload::Primary(_) | Payload::Json(_) => SourceMemberKind::Json,
            Payload::Blob(_) => SourceMemberKind::Blob,
            Payload::Directory => SourceMemberKind::Directory,
        }
    }
    pub fn bytes(&self) -> &[u8] {
        match &self.payload {
            Payload::Primary(source) => source.text().as_bytes(),
            Payload::Json(index) => index.text().as_bytes(),
            Payload::Blob(bytes) => bytes,
            Payload::Directory => &[],
        }
    }
    pub fn value(&self, pointer: &JsonPointer) -> Option<&str> {
        match &self.payload {
            Payload::Primary(source) => source.value(pointer),
            Payload::Json(index) => index.value(pointer),
            Payload::Blob(_) | Payload::Directory => None,
        }
    }
    /// Borrow the existing JSON index's scalar and empty-container locations.
    /// Blob/directory members yield no JSON leaves. Pointers alone grant no
    /// capture authority; obtain source coordinates from the owning capture.
    pub fn json_leaf_locations(&self) -> impl Iterator<Item = &JsonPointer> {
        let index = match &self.payload {
            Payload::Primary(source) => Some(&source.json),
            Payload::Json(index) => Some(index),
            Payload::Blob(_) | Payload::Directory => None,
        };
        index.into_iter().flat_map(JsonIndex::leaf_locations)
    }
    pub(crate) fn json_leaf_descendants<'a>(
        &'a self,
        prefix: &'a str,
    ) -> impl Iterator<Item = &'a JsonPointer> {
        let index = match &self.payload {
            Payload::Primary(source) => Some(&source.json),
            Payload::Json(index) => Some(index),
            Payload::Blob(_) | Payload::Directory => None,
        };
        index
            .into_iter()
            .flat_map(move |index| index.leaf_descendants(prefix))
    }
    pub(crate) fn missing_field(&self, pointer: &JsonPointer) -> bool {
        self.value(pointer).is_none()
            && pointer
                .parent()
                .and_then(|p| self.value(&p))
                .is_some_and(|v| v.starts_with('{'))
    }
}
#[derive(Debug, Clone, Copy)]
enum CaptureLayout {
    PlainProject,
    ProjectBundle,
    StandalonePrimary(StandaloneSourceKind),
}
impl CaptureLayout {
    fn primary_name(self) -> SourceMemberName {
        match self {
            Self::PlainProject | Self::ProjectBundle => SourceMemberName::primary(),
            Self::StandalonePrimary(_) => SourceMemberName::standalone_primary(),
        }
    }
}
/// Complete supplied inventory and immutable payloads. This does not certify host I/O.
#[must_use]
pub struct SourceCapture {
    primary: Arc<SourceDocument>,
    layout: CaptureLayout,
    members: BTreeMap<SourceMemberName, CapturedMember>,
    waves: HashMap<synth_core::SampleId, Option<SourceMemberName>>,
}
impl SourceCapture {
    pub fn primary(&self) -> &Arc<SourceDocument> {
        &self.primary
    }
    pub const fn is_bundle(&self) -> bool {
        matches!(self.layout, CaptureLayout::ProjectBundle)
    }
    /// Actual logical source key; it never changes the primary document's kind.
    pub fn primary_member_name(&self) -> SourceMemberName {
        self.layout.primary_name()
    }
    /// Exact-key order; each member separately retains its original ordinal.
    pub fn members(&self) -> impl Iterator<Item = &CapturedMember> {
        self.members.values()
    }
    pub fn member(&self, name: &SourceMemberName) -> Option<&CapturedMember> {
        self.members.get(name)
    }
    /// Resolve one filename-declared resource; aliases never select a winner.
    pub fn wave_member(
        &self,
        source: synth_core::SampleId,
    ) -> Result<&CapturedMember, CaptureError> {
        self.waves
            .get(&source)
            .and_then(Option::as_ref)
            .and_then(|name| self.member(name))
            .ok_or(CaptureError::Coordinate)
    }
    /// Issue a coordinate bound to this immutable capture instance.
    pub fn coordinate(
        self: &Arc<Self>,
        name: &SourceMemberName,
        pointer: JsonPointer,
    ) -> Result<SourceCoordinate, CaptureError> {
        let valid = match self.member(name) {
            Some(member) if member.kind() == SourceMemberKind::Json => {
                member.value(&pointer).is_some() || member.missing_field(&pointer)
            }
            Some(_) => pointer.as_str().is_empty(),
            None => pointer.as_str().is_empty() && self.missing_layout_member(name),
        };
        if !valid {
            return Err(CaptureError::Coordinate);
        }
        Ok(SourceCoordinate {
            capture: self.clone(),
            member: name.clone(),
            pointer,
        })
    }
    fn missing_layout_member(&self, name: &SourceMemberName) -> bool {
        if !self.is_bundle() {
            return false;
        }
        if name.as_str() == "metadata.json" {
            return true;
        }
        let Ok(wave) =
            crate::authoring::legacy_sample_assets::LegacyWaveKey::parse(name.as_str().to_owned())
        else {
            return false;
        };
        if name.as_str() != format!("samples/{}.wav", wave.source().as_u64()) {
            return false;
        }
        // An alias, even one that later fails decoding, makes this asset present.
        !self.waves.contains_key(&wave.source())
    }
    pub fn plain(bytes: &[u8], limits: CaptureLimits) -> Result<Self, CaptureError> {
        let mut builder = SourceCaptureBuilder::new(
            SourceMemberCount::new(1),
            limits,
            CaptureLayout::PlainProject,
        )?;
        builder.admit(&SourceMemberName::primary(), bytes, true)?;
        builder.finish()
    }
}
/// A source location cannot be manufactured independently of its capture.
#[derive(Clone)]
#[must_use]
pub struct SourceCoordinate {
    capture: Arc<SourceCapture>,
    member: SourceMemberName,
    pointer: JsonPointer,
}
impl SourceCoordinate {
    pub fn capture(&self) -> &Arc<SourceCapture> {
        &self.capture
    }
    pub fn member(&self) -> &SourceMemberName {
        &self.member
    }
    pub fn pointer(&self) -> &JsonPointer {
        &self.pointer
    }
    pub fn belongs_to(&self, capture: &Arc<SourceCapture>) -> bool {
        Arc::ptr_eq(&self.capture, capture)
    }
}
/// A host must abort the job on any read failure, rather than calling finish.
/// Counts and byte budgets cannot prove that an external host enumerated honestly.
#[must_use]
pub struct SourceCaptureBuilder {
    expected: SourceMemberCount,
    limits: CaptureLimits,
    layout: CaptureLayout,
    members: BTreeMap<SourceMemberName, CapturedMember>,
    names: usize,
    payload: usize,
    values: usize,
    pointers: usize,
    failed: bool,
}
impl SourceCaptureBuilder {
    #[must_use = "capture must complete or abort"]
    pub fn bundle(
        expected: SourceMemberCount,
        limits: CaptureLimits,
    ) -> Result<Self, CaptureError> {
        Self::new(expected, limits, CaptureLayout::ProjectBundle)
    }
    pub(super) fn standalone_primary(
        kind: StandaloneSourceKind,
        primary: &[u8],
        limits: CaptureLimits,
    ) -> Result<Self, CaptureError> {
        let mut builder = Self::new(
            SourceMemberCount::new(1),
            limits,
            CaptureLayout::StandalonePrimary(kind),
        )?;
        builder.admit(&SourceMemberName::standalone_primary(), primary, true)?;
        Ok(builder)
    }
    pub(super) fn remaining_limits(&self) -> Result<CaptureLimits, CaptureError> {
        let mut limits = self.limits;
        limits.members = SourceMemberCount::new(
            limits
                .members
                .get()
                .checked_sub(self.members.len())
                .ok_or(CaptureError::Budget)?,
        );
        limits.names = SourceNameBytes::new(
            limits
                .names
                .get()
                .checked_sub(self.names)
                .ok_or(CaptureError::Budget)?,
        );
        limits.payload = SourcePayloadBytes::new(
            limits
                .payload
                .get()
                .checked_sub(self.payload)
                .ok_or(CaptureError::Budget)?,
        );
        limits.values = JsonValueCount::new(
            limits
                .values
                .get()
                .checked_sub(self.values)
                .ok_or(CaptureError::Budget)?,
        );
        limits.pointers = JsonPointerBytes::new(
            limits
                .pointers
                .get()
                .checked_sub(self.pointers)
                .ok_or(CaptureError::Budget)?,
        );
        Ok(limits)
    }
    fn new(
        expected: SourceMemberCount,
        limits: CaptureLimits,
        layout: CaptureLayout,
    ) -> Result<Self, CaptureError> {
        if expected.get() == 0 || expected.get() > limits.members.get() {
            return Err(CaptureError::Budget);
        }
        Ok(Self {
            expected,
            limits,
            layout,
            members: BTreeMap::new(),
            names: 0,
            payload: 0,
            values: 0,
            pointers: 0,
            failed: false,
        })
    }
    /// Call once per successfully read inventory entry, in original ordinal order.
    pub fn admit_member(
        &mut self,
        name: &SourceMemberName,
        bytes: &[u8],
    ) -> Result<(), CaptureError> {
        if self.failed {
            return Err(CaptureError::Failed);
        }
        let result = match self.layout {
            CaptureLayout::PlainProject | CaptureLayout::ProjectBundle => {
                if name.as_str() == "project" {
                    Err(CaptureError::Duplicate)
                } else {
                    self.admit(name, bytes, name.as_str() == "project.json")
                }
            }
            CaptureLayout::StandalonePrimary(_) => Err(CaptureError::StandalonePrimaryOnly),
        };
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    fn admit(
        &mut self,
        name: &SourceMemberName,
        bytes: &[u8],
        primary: bool,
    ) -> Result<(), CaptureError> {
        if self.members.len() >= self.expected.get() {
            return Err(CaptureError::Budget);
        }
        // Charge both the actual inventory name and logical primary key. For all
        // other members these are the same allocation and are charged once.
        let name_cost = name
            .as_str()
            .len()
            .checked_add(
                if primary && matches!(self.layout, CaptureLayout::ProjectBundle) {
                    "project".len()
                } else {
                    0
                },
            )
            .ok_or(CaptureError::Budget)?;
        let names = charge(self.names, name_cost, self.limits.names.get())?;
        let payload = charge(self.payload, bytes.len(), self.limits.payload.get())?;
        let logical = if primary {
            self.layout.primary_name()
        } else {
            name.clone()
        };
        if self.members.contains_key(&logical) {
            return Err(CaptureError::Duplicate);
        }
        let remaining_values = self
            .limits
            .values
            .get()
            .checked_sub(self.values)
            .ok_or(CaptureError::Budget)?;
        let remaining_pointers = self
            .limits
            .pointers
            .get()
            .checked_sub(self.pointers)
            .ok_or(CaptureError::Budget)?;
        let (stored, values, pointers) = self.capture_payload(
            &logical,
            bytes,
            primary,
            remaining_values,
            remaining_pointers,
        )?;
        let member = CapturedMember {
            name: logical.clone(),
            ordinal: SourceMemberOrdinal(self.members.len()),
            digest: SourcePayloadDigest(Sha256::digest(bytes).into()),
            payload: stored,
        };
        self.members.insert(logical, member);
        self.names = names;
        self.payload = payload;
        self.values = charge(self.values, values, self.limits.values.get())?;
        self.pointers = charge(self.pointers, pointers, self.limits.pointers.get())?;
        Ok(())
    }
    fn capture_payload(
        &self,
        logical: &SourceMemberName,
        bytes: &[u8],
        primary: bool,
        remaining_values: usize,
        remaining_pointers: usize,
    ) -> Result<(Payload, usize, usize), CaptureError> {
        let result = if primary {
            let mut envelope = self.limits.primary;
            envelope.json.bytes =
                CanonicalJsonBytes::new(envelope.json.bytes.get().min(bytes.len()));
            envelope.json.depth = CanonicalJsonDepth::try_from(
                envelope.json.depth.get().min(self.limits.depth.get()),
            )
            .map_err(|_| CaptureError::Budget)?;
            let limits = SourceLimits {
                envelope,
                values: JsonValueCount::new(remaining_values),
                pointer_bytes: JsonPointerBytes::new(remaining_pointers),
            };
            let source = Arc::new(match self.layout {
                CaptureLayout::StandalonePrimary(kind) => {
                    SourceDocument::decode_standalone_bytes(bytes, kind, limits)?
                }
                CaptureLayout::PlainProject | CaptureLayout::ProjectBundle => {
                    SourceDocument::decode_bytes(bytes, limits)?
                }
            });
            let values = source.json.value_count();
            let pointers = source.json.pointer_bytes();
            (Payload::Primary(source), values, pointers)
        } else if logical.as_str() == "metadata.json" {
            let text = std::str::from_utf8(bytes)?;
            let index = JsonIndex::decode(
                Arc::from(text),
                JsonIndexLimits {
                    json: CanonicalJsonLimits {
                        bytes: CanonicalJsonBytes::new(bytes.len()),
                        depth: self.limits.depth,
                    },
                    values: JsonValueCount::new(remaining_values),
                    pointer_bytes: JsonPointerBytes::new(remaining_pointers),
                },
            )?;
            let values = index.value_count();
            let pointers = index.pointer_bytes();
            (Payload::Json(index), values, pointers)
        } else if logical.as_str().ends_with('/') {
            if !bytes.is_empty() {
                return Err(CaptureError::Directory);
            }
            (Payload::Directory, 0, 0)
        } else {
            (Payload::Blob(Arc::from(bytes)), 0, 0)
        };
        Ok(result)
    }
    /// A host observing read/CRC/enumeration failure must abandon or abort capture.
    pub fn abort(&mut self) {
        self.failed = true;
    }
    pub fn finish(self) -> Result<SourceCapture, CaptureError> {
        if self.failed {
            return Err(CaptureError::Failed);
        }
        if self.members.len() != self.expected.get() {
            return Err(CaptureError::Incomplete);
        }
        let primary = self
            .members
            .get(&self.layout.primary_name())
            .and_then(|member| match &member.payload {
                Payload::Primary(source) => Some(source.clone()),
                _ => None,
            })
            .ok_or(CaptureError::Incomplete)?;
        let mut waves = HashMap::new();
        for name in self.members.keys() {
            if let Ok(key) = crate::authoring::legacy_sample_assets::LegacyWaveKey::parse(
                name.as_str().to_owned(),
            ) {
                waves
                    .entry(key.source())
                    .and_modify(|value| *value = None)
                    .or_insert_with(|| Some(name.clone()));
            }
        }
        Ok(SourceCapture {
            primary,
            layout: self.layout,
            members: self.members,
            waves,
        })
    }
}
fn charge(used: usize, extra: usize, limit: usize) -> Result<usize, CaptureError> {
    used.checked_add(extra)
        .filter(|n| *n <= limit)
        .ok_or(CaptureError::Budget)
}

impl fmt::Debug for CapturedMember {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("CapturedMember")
            .field("name", &self.name)
            .field("ordinal", &self.ordinal)
            .field("kind", &self.kind())
            .field("bytes", &self.bytes().len())
            .field("digest", &self.digest)
            .finish()
    }
}
impl fmt::Debug for SourceCapture {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceCapture")
            .field("bundle", &self.is_bundle())
            .field("members", &self.members.len())
            .finish()
    }
}
impl fmt::Debug for SourceCoordinate {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SourceCoordinate")
            .field("member", &self.member)
            .field("pointer", &self.pointer)
            .finish()
    }
}
