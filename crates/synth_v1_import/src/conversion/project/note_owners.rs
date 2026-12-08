//! Raw pattern-local note census and reservations in the original root batch.
//! Reservations do not assert that a note's values or owning pattern survive.
use super::*;
use crate::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::{
        LegacyLocalNoteKey, LegacyNoteCount, LegacyScopedNoteKey,
    },
    conversion::source::{JsonPointer, SourceArrayError, SourceDocument, bounded_array},
};
use std::{collections::BTreeMap, sync::Arc};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch, AllocationBatchIdentity},
    identity::{AllocationError, EntityOrdinal, NoteId, PatternId, PersistentId},
};

#[derive(Debug, Clone, Copy)]
pub struct ProjectNoteOwnerLimits {
    pub fields: SourceRecordFieldCount,
    pub notes: LegacyNoteCount,
    pub notes_per_pattern: LegacyNoteCount,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectNoteOwnerError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error("raw pattern notes exceed their trusted row or cumulative limit")]
    Limit,
    #[error("note reservations do not belong to the supplied source or original batch")]
    Context,
    #[error("pattern-local notes have already been reserved for these project owners")]
    AlreadyReserved,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug)]
#[must_use]
pub struct ProjectNoteOwnerEntry {
    path: JsonPointer,
    identity_path: Option<JsonPointer>,
    key: Option<LegacyLocalNoteKey>,
    disposition: ProjectOwnerDisposition,
}
impl ProjectNoteOwnerEntry {
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub fn identity_path(&self) -> Option<&JsonPointer> {
        self.identity_path.as_ref()
    }
    pub const fn key(&self) -> Option<LegacyLocalNoteKey> {
        self.key
    }
    pub const fn disposition(&self) -> ProjectOwnerDisposition {
        self.disposition
    }
}
#[derive(Debug)]
#[must_use]
pub struct ProjectNoteOwnerPool {
    parent: JsonPointer,
    path: JsonPointer,
    disposition: ProjectPoolDisposition,
    entries: Vec<ProjectNoteOwnerEntry>,
    identities: BTreeMap<LegacyLocalNoteKey, Vec<JsonPointer>>,
}
impl ProjectNoteOwnerPool {
    pub fn parent(&self) -> &JsonPointer {
        &self.parent
    }
    /// A lookup coordinate, possibly absent in the immutable source. Emitters
    /// must use the containing positional record as the missing-field anchor.
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn disposition(&self) -> ProjectPoolDisposition {
        self.disposition
    }
    pub fn entries(&self) -> &[ProjectNoteOwnerEntry] {
        &self.entries
    }
}
#[derive(Debug)]
pub enum ProjectNoteOwnerResolution<'a> {
    Reserved { pattern: PatternId, note: NoteId },
    Ambiguous(&'a [JsonPointer]),
    AmbiguousPattern(&'a [JsonPointer]),
    UnavailablePool(&'a ProjectNoteOwnerPool),
    UnavailablePatternPool(&'a ProjectOwnerPool),
    Undeclared,
}
#[derive(Debug)]
#[must_use]
pub struct ReservedProjectNoteOwners {
    source: Arc<SourceDocument>,
    batch: AllocationBatchIdentity,
    pools: Vec<ProjectNoteOwnerPool>,
    targets: BTreeMap<LegacyScopedNoteKey, (PatternId, NoteId)>,
}
impl ReservedProjectNoteOwners {
    pub(super) fn reserved_ordinals(&self) -> impl Iterator<Item = EntityOrdinal> + '_ {
        self.targets.values().map(|(_, note)| note.ordinal())
    }
    /// Includes every raw pattern declaration, including colliding/invalid IDs.
    pub fn pools(&self) -> &[ProjectNoteOwnerPool] {
        &self.pools
    }
    pub fn resolve<'a>(
        &'a self,
        owners: &'a ReservedProjectOwners,
        allocation: &AllocationBatch,
        authority: &AllocationAuthority,
        key: LegacyScopedNoteKey,
    ) -> Result<ProjectNoteOwnerResolution<'a>, ProjectNoteOwnerError> {
        if !Arc::ptr_eq(&self.source, owners.census().source()) || !self.batch.matches(allocation) {
            return Err(ProjectNoteOwnerError::Context);
        }
        let parent = owners.resolve(
            &self.source,
            allocation,
            authority,
            ProjectOwnerKey::Pattern(key.pattern),
        )?;
        let id = match parent {
            ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(id)) => *id,
            ReservedOwnerResolution::Ambiguous(paths) => {
                return Ok(ProjectNoteOwnerResolution::AmbiguousPattern(paths));
            }
            ReservedOwnerResolution::AbsentPool(pool)
            | ReservedOwnerResolution::UnavailablePool(pool) => {
                return Ok(ProjectNoteOwnerResolution::UnavailablePatternPool(pool));
            }
            _ => return Ok(ProjectNoteOwnerResolution::Undeclared),
        };
        let ProjectOwnerResolution::Unique(path) = owners
            .census()
            .resolve(&self.source, ProjectOwnerKey::Pattern(key.pattern))
            .map_err(ProjectReservationError::from)?
        else {
            return Err(ProjectNoteOwnerError::Context);
        };
        let pool = self
            .pools
            .iter()
            .find(|pool| &pool.parent == path)
            .ok_or(ProjectNoteOwnerError::Context)?;
        if pool.disposition != ProjectPoolDisposition::Present {
            return Ok(ProjectNoteOwnerResolution::UnavailablePool(pool));
        }
        match pool.identities.get(&key.note) {
            Some(paths) if paths.len() > 1 => Ok(ProjectNoteOwnerResolution::Ambiguous(paths)),
            Some(_) => {
                let (pattern, note) = self
                    .targets
                    .get(&key)
                    .copied()
                    .ok_or(ProjectNoteOwnerError::Context)?;
                if pattern != id {
                    return Err(ProjectNoteOwnerError::Context);
                }
                Ok(ProjectNoteOwnerResolution::Reserved { pattern, note })
            }
            None => Ok(ProjectNoteOwnerResolution::Undeclared),
        }
    }
}

