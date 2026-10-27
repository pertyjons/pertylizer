//! Explicit per-instrument import policies, separate from required entity bindings.

use super::{
    CopyContext, CopyIdentityError, CopyReferenceBindings, CopyReferenceError,
    instrument::copied_source,
    usage::{CopyUsageAudit, CopyUse},
};
use crate::{
    document::{AudioTap, AudioTapOwner, DocumentError, InstrumentInstance},
    graph::DspGraphRole,
    identity::{BusId, EditorLayoutId, GraphId, InstrumentId, PersistentId, TuningId},
    identity_table::{EntityIdentity, IdentityTableError},
    tuning::TuningSelection,
};
use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    sync::Arc,
};
use thiserror::Error;

/// A caller's explicit destination meaning for a source ProjectDefault selection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultTuningCopy {
    FollowDestinationDefault,
    Definition(TuningId),
}

#[derive(Debug, Clone, Copy)]
enum DefaultTuningTarget {
    Destination(DefaultTuningCopy),
    CopiedDefinition(TuningId),
}

/// Private preparation state tied to its actual plan. No mutable bindings getter
/// allows foreign-plan replacement. Choices are per copied source instrument.
#[derive(Debug)]
#[must_use]
pub struct CopyModelBindings<'plan> {
    plan: &'plan CopyContext,
    references: CopyReferenceBindings<'plan>,
    default_tuning: BTreeMap<InstrumentId, DefaultTuningTarget>,
    omitted_sidechains: BTreeSet<InstrumentId>,
    audit: Option<Arc<CopyUsageAudit>>,
}
impl CopyContext {
    pub fn model_bindings(&self) -> Result<CopyModelBindings<'_>, CopyModelError> {
        Ok(CopyModelBindings {
            plan: self,
            references: self.reference_bindings()?,
            default_tuning: BTreeMap::new(),
            omitted_sidechains: BTreeSet::new(),
            audit: None,
        })
    }
}
impl CopyModelBindings<'_> {
    pub(super) fn audited(&self) -> (Self, Arc<CopyUsageAudit>) {
        let audit = Arc::new(CopyUsageAudit::default());
        (
            Self {
                plan: self.plan,
                references: self.references.audited(Arc::clone(&audit)),
                default_tuning: self.default_tuning.clone(),
                omitted_sidechains: self.omitted_sidechains.clone(),
                audit: Some(Arc::clone(&audit)),
            },
            audit,
        )
    }
    pub(super) fn expected_uses(&self) -> BTreeSet<CopyUse> {
        self.references
            .explicit_sources()
            .map(CopyUse::Reference)
            .chain(
                self.default_tuning
                    .keys()
                    .copied()
                    .map(CopyUse::DefaultTuning),
            )
            .chain(
                self.omitted_sidechains
                    .iter()
                    .copied()
                    .map(CopyUse::SidechainOmission),
            )
            .collect()
    }
    pub(super) fn choice_count(&self) -> Option<usize> {
        self.references
            .explicit_count()
            .checked_add(self.default_tuning.len())?
            .checked_add(self.omitted_sidechains.len())
    }

    /// Bind a source and destination of the same persistent kind.
    ///
    /// ```compile_fail
    /// use synth_project_v2::{authoring::copy::CopyModelBindings, identity::{SampleMapId, BusId}};
    /// fn wrong_kind(bindings: &mut CopyModelBindings<'_>, source: SampleMapId, target: BusId) {
    ///     bindings.bind(source, target).unwrap();
    /// }
    /// ```
    pub fn bind<I: PersistentId>(
        &mut self,
        source: I,
        destination: I,
    ) -> Result<(), CopyModelError> {
        Ok(self.references.bind(source, destination)?)
    }
    /// Interpret a copied source's symbolic default using an explicit destination
    /// choice. Definition IDs belong to the destination and are never remapped.
    pub fn bind_default_tuning(
        &mut self,
        instrument: InstrumentId,
        target: DefaultTuningCopy,
    ) -> Result<(), CopyModelError> {
        self.require_default_source(instrument)?;
        match target {
            DefaultTuningCopy::Definition(target) => self.references.require_destination(target)?,
            DefaultTuningCopy::FollowDestinationDefault => self
                .references
                .require_destination(self.plan.destination.document().data().default_tuning)?,
        }
        match self.default_tuning.entry(instrument) {
            Entry::Occupied(_) => Err(CopyModelError::DuplicateDefaultTuning(instrument)),
            Entry::Vacant(entry) => {
                entry.insert(DefaultTuningTarget::Destination(target));
                Ok(())
            }
        }
    }
    /// Explicitly convert this imported source's symbolic default into a fixed
    /// reference to its selected copied tuning. No destination ID is an input.
    pub fn bind_default_to_copied_tuning(
        &mut self,
        instrument: InstrumentId,
    ) -> Result<(), CopyModelError> {
        self.require_default_source(instrument)?;
        let source_default = self.plan.source.document().data().default_tuning;
        let target = self
            .plan
            .remap_owned(&self.plan.qualify_owned(source_default)?)?;
        match self.default_tuning.entry(instrument) {
            Entry::Occupied(_) => Err(CopyModelError::DuplicateDefaultTuning(instrument)),
            Entry::Vacant(entry) => {
                entry.insert(DefaultTuningTarget::CopiedDefinition(target));
                Ok(())
            }
        }
    }
    fn require_default_source(&self, instrument: InstrumentId) -> Result<(), CopyModelError> {
        let source = copied_source(self.plan, instrument)?;
        if self.plan.source_is_destination {
            return Err(CopyModelError::InDocumentPolicy(instrument));
        }
        if !matches!(
            source.performance.tuning,
            TuningSelection::ProjectDefault {}
        ) {
            return Err(CopyModelError::NotProjectDefault(instrument));
        }
        Ok(())
    }
    /// Explicitly omit this imported instrument's external optional sidechain.
    /// This never alters a shared BusId/ChannelId binding for another reference.
    pub fn omit_sidechain(&mut self, instrument: InstrumentId) -> Result<(), CopyModelError> {
        let source = copied_source(self.plan, instrument)?;
        if self.plan.source_is_destination {
            return Err(CopyModelError::InDocumentPolicy(instrument));
        }
        let tap = source
            .performance
            .sidechain
            .ok_or(CopyModelError::NoSidechain(instrument))?;
        let (target, owned) = match tap.owner {
            AudioTapOwner::Channel(id) => (EntityIdentity::of(id), self.plan.closure.contains(id)),
            AudioTapOwner::Bus(id) => (EntityIdentity::of(id), self.plan.closure.contains(id)),
        };
        if owned {
            return Err(CopyModelError::OwnedSidechainOmission { instrument, target });
        }
        if !self.omitted_sidechains.insert(instrument) {
            return Err(CopyModelError::DuplicateSidechainOmission(instrument));
        }
        Ok(())
    }
    pub(super) fn check_plan(&self, plan: &CopyContext) -> Result<(), CopyModelError> {
        if !Arc::ptr_eq(&self.plan.token, &plan.token) {
            return Err(CopyReferenceError::ForeignBindings.into());
        }
        Ok(self.references.check_plan(plan)?)
    }
    pub(super) fn references(&self) -> &CopyReferenceBindings<'_> {
        &self.references
    }
    pub(super) fn tuning(
        &self,
        source: &InstrumentInstance,
    ) -> Result<TuningSelection, CopyModelError> {
        match source.performance.tuning {
            TuningSelection::Definition { tuning } => Ok(TuningSelection::Definition {
                tuning: self.references.required(tuning)?,
            }),
            TuningSelection::ProjectDefault {} if self.plan.source_is_destination => {
                Ok(TuningSelection::ProjectDefault {})
            }
            TuningSelection::ProjectDefault {} => {
                let target = self
                    .default_tuning
                    .get(&source.id)
                    .ok_or(CopyModelError::MissingDefaultTuning(source.id))?;
                let selection = match target {
                    DefaultTuningTarget::Destination(
                        DefaultTuningCopy::FollowDestinationDefault,
                    ) => TuningSelection::ProjectDefault {},
                    DefaultTuningTarget::Destination(DefaultTuningCopy::Definition(tuning))
                    | DefaultTuningTarget::CopiedDefinition(tuning) => {
                        TuningSelection::Definition { tuning: *tuning }
                    }
                };
                if let Some(audit) = &self.audit {
                    audit.record(CopyUse::DefaultTuning(source.id));
                }
                Ok(selection)
            }
        }
    }
    pub(super) fn sidechain(
        &self,
        source: &InstrumentInstance,
    ) -> Result<Option<AudioTap>, CopyModelError> {
        let Some(AudioTap { owner, position }) = source.performance.sidechain else {
            return Ok(None);
        };
        if self.omitted_sidechains.contains(&source.id) {
            if let Some(audit) = &self.audit {
                audit.record(CopyUse::SidechainOmission(source.id));
            }
            return Ok(None);
        }
        let owner = match owner {
            AudioTapOwner::Channel(id) => AudioTapOwner::Channel(self.references.required(id)?),
            AudioTapOwner::Bus(id) => AudioTapOwner::Bus(self.references.required(id)?),
        };
        Ok(Some(AudioTap { owner, position }))
    }
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum CopyModelError {
    #[error("copied Mod Grid has invalid local data: {0}")]
    ModGrid(#[from] crate::mod_grid::ModGridDataError),
    #[error("planned Mod Grid identity {0:?} was not materialized exactly once")]
    ModGridCoverage(EntityIdentity),
    #[error("copy document census failed: {0}")]
    CopyCensus(#[source] Box<DocumentError>),
    #[error("copy admission failed: {0}")]
    Admission(#[from] super::CopyAdmissionError),
    #[error("copy publication preparation failed: {0}")]
    Publication(#[source] Box<crate::authoring::revision::RevisionError>),
    #[error("selected source master {0} requires explicit replacement policy")]
    MasterReplacementRequired(BusId),
    #[error("master replacement requires source master {0} in the selected closure")]
    MasterNotSelected(BusId),
    #[error("source bus {0} materialized with the wrong role")]
    UnexpectedBusRole(BusId),
    #[error("mapped copied entity was not materialized: {0:?}")]
    MissingCopiedEntity(EntityIdentity),
    #[error("candidate introduced an unplanned entity: {0:?}")]
    UnexpectedCopiedEntity(EntityIdentity),
    #[error("candidate removed an unrelated destination entity: {0:?}")]
    UnexpectedRemoval(EntityIdentity),
    #[error("candidate retained an entity declared removed by role replacement: {0:?}")]
    RetainedReplacedEntity(EntityIdentity),
    #[error("binding consumption audit is unavailable or inconsistent")]
    BindingAuditUnavailable,
    #[error("explicit source binding was not consumed: {0:?}")]
    UnusedReferenceBinding(EntityIdentity),
    #[error("explicit default-tuning policy was not consumed for instrument {0}")]
    UnusedDefaultTuningPolicy(InstrumentId),
    #[error("explicit sidechain omission was not consumed for instrument {0}")]
    UnusedSidechainOmission(InstrumentId),
    #[error("planned section identity {0:?} was not materialized exactly once")]
    SectionCoverage(EntityIdentity),
    #[error("selected layout {layout} requires its owned graph {graph} to be selected")]
    EditorGraphNotSelected {
        layout: EditorLayoutId,
        graph: GraphId,
    },
    #[error("selected layout {layout} requires its owned instrument {instrument} to be selected")]
    EditorInstrumentNotSelected {
        layout: EditorLayoutId,
        instrument: InstrumentId,
    },
    #[error("planned editor identity {0:?} was not materialized exactly once")]
    EditorCoverage(EntityIdentity),
    #[error("selected source bus {0} has no master or return definition")]
    MissingBus(BusId),
    #[error("planned Note Grid identity {0:?} was not materialized exactly once")]
    NoteGridCoverage(EntityIdentity),
    #[error("planned timeline identity {0:?} was not materialized exactly once")]
    TimelineCoverage(EntityIdentity),
    #[error("invalid copied tuning: {0}")]
    Tuning(#[from] crate::tuning::TuningError),
    #[error("copied tuning catalog identity validation failed: {0}")]
    TuningCatalog(#[source] IdentityTableError),
    #[error("planned tuning identity {0:?} was not materialized exactly once")]
    TuningCoverage(EntityIdentity),
    #[error("invalid copied sampling content: {0}")]
    Sampling(#[from] crate::sampling::SamplingError),
    #[error("invalid transferred asset: {0}")]
    Asset(#[from] crate::assets::AssetError),
    #[error("planned sampling identity {0:?} was not materialized exactly once")]
    SamplingSelection(EntityIdentity),
    #[error("copy identity planning failed: {0}")]
    Plan(#[from] CopyIdentityError),
    #[error("copy reference resolution failed: {0}")]
    Reference(#[from] CopyReferenceError),
    #[error("source census failed: {0}")]
    SourceDocument(#[source] Box<DocumentError>),
    #[error("source identity is invalid: {0}")]
    SourceIdentity(#[from] IdentityTableError),
    #[error("source instrument is missing: {0}")]
    MissingInstrument(InstrumentId),
    #[error("associated layout {0} must be included in the copy selection")]
    LayoutNotSelected(EditorLayoutId),
    #[error("source instrument {0} requires an explicit destination default-tuning policy")]
    MissingDefaultTuning(InstrumentId),
    #[error("source instrument {0} has more than one default-tuning policy")]
    DuplicateDefaultTuning(InstrumentId),
    #[error("source instrument {0} does not select ProjectDefault tuning")]
    NotProjectDefault(InstrumentId),
    #[error("in-document instrument {0} must retain its existing reference intent")]
    InDocumentPolicy(InstrumentId),
    #[error("source instrument {0} has no sidechain to omit")]
    NoSidechain(InstrumentId),
    #[error("instrument {instrument} cannot omit its copied owned target {target:?}")]
    OwnedSidechainOmission {
        instrument: InstrumentId,
        target: EntityIdentity,
    },
    #[error("source instrument {0} has more than one sidechain omission request")]
    DuplicateSidechainOmission(InstrumentId),
    #[error("graph {graph} has role {actual:?}, expected {expected:?}")]
    GraphRole {
        graph: GraphId,
        expected: DspGraphRole,
        actual: DspGraphRole,
    },
    #[error("graph {0} does not carry the required container order shape")]
    GraphOrder(GraphId),
}

impl super::CopyIdentityPlan {
    pub fn model_bindings(&self) -> Result<CopyModelBindings<'_>, CopyModelError> {
        self.context.model_bindings()
    }
}
