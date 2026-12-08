//! Arrangement occurrences in the original allocation lifetime, with late paths.
mod fields;
mod reporting;
use super::*;
use crate::{
    authoring::copy::legacy_modules::library::instruments::mixer::{
        LegacyTrackKey,
        song::timeline::{LegacyArrangementCount, LegacyPatternKey},
    },
    conversion::{
        report::{Normalization, Omission},
        source::{JsonPointer, SourceArrayError, SourceDocument, bounded_array},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::Track,
    identity::{
        AllocationError, EntityOrdinal, PatternId, PersistentId, PlacementId, ProjectNamespace,
        TrackId,
    },
    patterns::{ClipLength, Pattern},
    timeline::{PatternPlacement, Placement},
};

#[derive(Debug, Clone, Copy)]
pub struct ProjectArrangementLimits {
    pub fields: SourceRecordFieldCount,
    pub placements: LegacyArrangementCount,
}
pub struct ProjectArrangementContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub patterns: &'a [Pattern],
    pub tracks: &'a [Track],
    pub limits: ProjectArrangementLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectArrangementError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("raw arrangement exceeds its trusted occurrence limit")]
    Limit,
    #[error("arrangement inputs do not match the original reserved owner roles")]
    Context,
    #[error("pattern placement node bindings are not yet joined for {0:?}")]
    BindingsPending(PatternId),
}
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectArrangement {
    pub placements: Vec<Placement>,
    pub allocation: AllocationBatch,
    pub trace: ProjectArrangementTrace,
}
#[derive(Debug, Clone, PartialEq, Eq)]
struct Endpoints {
    patterns: BTreeMap<PatternId, ClipLength>,
    tracks: BTreeSet<TrackId>,
}
impl Endpoints {
    fn capture(patterns: &[Pattern], tracks: &[Track]) -> Result<Self, ProjectArrangementError> {
        let pattern_map = patterns
            .iter()
            .map(|p| (p.id, p.length))
            .collect::<BTreeMap<_, _>>();
        let mut track_set = BTreeSet::new();
        let mut all = BTreeSet::new();
        for track in tracks {
            if !all.insert(track.id()) {
                return Err(ProjectArrangementError::Context);
            }
            if let Track::Instrument(track) = track {
                track_set.insert(track.id);
            }
        }
        if pattern_map.len() != patterns.len() {
            return Err(ProjectArrangementError::Context);
        }
        Ok(Self {
            patterns: pattern_map,
            tracks: track_set,
        })
    }
}
#[derive(Debug, Clone, Copy)]
enum FieldOrigin {
    Source,
    DefaultAnchor,
    ProjectProjection,
}
#[derive(Debug, Clone, Copy)]
enum PoolOrigin {
    Absent,
    Array,
    RejectedValue,
}
#[derive(Debug)]
enum Row {
    Field {
        origin: FieldOrigin,
        source: JsonPointer,
        id: PlacementId,
        field: &'static str,
        reason: Option<Normalization>,
        policy: String,
    },
    Identity(JsonPointer, PlacementId),
    OmittedValue(JsonPointer, Omission),
    RejectedValue(JsonPointer),
    Unqualified(JsonPointer, PlacementId),
}
#[derive(Debug)]
#[must_use]
pub struct ProjectArrangementTrace {
    source: Arc<SourceDocument>,
    namespace: ProjectNamespace,
    expected: Vec<PatternPlacement>,
    endpoints: Endpoints,
    protected: BTreeSet<EntityOrdinal>,
    anchor: JsonPointer,
    origin: PoolOrigin,
    empty: Option<Option<Normalization>>,
    rows: Vec<Row>,
}
struct State {
    rows: Vec<Row>,
}
pub(super) struct RawPool {
    origin: PoolOrigin,
    pub(super) anchor: JsonPointer,
    pub(super) empty: Option<Option<Normalization>>,
    pub(super) records: Vec<Result<ProjectSourceRecord, JsonPointer>>,
}
pub(super) fn raw_pool(
    source: &Arc<SourceDocument>,
    limits: ProjectArrangementLimits,
) -> Result<RawPool, ProjectArrangementError> {
    let root = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Project,
        limits.fields,
    )?;
    let song_path = metadata::field_path(&root, "song")?;
    let song = match root.field("song")? {
        Some(field) if field.raw().starts_with(['{', '[']) => Some(ProjectSourceRecord::capture(
            source.clone(),
            field.path().clone(),
            ProjectRecordKind::Song,
            limits.fields,
        )?),
        _ => None,
    };
    let Some(song) = song else {
        return Ok(RawPool {
            origin: PoolOrigin::Absent,
            anchor: song_path,
            empty: Some(Some(Normalization::NativeDefault)),
            records: Vec::new(),
        });
    };
    let anchor = metadata::field_path(&song, "arrangement")?;
    let Some(field) = song.field("arrangement")? else {
        return Ok(RawPool {
            origin: PoolOrigin::Absent,
            anchor,
            empty: Some(Some(Normalization::NativeDefault)),
            records: Vec::new(),
        });
    };
    let raw = match bounded_array(field.raw(), limits.placements.get()) {
        Ok(raw) => raw,
        Err(SourceArrayError::Limit) => return Err(ProjectArrangementError::Limit),
        Err(SourceArrayError::Json(_)) => {
            return Ok(RawPool {
                origin: PoolOrigin::RejectedValue,
                anchor,
                empty: Some(Some(Normalization::NativeDefault)),
                records: Vec::new(),
            });
        }
    };
    let mut records = Vec::with_capacity(raw.len());
    for (index, row) in raw.into_iter().enumerate() {
        let path = field.path().member(&index.to_string());
        records.push(if row.get().starts_with(['{', '[']) {
            Ok(ProjectSourceRecord::capture(
                source.clone(),
                path,
                ProjectRecordKind::PatternPlacement,
                limits.fields,
            )?)
        } else {
            Err(path)
        });
    }
    Ok(RawPool {
        origin: PoolOrigin::Array,
        anchor,
        empty: records.is_empty().then_some(None),
        records,
    })
}
impl ProjectArrangementContext<'_> {
    fn endpoints(
        &self,
        allocation: &AllocationBatch,
    ) -> Result<(Endpoints, BTreeSet<EntityOrdinal>), ProjectArrangementError> {
        self.owners.check_allocation(allocation, self.authority)?;
        if self.owners.note_owners().is_none() {
            return Err(ProjectArrangementError::Context);
        }
        let endpoints = Endpoints::capture(self.patterns, self.tracks)?;
        let mut patterns = BTreeSet::new();
        let mut tracks = BTreeSet::new();
        for (kind, pool) in self.owners.census().pools() {
            if !matches!(kind, ProjectOwnerKind::Pattern | ProjectOwnerKind::Track) {
                continue;
            }
            for entry in pool.entries() {
                if entry.disposition() != ProjectOwnerDisposition::Unique {
                    continue;
                }
                match self.owners.resolve(
                    self.owners.census().source(),
                    allocation,
                    self.authority,
                    entry.key().ok_or(ProjectArrangementError::Context)?,
                )? {
                    ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(id)) => {
                        patterns.insert(*id);
                    }
                    ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id)) => {
                        tracks.insert(*id);
                    }
                    _ => return Err(ProjectArrangementError::Context),
                }
            }
        }
        let protected = self.owners.reserved_ordinals(allocation, self.authority)?;
        if !endpoints.patterns.keys().all(|id|patterns.contains(id)) || !endpoints.tracks.is_subset(&tracks)
            || self.tracks.iter().any(|track|matches!(track,Track::Automation(track) if protected.contains(&track.id.ordinal()))) {
                return Err(ProjectArrangementError::Context);
            }
        Ok((endpoints, protected))
    }
    fn resolve(
        &self,
        record: &ProjectSourceRecord,
        allocation: &AllocationBatch,
        endpoints: &Endpoints,
    ) -> Result<Result<(PatternId, TrackId, ClipLength), Omission>, ProjectArrangementError> {
        let pattern = record
            .field("pattern_id")?
            .and_then(|field| serde_json::from_str::<LegacyPatternKey>(field.raw()).ok());
        let track = record
            .field("track_id")?
            .and_then(|field| serde_json::from_str::<LegacyTrackKey>(field.raw()).ok());
        let (Some(pattern), Some(track)) = (pattern, track) else {
            return Ok(Err(Omission::InvalidIdentity));
        };
        let source = self.owners.census().source();
        let pattern = match self.owners.resolve(
            source,
            allocation,
            self.authority,
            ProjectOwnerKey::Pattern(pattern),
        )? {
            ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(id)) => *id,
            ReservedOwnerResolution::Ambiguous(_) | ReservedOwnerResolution::Undeclared => {
                return Ok(Err(Omission::InvalidIdentity));
            }
            ReservedOwnerResolution::AbsentPool(_)
            | ReservedOwnerResolution::UnavailablePool(_) => {
                return Ok(Err(Omission::DependentOmission));
            }
            ReservedOwnerResolution::Reserved(_) => return Err(ProjectArrangementError::Context),
        };
        let track = match self.owners.resolve(
            source,
            allocation,
            self.authority,
            ProjectOwnerKey::Track(track),
        )? {
            ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id)) => *id,
            ReservedOwnerResolution::Ambiguous(_) | ReservedOwnerResolution::Undeclared => {
                return Ok(Err(Omission::InvalidIdentity));
            }
            ReservedOwnerResolution::AbsentPool(_)
            | ReservedOwnerResolution::UnavailablePool(_) => {
                return Ok(Err(Omission::DependentOmission));
            }
            ReservedOwnerResolution::Reserved(_) => return Err(ProjectArrangementError::Context),
        };
        let Some(length) = endpoints.patterns.get(&pattern) else {
            return Ok(Err(Omission::DependentOmission));
        };
        if !endpoints.tracks.contains(&track) {
            return Ok(Err(Omission::DependentOmission));
        }
        if self
            .patterns
            .iter()
            .any(|p| p.id == pattern && !p.node_slots.is_empty())
        {
            return Err(ProjectArrangementError::BindingsPending(pattern));
        }
        Ok(Ok((pattern, track, *length)))
    }
}
/// Each source occurrence receives an independent fresh identity, including two
/// byte-identical placements. The returned batch remains uncommitted.
pub fn prepare_project_arrangement(
    context: ProjectArrangementContext<'_>,
    mut allocation: AllocationBatch,
) -> Result<PreparedProjectArrangement, ProjectArrangementError> {
    let (endpoints, protected) = context.endpoints(&allocation)?;
    let source = context.owners.census().source();
    let pool = raw_pool(source, context.limits)?;
    let mut state = State { rows: Vec::new() };
    let mut placements = Vec::new();
    for record in pool.records {
        let record = match record {
            Ok(record) => record,
            Err(path) => {
                state
                    .rows
                    .push(Row::OmittedValue(path, Omission::InvalidTopology));
                continue;
            }
        };
        let (pattern, track, length) = match context.resolve(&record, &allocation, &endpoints)? {
            Ok(endpoints) => endpoints,
            Err(reason) => {
                state
                    .rows
                    .push(Row::OmittedValue(record.path().clone(), reason));
                continue;
            }
        };
        let Some(placement) = state.build(&record, pattern, track, length, &mut allocation)? else {
            continue;
        };
        placements.push(placement);
    }
    Ok(PreparedProjectArrangement {
        trace: ProjectArrangementTrace {
            source: source.clone(),
            namespace: context.owners.allocation().namespace(),
            expected: placements.clone(),
            endpoints,
            protected,
            anchor: pool.anchor,
            origin: pool.origin,
            empty: pool.empty,
            rows: state.rows,
        },
        placements: placements.into_iter().map(Placement::Pattern).collect(),
        allocation,
    })
}