fn capture_pool(
    source: &Arc<SourceDocument>,
    parent: &JsonPointer,
    limit: usize,
    fields: SourceRecordFieldCount,
) -> Result<ProjectNoteOwnerPool, ProjectNoteOwnerError> {
    let parent_valid = source
        .value(parent)
        .is_some_and(|raw| raw.starts_with(['{', '[']));
    if parent_valid {
        let _bounded = ProjectSourceRecord::capture(
            source.clone(),
            parent.clone(),
            ProjectRecordKind::Pattern,
            fields,
        )?;
    }
    let path = graph_field_path(source, parent, ProjectRecordKind::Pattern, "notes");
    let disposition = if !parent_valid {
        ProjectPoolDisposition::InvalidParent
    } else {
        match source.value(&path) {
            None => ProjectPoolDisposition::MissingRequired,
            Some(raw) if raw.starts_with('[') => ProjectPoolDisposition::Present,
            Some(_) => ProjectPoolDisposition::Invalid,
        }
    };
    let mut pool = ProjectNoteOwnerPool {
        parent: parent.clone(),
        path,
        disposition,
        entries: Vec::new(),
        identities: BTreeMap::new(),
    };
    if disposition != ProjectPoolDisposition::Present {
        return Ok(pool);
    }
    let rows = bounded_array(
        source
            .value(&pool.path)
            .ok_or(ProjectNoteOwnerError::Context)?,
        limit,
    )
    .map_err(|error| match error {
        SourceArrayError::Limit => ProjectNoteOwnerError::Limit,
        SourceArrayError::Json(error) => ProjectNoteOwnerError::Json(error),
    })?;
    for (index, raw) in rows.into_iter().enumerate() {
        let path = pool.path.member(&index.to_string());
        let (identity_path, key, disposition) = if raw.get().starts_with(['{', '[']) {
            let record = ProjectSourceRecord::capture(
                source.clone(),
                path.clone(),
                ProjectRecordKind::PatternNote,
                fields,
            )?;
            match record.field("id")? {
                None => (None, None, ProjectOwnerDisposition::MissingIdentity),
                Some(field) => match serde_json::from_str::<LegacyLocalNoteKey>(field.raw()) {
                    Ok(key) => (
                        Some(field.path().clone()),
                        Some(key),
                        ProjectOwnerDisposition::Unique,
                    ),
                    Err(_) => (
                        Some(field.path().clone()),
                        None,
                        ProjectOwnerDisposition::InvalidIdentity,
                    ),
                },
            }
        } else {
            (None, None, ProjectOwnerDisposition::InvalidOwner)
        };
        if let Some(key) = key {
            pool.identities.entry(key).or_default().push(path.clone());
        }
        pool.entries.push(ProjectNoteOwnerEntry {
            path,
            identity_path,
            key,
            disposition,
        });
    }
    for entry in &mut pool.entries {
        if entry.key.is_some_and(|key| {
            pool.identities
                .get(&key)
                .is_some_and(|paths| paths.len() > 1)
        }) {
            entry.disposition = ProjectOwnerDisposition::Ambiguous;
        }
    }
    Ok(pool)
}

