//! Provisional native root-owner identities from the single cold allocation batch.
//! A reservation is not retained content, a validated candidate or publication.
use super::{
    ProjectCensusError, ProjectOwnerCensus, ProjectOwnerDisposition, ProjectOwnerKey,
    ProjectOwnerKind, ProjectOwnerPool, ProjectOwnerResolution,
};
use crate::conversion::{
    graph_parts::{GraphConversionError, InstrumentGraphTargets},
    source::{JsonPointer, SourceDocument},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch, AllocationBatchIdentity},
    identity::{
        AllocationError, AllocationState, BusId, ChannelId, EntityOrdinal, GraphId, InstrumentId,
        PatchId, PatternId, PersistentId, SectionId, TrackId,
    },
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ReservedInstrumentOwner {
    instrument: InstrumentId,
    patch: PatchId,
    channel: ChannelId,
    graphs: InstrumentGraphTargets,
}
impl ReservedInstrumentOwner {
    pub const fn instrument(self) -> InstrumentId {
        self.instrument
    }
    pub const fn patch(self) -> PatchId {
        self.patch
    }
    pub const fn channel(self) -> ChannelId {
        self.channel
    }
    pub const fn graphs(self) -> InstrumentGraphTargets {
        self.graphs
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ReservedReturnOwner {
    bus: BusId,
    effects: GraphId,
}
impl ReservedReturnOwner {
    pub const fn bus(self) -> BusId {
        self.bus
    }
    pub const fn effects(self) -> GraphId {
        self.effects
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReservedProjectOwner {
    Instrument(ReservedInstrumentOwner),
    Track(TrackId),
    Pattern(PatternId),
    ReturnBus(ReservedReturnOwner),
    Section(SectionId),
    NoteGraph(GraphId),
    ModGraph(GraphId),
}
impl ReservedProjectOwner {
    pub const fn kind(self) -> ProjectOwnerKind {
        match self {
            Self::Instrument(_) => ProjectOwnerKind::Instrument,
            Self::Track(_) => ProjectOwnerKind::Track,
            Self::Pattern(_) => ProjectOwnerKind::Pattern,
            Self::ReturnBus(_) => ProjectOwnerKind::ReturnBus,
            Self::Section(_) => ProjectOwnerKind::Section,
            Self::NoteGraph(_) => ProjectOwnerKind::NoteGraph,
            Self::ModGraph(_) => ProjectOwnerKind::ModGraph,
        }
    }
    fn allocate(
        kind: ProjectOwnerKind,
        batch: &mut AllocationBatch,
    ) -> Result<Self, ProjectReservationError> {
        Ok(match kind {
            ProjectOwnerKind::Instrument => Self::Instrument(ReservedInstrumentOwner {
                instrument: batch.allocate()?,
                patch: batch.allocate()?,
                channel: batch.allocate()?,
                graphs: InstrumentGraphTargets::new(batch.allocate()?, batch.allocate()?)?,
            }),
            ProjectOwnerKind::Track => Self::Track(batch.allocate()?),
            ProjectOwnerKind::Pattern => Self::Pattern(batch.allocate()?),
            ProjectOwnerKind::ReturnBus => Self::ReturnBus(ReservedReturnOwner {
                bus: batch.allocate()?,
                effects: batch.allocate()?,
            }),
            ProjectOwnerKind::Section => Self::Section(batch.allocate()?),
            ProjectOwnerKind::NoteGraph => Self::NoteGraph(batch.allocate()?),
            ProjectOwnerKind::ModGraph => Self::ModGraph(batch.allocate()?),
        })
    }
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectReservationError {
    #[error(transparent)]
    Census(#[from] ProjectCensusError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error("reserved owner IDs were not minted by the supplied allocation batch")]
    BatchContext,
    #[error("reserved owner IDs do not match the native allocation namespace/floor")]
    AllocationContext,
    #[error("reserved owner targets disagree with the source census")]
    Invariant,
}
#[derive(Debug)]
pub enum ReservedOwnerResolution<'a> {
    Reserved(&'a ReservedProjectOwner),
    Ambiguous(&'a [JsonPointer]),
    AbsentPool(&'a ProjectOwnerPool),
    UnavailablePool(&'a ProjectOwnerPool),
    Undeclared,
}
/// The complete raw census remains available after reservation. A later owner
/// construction failure does not delete or reinterpret a source declaration.
#[derive(Debug)]
#[must_use]
pub struct ReservedProjectOwners {
    census: ProjectOwnerCensus,
    batch: AllocationBatchIdentity,
    allocation: AllocationState,
    targets: BTreeMap<ProjectOwnerKey, ReservedProjectOwner>,
    pub(super) notes: Option<super::ReservedProjectNoteOwners>,
}
impl ReservedProjectOwners {
    pub fn note_owners(&self) -> Option<&super::ReservedProjectNoteOwners> {
        self.notes.as_ref()
    }
    pub(super) fn reserved_ordinals(
        &self,
        allocation: &AllocationBatch,
        authority: &AllocationAuthority,
    ) -> Result<BTreeSet<EntityOrdinal>, ProjectReservationError> {
        self.check_allocation(allocation, authority)?;
        let mut result = BTreeSet::new();
        for (_, pool) in self.census.pools() {
            for entry in pool.entries() {
                if entry.disposition() != super::ProjectOwnerDisposition::Unique {
                    continue;
                }
                let key = entry.key().ok_or(ProjectReservationError::Invariant)?;
                let ReservedOwnerResolution::Reserved(owner) =
                    self.resolve(self.census.source(), allocation, authority, key)?
                else {
                    return Err(ProjectReservationError::Invariant);
                };
                match owner {
                    ReservedProjectOwner::Instrument(owner) => result.extend([
                        owner.instrument().ordinal(),
                        owner.patch().ordinal(),
                        owner.channel().ordinal(),
                        owner.graphs().voice().ordinal(),
                        owner.graphs().effects().ordinal(),
                    ]),
                    ReservedProjectOwner::ReturnBus(owner) => {
                        result.extend([owner.bus().ordinal(), owner.effects().ordinal()])
                    }
                    ReservedProjectOwner::Track(id) => {
                        result.insert(id.ordinal());
                    }
                    ReservedProjectOwner::Pattern(id) => {
                        result.insert(id.ordinal());
                    }
                    ReservedProjectOwner::Section(id) => {
                        result.insert(id.ordinal());
                    }
                    ReservedProjectOwner::NoteGraph(id) | ReservedProjectOwner::ModGraph(id) => {
                        result.insert(id.ordinal());
                    }
                }
            }
        }
        if let Some(notes) = &self.notes {
            result.extend(notes.reserved_ordinals());
        }
        Ok(result)
    }
    pub fn census(&self) -> &ProjectOwnerCensus {
        &self.census
    }
    pub const fn allocation(&self) -> &AllocationState {
        &self.allocation
    }
    fn matches_allocation(&self, allocation: &AllocationState) -> bool {
        allocation.namespace() == self.allocation.namespace()
            && allocation.high_water() >= self.allocation.high_water()
    }
    /// Reserved identities are provisional: only final construction can decide
    /// whether that source owner is retained. No reference may infer retention
    /// merely because this lookup can supply an identity. The actual originating
    /// batch and its still-current authority are checked on every lookup.
    pub fn resolve(
        &self,
        source: &Arc<SourceDocument>,
        allocation: &AllocationBatch,
        authority: &AllocationAuthority,
        key: ProjectOwnerKey,
    ) -> Result<ReservedOwnerResolution<'_>, ProjectReservationError> {
        let resolution = self.census.resolve(source, key)?;
        self.check_allocation(allocation, authority)?;
        Ok(match resolution {
            ProjectOwnerResolution::Unique(_) => ReservedOwnerResolution::Reserved(
                self.targets
                    .get(&key)
                    .ok_or(ProjectReservationError::Invariant)?,
            ),
            ProjectOwnerResolution::Ambiguous(paths) => ReservedOwnerResolution::Ambiguous(paths),
            ProjectOwnerResolution::AbsentPool(pool) => ReservedOwnerResolution::AbsentPool(pool),
            ProjectOwnerResolution::UnavailablePool(pool) => {
                ReservedOwnerResolution::UnavailablePool(pool)
            }
            ProjectOwnerResolution::Undeclared => ReservedOwnerResolution::Undeclared,
        })
    }
    pub(super) fn check_allocation(
        &self,
        allocation: &AllocationBatch,
        authority: &AllocationAuthority,
    ) -> Result<(), ProjectReservationError> {
        if !self.batch.matches(allocation) {
            return Err(ProjectReservationError::BatchContext);
        }
        let snapshot = allocation.candidate_snapshot(authority)?;
        if !self.matches_allocation(&snapshot) {
            return Err(ProjectReservationError::AllocationContext);
        }
        Ok(())
    }
}
#[derive(Debug)]
#[must_use]
pub struct ProjectOwnerReservation {
    owners: ReservedProjectOwners,
    allocation: AllocationBatch,
}
impl ProjectOwnerReservation {
    pub const fn owners(&self) -> &ReservedProjectOwners {
        &self.owners
    }
    pub const fn allocation_batch(&self) -> &AllocationBatch {
        &self.allocation
    }
    pub fn into_parts(self) -> (ReservedProjectOwners, AllocationBatch) {
        (self.owners, self.allocation)
    }
}
/// Validate the batch's actual authority before minting. Allocation failure
/// drops the complete staged book/batch; the authority itself is unchanged.
/// Native namespace admission and final Application publication remain separate.
pub fn reserve_project_owners(
    census: ProjectOwnerCensus,
    mut allocation: AllocationBatch,
    authority: &AllocationAuthority,
) -> Result<ProjectOwnerReservation, ProjectReservationError> {
    let _initial = allocation.candidate_snapshot(authority)?;
    let mut targets = BTreeMap::new();
    for (kind, pool) in census.pools() {
        for entry in pool.entries() {
            if entry.disposition() != ProjectOwnerDisposition::Unique {
                continue;
            }
            let key = entry.key().ok_or(ProjectReservationError::Invariant)?;
            if key.kind() != kind {
                return Err(ProjectReservationError::Invariant);
            }
            let target = ReservedProjectOwner::allocate(kind, &mut allocation)?;
            if targets.insert(key, target).is_some() {
                return Err(ProjectReservationError::Invariant);
            }
        }
    }
    let snapshot = allocation.candidate_snapshot(authority)?;
    Ok(ProjectOwnerReservation {
        owners: ReservedProjectOwners {
            census,
            batch: allocation.identity(),
            allocation: snapshot,
            targets,
            notes: None,
        },
        allocation,
    })
}
