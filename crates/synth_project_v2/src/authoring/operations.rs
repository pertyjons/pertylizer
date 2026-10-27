//! Experimental Application Core: typed, serialized (by `&mut self`) cold edits.
//!
//! Frontends hold snapshots and submit intents, never the privileged revision
//! owner. These Rust payloads are not persisted schemas or frontend wire DTOs.
//! The initial vocabulary is deliberately closed; additions need payload and
//! conformance definitions. Compilation/activation and undo/redo are separate.

use std::collections::BTreeSet;
use thiserror::Error;

use super::{
    AllocationAuthority, AllocationBatch,
    revision::{
        DocumentRevisionOwner, ExpectedRevision, OpenInstanceId, ProjectRevision, ProjectSnapshot,
        RevisionError, SnapshotEffect,
    },
};
use crate::{
    automation::{SongTick, TargetOwner},
    document::{
        AutomationTrack, InstrumentTrack, ProjectCandidate, Track, TrackMetadata,
        TrackPerformanceMix, TrackSendBinding,
    },
    graph::NodeDefinition,
    identity::{
        AllocationError, ClipId, GraphId, InstrumentId, NodeId, PatternId, PlacementId, TrackId,
    },
    identity_table::{EntityIdentity, IdentityTableError},
    notes::TickSpan,
    timeline::{AutomationPlacement, LoopMode, NodeBinding, PatternPlacement, Placement},
    values::{Frequency, LinearGain, Pan, Transpose},
};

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
count!(OperationCount);
count!(HistoryUnitCount);
count!(DocumentByteCount);
count!(OperationPosition);

