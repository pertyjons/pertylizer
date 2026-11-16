//! Immutable census of the seven project-level V1 identity pools. Nested note
//! and graph-local identities remain scoped to their owning source declarations.
//! This observes raw record fields before whole-owner validity. Invalid metadata
//! or a truncated Song must not hide pool declarations that are actually present.
use crate::{
    authoring::{
        copy::legacy_modules::library::instruments::{
            LegacyInstrumentCount,
            mixer::{
                LegacyReturnCount, LegacyReturnKey, LegacyTrackCount, LegacyTrackKey,
                song::{
                    LegacySectionCount, LegacySectionKey,
                    timeline::{LegacyPatternCount, LegacyPatternKey},
                },
            },
        },
        saved_mod_pool::{LegacyModGraphCount, LegacyModGraphKey},
        saved_note_pool::{LegacyNoteGraphKey, LegacyNotePoolGraphCount},
    },
    conversion::source::{JsonPointer, SourceArrayError, SourceDocument, bounded_array},
};
use std::{cmp::Ordering, collections::BTreeMap, sync::Arc};
use synth_core::InstrumentId as LegacyInstrumentId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ProjectOwnerKind {
    Instrument,
    Track,
    Pattern,
    ReturnBus,
    Section,
    NoteGraph,
    ModGraph,
}
impl ProjectOwnerKind {
    const ALL: [Self; 7] = [
        Self::Instrument,
        Self::Track,
        Self::Pattern,
        Self::ReturnBus,
        Self::Section,
        Self::NoteGraph,
        Self::ModGraph,
    ];
    const fn required(self) -> bool {
        matches!(self, Self::Instrument | Self::Track | Self::Pattern)
    }
    fn path(self, song_sequence: bool) -> JsonPointer {
        let root = JsonPointer::root();
        match self {
            Self::Instrument => root.member("instruments"),
            Self::Track => root
                .member("song")
                .member(if song_sequence { "5" } else { "tracks" }),
            Self::Pattern => {
                root.member("song")
                    .member(if song_sequence { "3" } else { "patterns" })
            }
            Self::ReturnBus => {
                root.member("song")
                    .member(if song_sequence { "15" } else { "return_busses" })
            }
            Self::Section => {
                root.member("song")
                    .member(if song_sequence { "8" } else { "sections" })
            }
            Self::NoteGraph => {
                root.member("song")
                    .member(if song_sequence { "17" } else { "note_graphs" })
            }
            Self::ModGraph => {
                root.member("song")
                    .member(if song_sequence { "19" } else { "mod_graphs" })
            }
        }
    }
    fn key(self, raw: &str) -> Result<ProjectOwnerKey, serde_json::Error> {
        match self {
            Self::Instrument => serde_json::from_str(raw).map(ProjectOwnerKey::Instrument),
            Self::Track => serde_json::from_str(raw).map(ProjectOwnerKey::Track),
            Self::Pattern => serde_json::from_str(raw).map(ProjectOwnerKey::Pattern),
            Self::ReturnBus => serde_json::from_str(raw).map(ProjectOwnerKey::ReturnBus),
            Self::Section => serde_json::from_str(raw).map(ProjectOwnerKey::Section),
            Self::NoteGraph => serde_json::from_str(raw)
                .map(LegacyNoteGraphKey::new)
                .map(ProjectOwnerKey::NoteGraph),
            Self::ModGraph => serde_json::from_str(raw).map(ProjectOwnerKey::ModGraph),
        }
    }
}

