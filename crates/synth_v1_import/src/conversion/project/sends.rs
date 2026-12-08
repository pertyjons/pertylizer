//! Bind authored sends against constructed track and return owner sets.
mod reporting;
mod source;
use super::*;
use crate::{
    authoring::copy::legacy_modules::library::instruments::mixer::{
        LegacyReturnKey, LegacySendCount,
    },
    conversion::{
        report::{Normalization, Omission, ReportOwner},
        source::{JsonPointer, SourceDocument},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{ReturnBus, ReturnSend, Track, TrackSendBinding},
    identity::{BusId, GraphId, TrackId},
};

#[derive(Debug, Clone, Copy)]
pub struct ProjectSendLimits {
    pub fields: SourceRecordFieldCount,
    pub sends: LegacySendCount,
}
#[derive(Debug)]
pub struct ProjectSendContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub allocation: &'a AllocationBatch,
    pub authority: &'a AllocationAuthority,
    pub tracks: &'a [Track],
    pub returns: &'a [ReturnBus],
    pub limits: ProjectSendLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectSendError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("raw send list exceeds its trusted row limit")]
    Limit,
    #[error("constructed track or return owners differ from original source reservations")]
    Context,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Owner {
    Track(TrackId),
    Return(BusId),
}
impl Owner {
    fn report_owner(self) -> ReportOwner {
        match self {
            Self::Track(id) => ReportOwner::entity(id),
            Self::Return(id) => ReportOwner::entity(id),
        }
    }
}
#[derive(Debug, PartialEq)]
enum Sends {
    Track(Vec<TrackSendBinding>),
    Return {
        graph: GraphId,
        routes: Vec<ReturnSend>,
    },
}
#[derive(Debug)]
struct SourceOwner {
    key: ProjectOwnerKey,
    path: JsonPointer,
    graph: Option<GraphId>,
}
#[derive(Debug, Clone, Copy)]
enum RowOrigin {
    Source,
    DefaultAnchor,
}
#[derive(Debug)]
struct Row {
    origin: RowOrigin,
    source: JsonPointer,
    owner: Owner,
    field: String,
    action: Action,
}
#[derive(Debug)]
enum Action {
    Exact,
    Normalized {
        reason: Normalization,
        native_zero: bool,
    },
    Omitted(Omission),
    RejectedValue,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedProjectSends {
    source: Arc<SourceDocument>,
    owners: BTreeMap<Owner, SourceOwner>,
    source_tracks: BTreeSet<TrackId>,
    sends: BTreeMap<Owner, Sends>,
    rows: Vec<Row>,
}
impl ConvertedProjectSends {
    fn matches(&self, tracks: &[Track], returns: &[ReturnBus], values: bool) -> bool {
        let mut seen = BTreeSet::new();
        let mut owned = returns.len();
        for track in tracks {
            if !seen.insert(Owner::Track(track.id())) {
                return false;
            }
            let Track::Instrument(track) = track else {
                // Derived automation tracks do not own sends. A source
                // instrument-track reservation cannot be reused for one.
                if self.source_tracks.contains(&track.id()) {
                    return false;
                }
                continue;
            };
            owned += 1;
            let owner = Owner::Track(track.id);
            if !matches!(self.sends.get(&owner), Some(Sends::Track(sends)) if !values || *sends == track.sends)
            {
                return false;
            }
        }
        for bus in returns {
            let owner = Owner::Return(bus.id);
            if !seen.insert(owner)
                || !matches!(self.sends.get(&owner), Some(Sends::Return { graph, routes }) if *graph == bus.effects.id && (!values || *routes == bus.sends))
            {
                return false;
            }
        }
        owned == self.owners.len()
    }
    /// Validate all owner roles before changing any send list. All mutations are
    /// confined to unpublished candidate parts; this installs no routing plan.
    pub fn apply_to(
        &self,
        tracks: &mut [Track],
        returns: &mut [ReturnBus],
    ) -> Result<(), ProjectSendError> {
        if !self.matches(tracks, returns, false) {
            return Err(ProjectSendError::Context);
        }
        for track in tracks {
            if let Track::Instrument(track) = track
                && let Some(Sends::Track(sends)) = self.sends.get(&Owner::Track(track.id))
            {
                track.sends.clone_from(sends);
            }
        }
        for bus in returns {
            if let Some(Sends::Return { routes, .. }) = self.sends.get(&Owner::Return(bus.id)) {
                bus.sends.clone_from(routes);
            }
        }
        Ok(())
    }
}

struct OwnerBindings {
    retained: BTreeMap<Owner, SourceOwner>,
    source_tracks: BTreeSet<TrackId>,
}
fn source_owners(context: &ProjectSendContext<'_>) -> Result<OwnerBindings, ProjectSendError> {
    let source = context.owners.census().source();
    let mut reserved = BTreeMap::new();
    for (kind, pool) in context.owners.census().pools() {
        if !matches!(kind, ProjectOwnerKind::Track | ProjectOwnerKind::ReturnBus) {
            continue;
        }
        for entry in pool.entries() {
            if entry.disposition() != ProjectOwnerDisposition::Unique {
                continue;
            }
            let key = entry.key().ok_or(ProjectSendError::Context)?;
            let (owner, graph) =
                match context
                    .owners
                    .resolve(source, context.allocation, context.authority, key)?
                {
                    ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id)) => {
                        (Owner::Track(*id), None)
                    }
                    ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(bus)) => {
                        (Owner::Return(bus.bus()), Some(bus.effects()))
                    }
                    _ => return Err(ProjectSendError::Context),
                };
            if reserved
                .insert(
                    owner,
                    SourceOwner {
                        key,
                        path: entry.path().clone(),
                        graph,
                    },
                )
                .is_some()
            {
                return Err(ProjectSendError::Context);
            }
        }
    }
    let source_tracks: BTreeSet<_> = reserved
        .keys()
        .filter_map(|owner| match owner {
            Owner::Track(id) => Some(*id),
            Owner::Return(_) => None,
        })
        .collect();
    let mut retained = BTreeMap::new();
    let mut seen_tracks = BTreeSet::new();
    for track in context.tracks {
        if !seen_tracks.insert(track.id()) {
            return Err(ProjectSendError::Context);
        }
        let Track::Instrument(track) = track else {
            if source_tracks.contains(&track.id()) {
                return Err(ProjectSendError::Context);
            }
            continue;
        };
        let owner = Owner::Track(track.id);
        let source = reserved.remove(&owner).ok_or(ProjectSendError::Context)?;
        let _previous = retained.insert(owner, source);
    }
    for bus in context.returns {
        let owner = Owner::Return(bus.id);
        let source = reserved.remove(&owner).ok_or(ProjectSendError::Context)?;
        if source.graph != Some(bus.effects.id) {
            return Err(ProjectSendError::Context);
        }
        let _previous = retained.insert(owner, source);
    }
    Ok(OwnerBindings {
        retained,
        source_tracks,
    })
}

pub fn prepare_project_sends(
    context: ProjectSendContext<'_>,
) -> Result<ConvertedProjectSends, ProjectSendError> {
    context
        .owners
        .check_allocation(context.allocation, context.authority)?;
    let OwnerBindings {
        retained: owners,
        source_tracks,
    } = source_owners(&context)?;
    let mut sends = BTreeMap::new();
    let mut rows = Vec::new();
    for (owner, source) in &owners {
        let routes = source::prepare(&context, &owners, *owner, source, &mut rows)?;
        let _previous = sends.insert(*owner, routes);
    }
    Ok(ConvertedProjectSends {
        source: context.owners.census().source().clone(),
        owners,
        source_tracks,
        sends,
        rows,
    })
}