/// Logical admission limits, not an allocator/RSS or OS-OOM guarantee. Assets
/// are immutable and cannot be imported by this vocabulary. History retains at
/// most `history_units` before/after captures, each within `document_bytes`.
#[derive(Debug, Clone, Copy)]
pub struct ApplicationLimits {
    pub operations: OperationCount,
    pub document_bytes: DocumentByteCount,
    pub history_units: HistoryUnitCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct OperationOrdinal(u64);
impl OperationOrdinal {
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Minted only by the facade on admission; never a caller-supplied retry key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct OperationId {
    instance: OpenInstanceId,
    ordinal: OperationOrdinal,
}
impl OperationId {
    pub const fn instance(self) -> OpenInstanceId {
        self.instance
    }
    pub const fn ordinal(self) -> OperationOrdinal {
        self.ordinal
    }
}

/// No caller-supplied creation identity or nested automation declarations.
/// Both track roles append to authored track order; sends/targets must resolve
/// in the final candidate. New tracks start with empty owned automation.
#[derive(Debug, Clone, PartialEq)]
pub enum CreateTrack {
    Instrument {
        metadata: TrackMetadata,
        instrument: Option<InstrumentId>,
        mix: TrackPerformanceMix,
        sends: Vec<TrackSendBinding>,
    },
    Automation {
        metadata: TrackMetadata,
        enabled: bool,
        target: Option<TargetOwner>,
    },
}

/// A dependency on an earlier CreateTrack in this same atomic edit. Forward,
/// self and non-creation references refuse; positions are not persisted IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackTarget {
    Existing(TrackId),
    CreatedBy(OperationPosition),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipSource {
    Pattern {
        pattern: PatternId,
        transpose: Transpose,
        gain: LinearGain,
    },
    Automation(ClipId),
}

/// Explicit source binding map, including unbound slots; no inferred binding.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceClip {
    pub source: ClipSource,
    pub track: TrackTarget,
    pub start: SongTick,
    pub length_override: Option<TickSpan>,
    pub loop_mode: LoopMode,
    pub node_bindings: Vec<NodeBinding>,
}

/// Initial native descriptor vocabulary. Values carry their own checked units;
/// a mismatching node kind refuses rather than converting or ignoring a field.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParameterBaseValue {
    AmplifierLevel(LinearGain),
    AmplifierPan(Pan),
    OscillatorFrequency(Frequency),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ProjectOperation {
    CreateTrack(CreateTrack),
    SetParameterBase {
        graph: GraphId,
        node: NodeId,
        value: ParameterBaseValue,
    },
    PlaceClip(PlaceClip),
}

/// One ordered final-candidate transaction; no partial mode or per-item results.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct AtomicEdit(Vec<ProjectOperation>);
impl AtomicEdit {
    pub fn new(operations: Vec<ProjectOperation>) -> Self {
        Self(operations)
    }
    pub fn single(operation: ProjectOperation) -> Self {
        Self(vec![operation])
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OperationEffect {
    Complete,
    Partial,
    None,
}
/// Plan dominates Controls. These are preparation needs, never an activation
/// receipt; the initial parameter set can be delivered as control updates.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CompileImpact {
    None,
    Controls,
    Plan,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Error,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticCode {
    StaleRevision,
    ForeignInstance,
    InvalidOperation,
    ReferenceMissing,
    ResourceLimit,
    CounterExhausted,
    InternalFailure,
}
/// Stable structural paths; never display names or inferred persistent identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticPath {
    ExpectedRevision,
    Operation(OperationPosition),
    Entity(EntityIdentity),
    Asset(crate::assets::AssetId),
    Candidate,
    History,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperationDiagnostic {
    pub code: DiagnosticCode,
    pub severity: DiagnosticSeverity,
    pub path: DiagnosticPath,
    pub message: String,
}

#[derive(Debug)]
#[must_use]
pub struct OperationResult {
    id: OperationId,
    base: ProjectRevision,
    result: ProjectRevision,
    effect: OperationEffect,
    diagnostics: Vec<OperationDiagnostic>,
    created: Vec<EntityIdentity>,
    affected: Vec<EntityIdentity>,
    compile_impact: CompileImpact,
}
impl OperationResult {
    pub const fn id(&self) -> OperationId {
        self.id
    }
    pub const fn base_revision(&self) -> ProjectRevision {
        self.base
    }
    pub const fn result_revision(&self) -> ProjectRevision {
        self.result
    }
    pub const fn effect(&self) -> OperationEffect {
        self.effect
    }
    pub fn diagnostics(&self) -> &[OperationDiagnostic] {
        &self.diagnostics
    }
    pub fn created(&self) -> &[EntityIdentity] {
        &self.created
    }
    pub fn affected(&self) -> &[EntityIdentity] {
        &self.affected
    }
    pub const fn compile_impact(&self) -> CompileImpact {
        self.compile_impact
    }
}

/// Provisional in-memory handoff to 10C, not a durable history format or an
/// undo/redo API. Complete immutable captures retain assets and identity floors.
#[derive(Debug)]
#[must_use]
pub struct CommittedChange {
    operation: OperationId,
    before: ProjectSnapshot,
    after: ProjectSnapshot,
    affected: Vec<EntityIdentity>,
    compile_impact: CompileImpact,
}
impl CommittedChange {
    pub const fn operation(&self) -> OperationId {
        self.operation
    }
    pub fn before(&self) -> &ProjectSnapshot {
        &self.before
    }
    pub fn after(&self) -> &ProjectSnapshot {
        &self.after
    }
    pub fn affected(&self) -> &[EntityIdentity] {
        &self.affected
    }
    pub const fn compile_impact(&self) -> CompileImpact {
        self.compile_impact
    }
}

#[derive(Debug, Error)]
pub enum OperationAdmissionError {
    #[error("the operation counter is exhausted; no request was admitted")]
    CounterExhausted,
    #[error("initial snapshot exceeds the application document-byte limit")]
    InitialDocumentLimit,
}

/// Owns the sole mutable publication capability. One host owns this facade and
/// serializes calls. Possessing `&mut` is the trusted in-process authority;
/// remote syntax/authentication must be checked before calling it. No mutable
/// owner, arbitrary candidate publication or history restoration is exposed.
#[derive(Debug)]
#[must_use]
pub struct ApplicationCore {
    owner: DocumentRevisionOwner,
    last_operation: OperationOrdinal,
    limits: ApplicationLimits,
    history: Vec<CommittedChange>,
}
impl ApplicationCore {
    pub fn new(
        owner: DocumentRevisionOwner,
        limits: ApplicationLimits,
    ) -> Result<Self, OperationAdmissionError> {
        if owner.snapshot().encoded_length() > limits.document_bytes.get() {
            return Err(OperationAdmissionError::InitialDocumentLimit);
        }
        Ok(Self {
            owner,
            last_operation: OperationOrdinal(0),
            limits,
            history: Vec::new(),
        })
    }
    pub fn snapshot(&self) -> ProjectSnapshot {
        self.owner.snapshot()
    }
    pub fn history(&self) -> &[CommittedChange] {
        &self.history
    }

    pub fn execute(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<OperationResult, OperationAdmissionError> {
        self.execute_with_reservation(expected, edit, |history| history.try_reserve(1))
    }

    // Private cold preparation strategy: tests induce real reservation failure
    // through the complete transaction path; no host or runtime fault switch.
    fn execute_with_reservation(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
        reserve: impl FnOnce(&mut Vec<CommittedChange>) -> Result<(), std::collections::TryReserveError>,
    ) -> Result<OperationResult, OperationAdmissionError> {
        let ordinal = self
            .last_operation
            .0
            .checked_add(1)
            .ok_or(OperationAdmissionError::CounterExhausted)?;
        self.last_operation = OperationOrdinal(ordinal);
        let before = self.owner.snapshot();
        let id = OperationId {
            instance: before.revision().instance(),
            ordinal: self.last_operation,
        };
        let mut result = OperationResult {
            id,
            base: before.revision(),
            result: before.revision(),
            effect: OperationEffect::None,
            diagnostics: vec![],
            created: vec![],
            affected: vec![],
            compile_impact: CompileImpact::None,
        };
        if let Err(error) = self.apply(expected, edit, before, &mut result, reserve) {
            result.diagnostics.push(error);
        }
        Ok(result)
    }

    fn apply(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
        before: ProjectSnapshot,
        result: &mut OperationResult,
        reserve: impl FnOnce(&mut Vec<CommittedChange>) -> Result<(), std::collections::TryReserveError>,
    ) -> Result<(), OperationDiagnostic> {
        self.owner
            .check_expected(expected)
            .map_err(revision_diagnostic)?;
        if edit.0.len() > self.limits.operations.get() {
            return Err(diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::Candidate,
                "atomic edit exceeds the operation-count limit",
            ));
        }
        let mut candidate = before.document().candidate();
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let mut created = Vec::new();
        let mut touched = BTreeSet::new();
        let mut tracks = Vec::with_capacity(edit.0.len());
        for (position, operation) in edit.0.into_iter().enumerate() {
            let path = DiagnosticPath::Operation(OperationPosition::new(position));
            let new_track = apply_operation(
                &mut candidate,
                &before.document().data().tracks,
                &mut batch,
                operation,
                &tracks,
                &mut created,
                &mut touched,
            )
            .map_err(|error| error.at(path))?;
            tracks.push(new_track);
        }
        candidate.allocation = batch
            .candidate_snapshot(&authority)
            .map_err(|error| EditError::Allocation(error).at(DiagnosticPath::Candidate))?;
        let prepared = self
            .owner
            .prepare(expected, candidate, before.assets().clone())
            .map_err(revision_diagnostic)?;
        if prepared.encoded_length() > self.limits.document_bytes.get() {
            return Err(diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::Candidate,
                "candidate exceeds the document-byte limit",
            ));
        }
        let old = before.document().data();
        let new = prepared.candidate().data();
        let changes: Vec<_> = touched
            .into_iter()
            .filter(|entity: &EditedEntity| entity.changed(old, new))
            .collect();
        let mut affected: Vec<_> = changes.iter().map(|entity| entity.identity()).collect();
        affected.sort();
        // Check the publication primitive's encoded effect as well as the typed
        // semantic diff. Disagreement is an internal refusal, never a false
        // success or a silently dropped canonical change in release builds.
        match (prepared.effect(), affected.is_empty()) {
            (SnapshotEffect::Unchanged, true) => return Ok(()),
            (SnapshotEffect::Published, false) => {}
            _ => {
                return Err(diagnostic(
                    DiagnosticCode::InternalFailure,
                    DiagnosticPath::Candidate,
                    "encoded and typed operation effects disagree",
                ));
            }
        }
        if self.history.len() >= self.limits.history_units.get() {
            return Err(diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::History,
                "retained history is full; no change was published",
            ));
        }
        reserve(&mut self.history).map_err(|_| {
            diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::History,
                "cannot reserve a committed history unit",
            )
        })?;
        let compile_impact = changes
            .iter()
            .map(EditedEntity::compile_impact)
            .max()
            .unwrap_or(CompileImpact::None);
        // Stage history and every result allocation before the publication point.
        let mut change = CommittedChange {
            operation: result.id,
            before,
            after: self.owner.snapshot(),
            affected: affected.clone(),
            compile_impact,
        };
        let publication = self.owner.commit(prepared).map_err(revision_diagnostic)?;
        if publication.effect() == SnapshotEffect::Unchanged {
            return Err(diagnostic(
                DiagnosticCode::InternalFailure,
                DiagnosticPath::Candidate,
                "a prepared change was not published",
            ));
        }
        change.after = publication.snapshot().clone();
        result.result = change.after.revision();
        result.effect = OperationEffect::Complete;
        result.created = created;
        result.affected = affected;
        result.compile_impact = compile_impact;
        self.history.push(change); // capacity reserved before publication
        Ok(())
    }
}