/// Inspect all raw rows before filtering parents or allocating any native note.
/// Failure drops this consumed batch without changing the supplied authority.
pub fn reserve_project_note_owners(
    mut owners: ReservedProjectOwners,
    mut allocation: AllocationBatch,
    authority: &AllocationAuthority,
    limits: ProjectNoteOwnerLimits,
) -> Result<(ReservedProjectOwners, AllocationBatch), ProjectNoteOwnerError> {
    owners.check_allocation(&allocation, authority)?;
    if owners.notes.is_some() {
        return Err(ProjectNoteOwnerError::AlreadyReserved);
    }
    let source = owners.census().source();
    let pool = owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::Pattern).then_some(pool))
        .ok_or(ProjectNoteOwnerError::Context)?;
    // Apply root/Song record limits even for an empty or unavailable pattern pool.
    let _empty = pool_defaults::empty_pool_projection(source, pool, limits.fields)?;
    let mut pools = Vec::new();
    let mut total = 0usize;
    for parent in pool.entries() {
        let remaining = limits
            .notes
            .get()
            .checked_sub(total)
            .ok_or(ProjectNoteOwnerError::Limit)?;
        let notes = capture_pool(
            source,
            parent.path(),
            remaining.min(limits.notes_per_pattern.get()),
            limits.fields,
        )?;
        total = total
            .checked_add(notes.entries.len())
            .ok_or(ProjectNoteOwnerError::Limit)?;
        pools.push(notes);
    }
    let mut targets = BTreeMap::new();
    for (parent, notes) in pool.entries().iter().zip(&pools) {
        if parent.disposition() != ProjectOwnerDisposition::Unique {
            continue;
        }
        let Some(ProjectOwnerKey::Pattern(pattern_key)) = parent.key() else {
            return Err(ProjectNoteOwnerError::Context);
        };
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(pattern)) = owners
            .resolve(
                source,
                &allocation,
                authority,
                ProjectOwnerKey::Pattern(pattern_key),
            )?
        else {
            return Err(ProjectNoteOwnerError::Context);
        };
        for entry in &notes.entries {
            if entry.disposition != ProjectOwnerDisposition::Unique {
                continue;
            }
            let key = LegacyScopedNoteKey {
                pattern: pattern_key,
                note: entry.key.ok_or(ProjectNoteOwnerError::Context)?,
            };
            let note = allocation.allocate()?;
            if targets.insert(key, (*pattern, note)).is_some() {
                return Err(ProjectNoteOwnerError::Context);
            }
        }
    }
    owners.notes = Some(ReservedProjectNoteOwners {
        source: source.clone(),
        batch: allocation.identity(),
        pools,
        targets,
    });
    Ok((owners, allocation))
}