/// Source identity domains stay distinct even when their numeric payloads match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectOwnerKey {
    Instrument(LegacyInstrumentId),
    Track(LegacyTrackKey),
    Pattern(LegacyPatternKey),
    ReturnBus(LegacyReturnKey),
    Section(LegacySectionKey),
    NoteGraph(LegacyNoteGraphKey),
    ModGraph(LegacyModGraphKey),
}
impl ProjectOwnerKey {
    pub fn kind(self) -> ProjectOwnerKind {
        self.order_key().0
    }
    // Primitive payloads are used only for deterministic in-memory ordering.
    fn order_key(self) -> (ProjectOwnerKind, u64) {
        match self {
            Self::Instrument(key) => (ProjectOwnerKind::Instrument, key.as_u64()),
            Self::Track(key) => (ProjectOwnerKind::Track, u64::from(key.get())),
            Self::Pattern(key) => (ProjectOwnerKind::Pattern, u64::from(key.get())),
            Self::ReturnBus(key) => (ProjectOwnerKind::ReturnBus, u64::from(key.get())),
            Self::Section(key) => (ProjectOwnerKind::Section, u64::from(key.get())),
            Self::NoteGraph(key) => (ProjectOwnerKind::NoteGraph, u64::from(key.get())),
            Self::ModGraph(key) => (ProjectOwnerKind::ModGraph, u64::from(key.get())),
        }
    }
}
impl Ord for ProjectOwnerKey {
    fn cmp(&self, other: &Self) -> Ordering {
        self.order_key().cmp(&other.order_key())
    }
}
impl PartialOrd for ProjectOwnerKey {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct ProjectOwnerCount(usize);
impl ProjectOwnerCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ProjectCensusLimits {
    pub instruments: LegacyInstrumentCount,
    pub tracks: LegacyTrackCount,
    pub patterns: LegacyPatternCount,
    pub returns: LegacyReturnCount,
    pub sections: LegacySectionCount,
    pub note_graphs: LegacyNotePoolGraphCount,
    pub mod_graphs: LegacyModGraphCount,
    pub total: ProjectOwnerCount,
}
impl ProjectCensusLimits {
    const fn pool(self, kind: ProjectOwnerKind) -> usize {
        match kind {
            ProjectOwnerKind::Instrument => self.instruments.get(),
            ProjectOwnerKind::Track => self.tracks.get(),
            ProjectOwnerKind::Pattern => self.patterns.get(),
            ProjectOwnerKind::ReturnBus => self.returns.get(),
            ProjectOwnerKind::Section => self.sections.get(),
            ProjectOwnerKind::NoteGraph => self.note_graphs.get(),
            ProjectOwnerKind::ModGraph => self.mod_graphs.get(),
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectPoolDisposition {
    Present,
    Absent,
    MissingRequired,
    Invalid,
    MissingParent,
    InvalidParent,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectOwnerDisposition {
    Unique,
    Ambiguous,
    MissingIdentity,
    InvalidIdentity,
    InvalidOwner,
}
#[derive(Debug)]
#[must_use]
pub struct ProjectOwnerEntry {
    path: JsonPointer,
    key: Option<ProjectOwnerKey>,
    identity_path: Option<JsonPointer>,
    disposition: ProjectOwnerDisposition,
}
impl ProjectOwnerEntry {
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    /// Exact existing identity leaf, including positional record coordinates.
    pub fn identity_path(&self) -> Option<&JsonPointer> {
        self.identity_path.as_ref()
    }
    pub const fn key(&self) -> Option<ProjectOwnerKey> {
        self.key
    }
    pub const fn disposition(&self) -> ProjectOwnerDisposition {
        self.disposition
    }
}
#[derive(Debug)]
#[must_use]
pub struct ProjectOwnerPool {
    path: JsonPointer,
    disposition: ProjectPoolDisposition,
    entries: Vec<ProjectOwnerEntry>,
}
impl ProjectOwnerPool {
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn disposition(&self) -> ProjectPoolDisposition {
        self.disposition
    }
    /// Original declaration order, including invalid and colliding owners.
    /// A focus fallback must consult the first source row, never first retained.
    pub fn entries(&self) -> &[ProjectOwnerEntry] {
        &self.entries
    }
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectCensusError {
    #[error("project owner census requires a project source, not standalone content")]
    ProjectSourceRequired,
    #[error("project owner pool {0:?} exceeds its trusted row or cumulative limit")]
    Limit(ProjectOwnerKind),
    #[error("project census lookup does not belong to its immutable source")]
    SourceContext,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug)]
pub enum ProjectOwnerResolution<'a> {
    Unique(&'a JsonPointer),
    Ambiguous(&'a [JsonPointer]),
    /// A source field is absent; the owner constructor must apply and report any
    /// default after handling that parent's other fields. This is not a read pool.
    AbsentPool(&'a ProjectOwnerPool),
    UnavailablePool(&'a ProjectOwnerPool),
    Undeclared,
}
/// Raw declarations precede all native owner filtering. No entry is removed for
/// bad parameters, unsupported graph content or a later construction failure.
#[derive(Debug)]
#[must_use]
pub struct ProjectOwnerCensus {
    source: Arc<SourceDocument>,
    pools: BTreeMap<ProjectOwnerKind, ProjectOwnerPool>,
    identities: BTreeMap<ProjectOwnerKey, Vec<JsonPointer>>,
}
impl ProjectOwnerCensus {
    pub fn capture(
        source: Arc<SourceDocument>,
        limits: ProjectCensusLimits,
    ) -> Result<Self, ProjectCensusError> {
        if source.kind() != crate::conversion::source::ConversionSourceKind::Project {
            return Err(ProjectCensusError::ProjectSourceRequired);
        }
        let mut pools = BTreeMap::new();
        let mut identities = BTreeMap::<_, Vec<_>>::new();
        let mut total = 0usize;
        for kind in ProjectOwnerKind::ALL {
            let remaining = limits
                .total
                .get()
                .checked_sub(total)
                .ok_or(ProjectCensusError::Limit(kind))?;
            let pool = capture_pool(&source, kind, limits.pool(kind).min(remaining))?;
            total = total
                .checked_add(pool.entries.len())
                .ok_or(ProjectCensusError::Limit(kind))?;
            for entry in &pool.entries {
                if let Some(key) = entry.key {
                    identities.entry(key).or_default().push(entry.path.clone());
                }
            }
            let _previous = pools.insert(kind, pool);
        }
        for pool in pools.values_mut() {
            for entry in &mut pool.entries {
                if entry
                    .key
                    .is_some_and(|key| identities.get(&key).is_some_and(|paths| paths.len() > 1))
                {
                    entry.disposition = ProjectOwnerDisposition::Ambiguous;
                }
            }
        }
        Ok(Self {
            source,
            pools,
            identities,
        })
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    /// Readonly facts about self.source(), not authorization to use these paths
    /// against another capture. Construction/reporting must bind that source.
    pub fn pools(&self) -> impl Iterator<Item = (ProjectOwnerKind, &ProjectOwnerPool)> {
        self.pools.iter().map(|(kind, pool)| (*kind, pool))
    }
    pub fn resolve(
        &self,
        source: &Arc<SourceDocument>,
        key: ProjectOwnerKey,
    ) -> Result<ProjectOwnerResolution<'_>, ProjectCensusError> {
        if !Arc::ptr_eq(source, &self.source) {
            return Err(ProjectCensusError::SourceContext);
        }
        let pool = self
            .pools
            .get(&key.kind())
            .ok_or(ProjectCensusError::SourceContext)?;
        match pool.disposition {
            ProjectPoolDisposition::Present => {}
            ProjectPoolDisposition::Absent => return Ok(ProjectOwnerResolution::AbsentPool(pool)),
            _ => return Ok(ProjectOwnerResolution::UnavailablePool(pool)),
        }
        Ok(match self.identities.get(&key).map(Vec::as_slice) {
            Some([path]) => ProjectOwnerResolution::Unique(path),
            Some(paths) => ProjectOwnerResolution::Ambiguous(paths),
            None => ProjectOwnerResolution::Undeclared,
        })
    }
}
fn capture_pool(
    source: &SourceDocument,
    kind: ProjectOwnerKind,
    limit: usize,
) -> Result<ProjectOwnerPool, ProjectCensusError> {
    // V1 derives record Deserialize for Song: sequence positions follow its
    // persisted declaration order, including fields omitted by object writers.
    let (song_sequence, disposition) = if kind == ProjectOwnerKind::Instrument {
        (false, None)
    } else {
        match source.value(&JsonPointer::root().member("song")) {
            None => (false, Some(ProjectPoolDisposition::MissingParent)),
            Some(raw) if raw.starts_with('{') => (false, None),
            Some(raw) if raw.starts_with('[') => (true, None),
            Some(_) => (false, Some(ProjectPoolDisposition::InvalidParent)),
        }
    };
    let path = kind.path(song_sequence);
    let disposition = disposition.unwrap_or_else(|| match source.value(&path) {
        None if kind.required() => ProjectPoolDisposition::MissingRequired,
        None => ProjectPoolDisposition::Absent,
        Some(raw) if !raw.starts_with('[') => ProjectPoolDisposition::Invalid,
        Some(_) => ProjectPoolDisposition::Present,
    });
    let mut pool = ProjectOwnerPool {
        path,
        disposition,
        entries: Vec::new(),
    };
    if disposition != ProjectPoolDisposition::Present {
        return Ok(pool);
    }
    let rows = bounded_array(
        source
            .value(&pool.path)
            .ok_or(ProjectCensusError::SourceContext)?,
        limit,
    )
    .map_err(|error| match error {
        SourceArrayError::Limit => ProjectCensusError::Limit(kind),
        SourceArrayError::Json(error) => ProjectCensusError::Json(error),
    })?;
    for (index, row) in rows.into_iter().enumerate() {
        let path = pool.path.member(&index.to_string());
        // All seven V1 owner records declare id first, including the derived
        // Raw record behind InstrumentState's custom deserializer.
        let identity_path = match row.get().as_bytes().first() {
            Some(b'{') => Some(path.member("id")),
            Some(b'[') => Some(path.member("0")),
            _ => None,
        };
        let (key, disposition) = match identity_path.as_ref() {
            None => (None, ProjectOwnerDisposition::InvalidOwner),
            Some(identity_path) => match source.value(identity_path) {
                Some(raw) => match kind.key(raw) {
                    Ok(key) => (Some(key), ProjectOwnerDisposition::Unique),
                    Err(_) => (None, ProjectOwnerDisposition::InvalidIdentity),
                },
                None => (None, ProjectOwnerDisposition::MissingIdentity),
            },
        };
        let identity_path = identity_path.filter(|path| source.value(path).is_some());
        pool.entries.push(ProjectOwnerEntry {
            path,
            key,
            identity_path,
            disposition,
        });
    }
    Ok(pool)
}