// An exhaustive vocabulary of directly editable records. New entity kinds
// require defining their comparison and compile effect rather than falling
// through a catch-all that can silently discard a real edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EditedEntity {
    Track(TrackId),
    Placement(PlacementId),
    Node(NodeId),
}
impl EditedEntity {
    fn identity(self) -> EntityIdentity {
        match self {
            Self::Track(id) => EntityIdentity::of(id),
            Self::Placement(id) => EntityIdentity::of(id),
            Self::Node(id) => EntityIdentity::of(id),
        }
    }
    fn changed(self, old: &ProjectCandidate, new: &ProjectCandidate) -> bool {
        match self {
            Self::Track(id) => {
                old.tracks.iter().find(|t| t.id() == id) != new.tracks.iter().find(|t| t.id() == id)
            }
            Self::Placement(id) => {
                old.placements.iter().find(|p| p.id() == id)
                    != new.placements.iter().find(|p| p.id() == id)
            }
            Self::Node(id) => {
                old.dsp_nodes().find(|n| n.id == id) != new.dsp_nodes().find(|n| n.id == id)
            }
        }
    }
    fn compile_impact(&self) -> CompileImpact {
        match self {
            Self::Track(_) | Self::Placement(_) => CompileImpact::Plan,
            Self::Node(_) => CompileImpact::Controls,
        }
    }
}

#[derive(Debug, Error)]
enum EditError {
    #[error("cannot allocate a fresh domain identity: {0}")]
    Allocation(#[from] AllocationError),
    #[error("requested target kind, role or owner is unavailable: {0:?}")]
    Missing(EntityIdentity),
    #[error("parameter value does not match the target node kind")]
    ParameterKind,
    #[error("track dependency must name an earlier CreateTrack in this atomic edit")]
    TrackDependency,
}
impl EditError {
    fn at(self, path: DiagnosticPath) -> OperationDiagnostic {
        let (code, path) = match &self {
            Self::Allocation(AllocationError::Exhausted | AllocationError::AbortedBatch) => {
                (DiagnosticCode::CounterExhausted, path)
            }
            Self::Allocation(
                AllocationError::StaleBatch
                | AllocationError::NamespaceMismatch
                | AllocationError::BeyondHighWater,
            ) => (DiagnosticCode::InternalFailure, path),
            Self::Missing(id) => (
                DiagnosticCode::ReferenceMissing,
                DiagnosticPath::Entity(*id),
            ),
            Self::ParameterKind | Self::TrackDependency => (DiagnosticCode::InvalidOperation, path),
        };
        diagnostic(code, path, self.to_string())
    }
}

fn apply_operation(
    candidate: &mut ProjectCandidate,
    existing_tracks: &[Track],
    batch: &mut AllocationBatch,
    operation: ProjectOperation,
    tracks: &[Option<TrackId>],
    created: &mut Vec<EntityIdentity>,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<Option<TrackId>, EditError> {
    match operation {
        ProjectOperation::CreateTrack(draft) => {
            let id = batch.allocate()?;
            let track = match draft {
                CreateTrack::Instrument {
                    metadata,
                    instrument,
                    mix,
                    sends,
                } => Track::Instrument(InstrumentTrack {
                    id,
                    metadata,
                    instrument,
                    mix,
                    sends,
                    automation: vec![],
                }),
                CreateTrack::Automation {
                    metadata,
                    enabled,
                    target,
                } => Track::Automation(AutomationTrack {
                    id,
                    metadata,
                    enabled,
                    target,
                    automation: vec![],
                }),
            };
            candidate.tracks.push(track);
            created.push(EntityIdentity::of(id));
            touched.insert(EditedEntity::Track(id));
            Ok(Some(id))
        }
        ProjectOperation::SetParameterBase { graph, node, value } => {
            let graph = candidate
                .dsp_graphs_mut()
                .find(|g| g.id == graph)
                .ok_or(EditError::Missing(EntityIdentity::of(graph)))?;
            let target = graph
                .nodes
                .iter_mut()
                .find(|n| n.id == node)
                .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
            match (&mut target.definition, value) {
                (NodeDefinition::Amplifier(config), ParameterBaseValue::AmplifierLevel(v)) => {
                    config.level = v
                }
                (NodeDefinition::Amplifier(config), ParameterBaseValue::AmplifierPan(v)) => {
                    config.pan = v
                }
                (
                    NodeDefinition::Oscillator(config),
                    ParameterBaseValue::OscillatorFrequency(v),
                ) => config.frequency = v,
                _ => return Err(EditError::ParameterKind),
            }
            touched.insert(EditedEntity::Node(node));
            Ok(None)
        }
        ProjectOperation::PlaceClip(draft) => {
            let track = match draft.track {
                TrackTarget::Existing(id) => {
                    if !existing_tracks.iter().any(|track| track.id() == id) {
                        return Err(EditError::Missing(EntityIdentity::of(id)));
                    }
                    id
                }
                TrackTarget::CreatedBy(position) => tracks
                    .get(position.get())
                    .copied()
                    .flatten()
                    .ok_or(EditError::TrackDependency)?,
            };
            if matches!(&draft.source, ClipSource::Pattern { .. })
                && !candidate.tracks.iter().any(|target|
                    matches!(target, Track::Instrument(instrument) if instrument.id == track))
            {
                return Err(EditError::Missing(EntityIdentity::of(track)));
            }
            let id: PlacementId = batch.allocate()?;
            let placement = match draft.source {
                ClipSource::Pattern {
                    pattern,
                    transpose,
                    gain,
                } => Placement::Pattern(PatternPlacement {
                    id,
                    pattern,
                    track,
                    start: draft.start,
                    length_override: draft.length_override,
                    loop_mode: draft.loop_mode,
                    transpose,
                    gain,
                    node_bindings: draft.node_bindings,
                }),
                ClipSource::Automation(clip) => Placement::Automation(AutomationPlacement {
                    id,
                    clip,
                    track,
                    start: draft.start,
                    length_override: draft.length_override,
                    loop_mode: draft.loop_mode,
                    node_bindings: draft.node_bindings,
                }),
            };
            candidate.placements.push(placement);
            created.push(EntityIdentity::of(id));
            touched.insert(EditedEntity::Placement(id));
            Ok(None)
        }
    }
}

fn diagnostic(
    code: DiagnosticCode,
    path: DiagnosticPath,
    message: impl Into<String>,
) -> OperationDiagnostic {
    OperationDiagnostic {
        code,
        severity: DiagnosticSeverity::Error,
        path,
        message: message.into(),
    }
}
fn revision_diagnostic(error: RevisionError) -> OperationDiagnostic {
    let (code, path) = match &error {
        RevisionError::StaleRevision { .. } => (
            DiagnosticCode::StaleRevision,
            DiagnosticPath::ExpectedRevision,
        ),
        RevisionError::ForeignInstance { .. } => (
            DiagnosticCode::ForeignInstance,
            DiagnosticPath::ExpectedRevision,
        ),
        RevisionError::CounterExhausted => {
            (DiagnosticCode::CounterExhausted, DiagnosticPath::Candidate)
        }
        RevisionError::Document(error) => return document_diagnostic(error),
        RevisionError::Asset(crate::assets::AssetError::Allocation(_)) => {
            (DiagnosticCode::ResourceLimit, DiagnosticPath::Candidate)
        }
        RevisionError::Asset(crate::assets::AssetError::Missing(id)) => {
            (DiagnosticCode::ReferenceMissing, DiagnosticPath::Asset(*id))
        }
        RevisionError::Asset(_)
        | RevisionError::Script(_)
        | RevisionError::Mint(_)
        | RevisionError::Encoding(_)
        | RevisionError::ForeignNamespace
        | RevisionError::ForeignPreparation => {
            (DiagnosticCode::InternalFailure, DiagnosticPath::Candidate)
        }
    };
    diagnostic(code, path, error.to_string())
}

fn document_diagnostic(error: &crate::document::DocumentError) -> OperationDiagnostic {
    use crate::document::DocumentError;
    let (code, path) = match error {
        // This vocabulary cannot submit declarations or their owners. A failed
        // declaration census is therefore a preparation defect, not bad intent.
        DocumentError::Identity(cause) => (
            DiagnosticCode::InternalFailure,
            DiagnosticPath::Entity(identity_error_target(cause)),
        ),
        DocumentError::Reference { error: cause, .. } => {
            let code = match cause {
                IdentityTableError::Missing(_)
                | IdentityTableError::KindMismatch { .. }
                | IdentityTableError::OwnerMismatch { .. } => DiagnosticCode::ReferenceMissing,
                IdentityTableError::Duplicate { .. }
                | IdentityTableError::BeyondHighWater(_)
                | IdentityTableError::OwnershipCycle(_) => DiagnosticCode::InternalFailure,
            };
            (code, DiagnosticPath::Entity(identity_error_target(cause)))
        }
        DocumentError::GraphRole { target, .. } | DocumentError::NodeRole { target, .. } => (
            DiagnosticCode::ReferenceMissing,
            DiagnosticPath::Entity(*target),
        ),
        DocumentError::SendRole(id) => (
            DiagnosticCode::ReferenceMissing,
            DiagnosticPath::Entity(EntityIdentity::of(*id)),
        ),
        _ => (DiagnosticCode::InvalidOperation, DiagnosticPath::Candidate),
    };
    diagnostic(code, path, error.to_string())
}

fn identity_error_target(error: &IdentityTableError) -> EntityIdentity {
    match error {
        IdentityTableError::Missing(id)
        | IdentityTableError::BeyondHighWater(id)
        | IdentityTableError::OwnershipCycle(id) => *id,
        IdentityTableError::KindMismatch { expected, .. } => *expected,
        IdentityTableError::Duplicate { second, .. } => *second,
        IdentityTableError::OwnerMismatch { entity, .. } => *entity,
    }
}

#[cfg(test)]
#[path = "operations_tests.rs"]
mod tests;
