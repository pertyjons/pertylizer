//! Experimental Application Core: typed, serialized (by `&mut self`) cold edits.
//!
//! Frontends hold snapshots and submit intents, never the privileged revision
//! owner. These Rust payloads are not persisted schemas or frontend wire DTOs.
//! The initial vocabulary is deliberately closed; additions need payload and
//! conformance definitions. Compilation/activation and undo/redo are separate.

mod capture;
pub use capture::{CanonicalCapture, CaptureError};
mod asset_collection;
pub use asset_collection::{
    AssetCollectionEntry, AssetCollectionError, AssetCollectionLimits, AssetCollectionOutcome,
    AssetCollectionPlan, AssetCollectionReport, AssetCollectionStatus,
};
mod audio_import;
mod audit;
pub use audio_import::{
    InsertRecordedSampler, RecordedAudioDraft, RecordedAudioMaterialError, RecordedAudioTrigger,
    RecordedSampleDraft, RecordedSamplerDraft, RecordedSamplerInsertionError,
};
mod editing;
mod grids;
pub use grids::GridEdit;
mod edits;
pub use editing::{EditorEdit, GroupProperty, MusicalEdit, PatternProperties, ScriptValue};
mod factories;
mod fork;
mod locals;
mod note_commit;
pub use locals::{
    GraphTarget, InstrumentGraph, InstrumentTarget, LocalEndpoint, LocalGraphEdit, NodeTarget,
};
pub use note_commit::{
    NoteCommit, NoteCommitMode, NoteCommitWindow, NoteCommitWindowError, RecordedNoteDraft,
};
mod gesture;
mod history;
pub use gesture::{GestureDraft, GestureError, GestureUpdate, GestureUpdateStatus};
mod preparation;
pub use history::{
    HistoryControlError, HistoryDirection, HistoryPosition, HistoryStateId, HistoryTrimReport,
};
mod replacement;
pub use factories::{
    BoundTrackDraft, ChannelDraft, FactoryConnection, FactoryEndpoint, GraphDraft, InstrumentDraft,
    NativeNodeFactory, NodeDraft, NoteDraft, PatchDraft, PatternDraft, PatternTarget,
    SamplerParameters,
};
pub use replacement::SongReset;
mod samples;
pub use edits::{
    AutomationEdit, AutomationLaneDraft, AutomationLaneOwner, ConnectionPreview, DeleteEntity,
    GraphConnection, GraphEdit, InstrumentEdit, InstrumentProperty, RoutingEdit, TrackEdit,
};
pub use fork::ForkInstrument;
pub use preparation::{OperationReservation, PreparedOperation, ReservedOperation};
pub use samples::{
    OneZoneMapDraft, PcmSampleImport, SampleImportError, SampleImportMetadata, SampleMapTarget,
};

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
        AutomationTrack, InstrumentTrack, ProjectCandidate, ProjectDocument, Track, TrackMetadata,
        TrackPerformanceMix, TrackSendBinding,
    },
    graph::NodeDefinition,
    identity::{
        AllocationError, AutomationLaneId, BusId, ChannelId, ClipId, EdgeId, GraphId, InstrumentId,
        NodeId, NoteId, PatchId, PatternId, PlacementId, TrackId,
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
count!(AssetCollectionEntryCount);
count!(OperationCount);
count!(HistoryUnitCount);
count!(DocumentByteCount);
count!(OperationPosition);
count!(FactoryNodePosition);

macro_rules! byte_count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[must_use]
        pub struct $name(u64);
        impl $name {
            pub const fn new(value: u64) -> Self {
                Self(value)
            }
            pub const fn as_u64(self) -> u64 {
                self.0
            }
        }
    };
}
byte_count!(RetainedAssetByteCount);
byte_count!(PreparationByteCount);
byte_count!(HistoryByteCount);

/// Logical payload limits, not allocator/RSS or OS-OOM guarantees. Retained
/// assets include all still-admitted payloads, including history-only assets.
/// Explicit orphan collection credits payloads only after exclusive release. Preparation counts encoded before/candidate documents and
/// incoming asset payload bytes; forks additionally count their source capture and
/// intermediate copy document. History retains at most `history_units` transactions,
/// with a separate conservative retained-backing grant and current-capture grant.
#[derive(Debug, Clone, Copy)]
pub struct ApplicationLimits {
    pub operations: OperationCount,
    pub document_bytes: DocumentByteCount,
    pub history_units: HistoryUnitCount,
    /// Conservative retained charge for history backing, excluding current capture.
    pub history_bytes: HistoryByteCount,
    /// Separate charge for the current capture, including floor-reconciled undo.
    pub restoration_bytes: HistoryByteCount,
    pub retained_asset_bytes: RetainedAssetByteCount,
    pub preparation_bytes: PreparationByteCount,
    pub copy_entities: super::copy::CopyEntityCount,
    pub copy_choices: super::copy::CopyChoiceCount,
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

/// An earlier CreateTrack or instrument factory with an explicit bound track.
/// Forward, self and non-track outputs refuse; positions are not persisted IDs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrackTarget {
    Existing(TrackId),
    CreatedBy(OperationPosition),
}

#[derive(Debug, Clone, PartialEq)]
pub enum ClipSource {
    LocalPattern {
        pattern: OperationPosition,
        transpose: Transpose,
        gain: LinearGain,
    },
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
    Grid(GridEdit),
    InsertRecordedSampler(Box<InsertRecordedSampler>),
    CommitNotes(NoteCommit),
    LocalGraph(LocalGraphEdit),
    BindInstrument {
        track: TrackTarget,
        instrument: Option<InstrumentTarget>,
    },
    Editor(EditorEdit),
    Musical(MusicalEdit),
    /// Replace the complete native configuration without changing node identity or description.
    SetNodeConfiguration {
        graph: GraphTarget,
        node: NodeTarget,
        configuration: NativeNodeFactory,
    },
    /// Change a registered native field on the latest same-node configuration.
    SetParameterField {
        node: NodeId,
        change: super::parameter_fields::FieldChange,
    },
    /// Change a grid-owned field without replacing its node or hosted DSP.
    SetGridField {
        node: NodeId,
        change: super::parameter_fields::FieldChange,
    },
    /// Change one active Script declaration, preserving siblings and retired overrides.
    SetDeclaredScriptParameter {
        node: NodeId,
        parameter: crate::scripts::ScriptParameterId,
        value: crate::script_parameters::ScriptKnobValue,
    },
    SetNodeDescription {
        graph: GraphTarget,
        node: NodeTarget,
        description: String,
    },
    /// Replace sparse overrides by explicitly reserved names; omitted values are removed,
    /// while state identity and the complete name history remain retained.
    SetScriptValues {
        graph: GraphTarget,
        node: NodeTarget,
        values: Vec<ScriptValue>,
    },
    CreateInstrument(Box<InstrumentDraft>),
    /// Replace patch content while preserving instrument, patch, graph and channel identity.
    /// References to removed nodes must be explicitly removed in the same atomic edit.
    ReplaceInstrumentPatch {
        instrument: InstrumentId,
        draft: Box<PatchDraft>,
    },
    /// First operation of a song replacement transaction; append factories and placements
    /// in the same AtomicEdit. Instruments and sample assets remain project-owned.
    ResetSong(SongReset),
    AddNode {
        graph: GraphTarget,
        draft: NodeDraft,
    },
    CreatePattern(PatternDraft),
    AddNote {
        pattern: PatternTarget,
        draft: NoteDraft,
    },
    SetScriptSource {
        graph: GraphTarget,
        node: NodeTarget,
        source: crate::scripts::ScriptSourceText,
        reserve_names: Vec<crate::values::ParameterKey>,
    },
    /// Replace a root Script's binding table. The document checks that a
    /// signal or native parameter target names a root node of the Script's
    /// graph, that a Script parameter target names a reserved parameter of a
    /// root Script or of a Script hosted in a Mod Matrix slot of that graph,
    /// and that a parameter address matches its node's kind. A constant names
    /// no node. It does not check that a port or a native parameter key exists
    /// on the node; a caller offers only targets the node declares. A binding
    /// the source does not read is kept.
    SetScriptBindings {
        graph: GraphTarget,
        node: NodeTarget,
        bindings: crate::script_bindings::ScriptBindingTable,
    },
    CreateTrack(CreateTrack),
    SetParameterBase {
        graph: GraphId,
        node: NodeId,
        value: ParameterBaseValue,
    },
    PlaceClip(PlaceClip),
    SetNotePitch {
        pattern: PatternId,
        note: NoteId,
        pitch: synth_core_v2::MidiNote,
    },
    Graph(GraphEdit),
    Track(TrackEdit),
    Routing(RoutingEdit),
    Instrument(InstrumentEdit),
    Automation(AutomationEdit),
    Delete(DeleteEntity),
    ImportPcmSample(PcmSampleImport),
    ForkInstrument(ForkInstrument),
    BindSamplerMap {
        graph: GraphId,
        node: NodeId,
        map: SampleMapTarget,
    },
}

/// One ordered final-candidate transaction; no partial mode or per-item results.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct AtomicEdit(Vec<ProjectOperation>);
impl AtomicEdit {
    pub(in crate::authoring) fn operations(&self) -> &[ProjectOperation] {
        &self.0
    }
    pub fn new(operations: Vec<ProjectOperation>) -> Self {
        Self(operations)
    }
    pub fn single(operation: ProjectOperation) -> Self {
        Self(vec![operation])
    }
}

/// Trusted host attribution; this is neither identity nor authorization.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum OperationOrigin {
    Local,
    External,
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
    StalePreparation,
    ForeignInstance,
    InvalidOperation,
    ReferenceMissing,
    ReferenceInUse,
    ResourceLimit,
    CounterExhausted,
    InternalFailure,
}
/// Authored locations that can change without inventing a persisted entity ID.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AffectedReference {
    Entity(EntityIdentity),
    ProjectEditor,
    Song,
}

/// Stable structural paths; never display names or inferred persistent identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticPath {
    ProjectEditor,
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
    origin: OperationOrigin,
    base: ProjectRevision,
    result: ProjectRevision,
    effect: OperationEffect,
    diagnostics: Vec<OperationDiagnostic>,
    created: Vec<EntityIdentity>,
    affected: Vec<AffectedReference>,
    compile_impact: CompileImpact,
}
impl OperationResult {
    pub const fn origin(&self) -> OperationOrigin {
        self.origin
    }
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
    pub fn affected(&self) -> &[AffectedReference] {
        &self.affected
    }
    pub const fn compile_impact(&self) -> CompileImpact {
        self.compile_impact
    }
}

/// One retained transaction in the provisional snapshot history. Captures share
/// immutable assets; revision labels describe the original commit, not replay.
#[derive(Debug)]
#[must_use]
pub struct CommittedChange {
    operation: OperationId,
    origin: OperationOrigin,
    before: ProjectSnapshot,
    after: ProjectSnapshot,
    affected: Vec<AffectedReference>,
    compile_impact: CompileImpact,
}
impl CommittedChange {
    pub const fn origin(&self) -> OperationOrigin {
        self.origin
    }
    pub const fn operation(&self) -> OperationId {
        self.operation
    }
    pub fn before(&self) -> &ProjectSnapshot {
        &self.before
    }
    pub fn after(&self) -> &ProjectSnapshot {
        &self.after
    }
    pub fn affected(&self) -> &[AffectedReference] {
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
    #[error("prepared capability belongs to another owner; no receiving operation was admitted")]
    ForeignPreparation(Box<PreparedOperation>),
    #[error("initial snapshot exceeds the application document-byte limit")]
    InitialDocumentLimit,
    #[error("initial owner assets exceed the application retained-asset limit")]
    InitialAssetLimit,
    #[error("initial current capture or history capacity exceeds retained storage limits")]
    InitialHistoryLimit,
    #[error("cannot reserve the configured history capacity")]
    HistoryCapacity,
    #[error("cannot quote initial current capture storage: {0}")]
    InitialStorageQuote(#[from] crate::snapshot_storage::SnapshotStorageError),
}

/// Owns the sole mutable publication capability. One host owns this facade and
/// serializes calls. Possessing `&mut` is the trusted in-process authority;
/// remote syntax/authentication must be checked before calling it. No mutable
/// owner or arbitrary candidate publication is exposed. History restoration is
/// restricted to retained transactions through the same publication boundary.
#[derive(Debug)]
#[must_use]
pub struct ApplicationCore {
    owner: DocumentRevisionOwner,
    last_operation: OperationOrdinal,
    limits: ApplicationLimits,
    history: Vec<CommittedChange>,
    history_position: HistoryPosition,
    history_base: HistoryStateId,
    preparation_epoch: history::PreparationEpoch,
}
impl ApplicationCore {
    pub fn new(
        owner: DocumentRevisionOwner,
        limits: ApplicationLimits,
    ) -> Result<Self, OperationAdmissionError> {
        if owner.snapshot().encoded_length() > limits.document_bytes.get() {
            return Err(OperationAdmissionError::InitialDocumentLimit);
        }
        if asset_byte_length(owner.admitted_assets())
            .is_none_or(|bytes| bytes.as_u64() > limits.retained_asset_bytes.as_u64())
        {
            return Err(OperationAdmissionError::InitialAssetLimit);
        }
        let mut history = Vec::new();
        history
            .try_reserve_exact(limits.history_units.get())
            .map_err(|_| OperationAdmissionError::HistoryCapacity)?;
        let initial = owner.snapshot();
        if initial.retained_storage_bytes()?.as_u64() > limits.restoration_bytes.as_u64()
            || history::capacity_bytes(&history)
                .is_none_or(|bytes| bytes > limits.history_bytes.as_u64())
        {
            return Err(OperationAdmissionError::InitialHistoryLimit);
        }
        Ok(Self {
            owner,
            last_operation: OperationOrdinal(0),
            limits,
            history,
            history_position: HistoryPosition::ZERO,
            history_base: HistoryStateId::root(initial.revision()),
            preparation_epoch: history::PreparationEpoch::ZERO,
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
        self.execute_with_origin(expected, edit, OperationOrigin::Local)
    }

    pub fn execute_with_origin(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
        origin: OperationOrigin,
    ) -> Result<OperationResult, OperationAdmissionError> {
        let prepared = self.prepare_with_origin(expected, edit, origin)?;
        self.finish_preparation(prepared)
    }

    /// Perform all fallible candidate, result and history preparation without
    /// publishing. The host owns the returned candidate and must bound how many
    /// it retains: logical preparation limits apply per request, not as a queue.
    /// Admission consumes one OperationId even when the candidate is dropped.
    pub fn prepare(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
    ) -> Result<PreparedOperation, OperationAdmissionError> {
        self.prepare_with_origin(expected, edit, OperationOrigin::Local)
    }

    /// Fix trusted host attribution at admission, including refused/no-op work.
    pub fn prepare_with_origin(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
        origin: OperationOrigin,
    ) -> Result<PreparedOperation, OperationAdmissionError> {
        let (before, mut result) = self.admit_preparation(origin)?;
        let change = match self.prepare_change(expected, edit, before.clone(), &mut result) {
            Ok(change) => change,
            Err(error) => {
                result.diagnostics.push(error);
                None
            }
        };
        Ok(PreparedOperation {
            epoch: self.preparation_epoch,
            before,
            result,
            change,
        })
    }

    fn admit_preparation(
        &mut self,
        origin: OperationOrigin,
    ) -> Result<(ProjectSnapshot, OperationResult), OperationAdmissionError> {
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
        let result = OperationResult {
            id,
            origin,
            base: before.revision(),
            result: before.revision(),
            effect: OperationEffect::None,
            diagnostics: vec![],
            created: vec![],
            affected: vec![],
            compile_impact: CompileImpact::None,
        };
        Ok((before, result))
    }

    fn prepare_change(
        &mut self,
        expected: ExpectedRevision,
        edit: AtomicEdit,
        before: ProjectSnapshot,
        result: &mut OperationResult,
    ) -> Result<Option<preparation::PreparedChange>, OperationDiagnostic> {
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
        let material_bytes = if let [ProjectOperation::InsertRecordedSampler(request)] =
            edit.0.as_slice()
        {
            let required = request.insertion_preparation_bytes().map_err(|error| {
                EditError::RecordedMaterial(error).at(DiagnosticPath::Candidate)
            })?;
            if required.as_u64() > self.limits.preparation_bytes.as_u64() {
                return Err(diagnostic(
                    DiagnosticCode::ResourceLimit,
                    DiagnosticPath::Candidate,
                    "recorded audio input and native material exceed the preparation-byte limit",
                ));
            }
            // incoming_bytes already charges the one PCM payload below. Keep
            // its header and other input/material storage in the extra charge.
            required
                .as_u64()
                .checked_sub(
                    u64::try_from(request.pcm().asset().bytes().len()).map_err(|_| {
                        EditError::Invalid("recorded PCM length overflow")
                            .at(DiagnosticPath::Candidate)
                    })?,
                )
                .ok_or_else(|| {
                    EditError::Invalid("invalid recorded material accounting")
                        .at(DiagnosticPath::Candidate)
                })?
        } else {
            0
        };
        let mut candidate = before.document().candidate();
        let mut state = OperationState::new(self.owner.admitted_assets().clone());
        state.additional_preparation_bytes = material_bytes;
        let sole_operation = edit.0.len() == 1;
        let operations = match edit.0.as_slice() {
            [ProjectOperation::ForkInstrument(request)] => {
                candidate = fork::prepare(&self.owner, &before, request, self.limits, &mut state)?;
                vec![]
            }
            _ => edit.0,
        };
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        for (position, operation) in operations.into_iter().enumerate() {
            let path = DiagnosticPath::Operation(OperationPosition::new(position));
            if position != 0 && matches!(operation, ProjectOperation::ResetSong(_)) {
                return Err(
                    EditError::Invalid("song reset must be the first atomic operation").at(path),
                );
            }
            if !sole_operation && matches!(operation, ProjectOperation::InsertRecordedSampler(_)) {
                return Err(EditError::Invalid(
                    "recorded sampler insertion must be the sole atomic operation",
                )
                .at(path));
            }
            let new_track = apply_operation(
                &mut candidate,
                before.document(),
                &mut batch,
                operation,
                &mut state,
            )
            .map_err(|error| error.at(path))?;
            state.finish_step(new_track);
        }
        candidate.allocation = batch
            .candidate_snapshot(&authority)
            .map_err(|error| EditError::Allocation(error).at(DiagnosticPath::Candidate))?;
        let removed: BTreeSet<_> = state
            .touched
            .iter()
            .filter(|entity| entity.removed(&candidate))
            .filter_map(|entity| entity.entity())
            .collect();
        let prepared = self
            .owner
            .prepare(expected, candidate, state.samples.assets)
            .map_err(|error| deletion_diagnostic(error, &removed))?;
        if prepared.encoded_length() > self.limits.document_bytes.get() {
            return Err(diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::Candidate,
                "candidate exceeds the document-byte limit",
            ));
        }
        let preparation_bytes =
            u64::try_from(before.encoded_length())
                .ok()
                .and_then(|before_bytes| {
                    u64::try_from(prepared.encoded_length())
                        .ok()
                        .and_then(|after_bytes| {
                            before_bytes
                                .checked_add(after_bytes)?
                                .checked_add(state.samples.incoming_bytes)?
                                .checked_add(state.additional_preparation_bytes)
                        })
                });
        if asset_byte_length(prepared.admitted_assets())
            .is_none_or(|bytes| bytes.as_u64() > self.limits.retained_asset_bytes.as_u64())
            || preparation_bytes.is_none_or(|bytes| bytes > self.limits.preparation_bytes.as_u64())
        {
            return Err(diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::Candidate,
                "candidate exceeds the retained-asset or logical preparation-byte limit",
            ));
        }
        let old = before.document().data();
        let new = prepared.candidate().data();
        let observed = audit::detect(
            before.document(),
            prepared.candidate(),
            &state.created,
            &state.touched,
        )?;
        let changes = observed.changes;
        let affected = observed.affected;
        // Check the publication primitive's encoded effect as well as the typed
        // semantic diff. Disagreement is an internal refusal, never a false
        // success or a silently dropped canonical change in release builds.
        match (prepared.effect(), affected.is_empty()) {
            (SnapshotEffect::Unchanged, true) => return Ok(None),
            (SnapshotEffect::Published, false) => {}
            _ => {
                return Err(diagnostic(
                    DiagnosticCode::InternalFailure,
                    DiagnosticPath::Candidate,
                    "encoded and typed operation effects disagree",
                ));
            }
        }
        if self.history_position.get() >= self.limits.history_units.get() {
            return Err(diagnostic(
                DiagnosticCode::ResourceLimit,
                DiagnosticPath::History,
                "retained history is full; no change was published",
            ));
        }
        let mut compile_impact = changes
            .iter()
            .map(|entity| entity.compile_impact(old, new))
            .max()
            .unwrap_or(CompileImpact::None);
        if !state.created.is_empty() {
            compile_impact = CompileImpact::Plan;
        }
        // Finish every history/result allocation and capture the exact future
        // snapshot before a final reservation can authorize publication.
        let after = prepared.publication_snapshot();
        let change = CommittedChange {
            operation: result.id,
            origin: result.origin,
            before,
            after,
            affected: affected.clone(),
            compile_impact,
        };
        self.check_history_storage(&change, history::HistoryMovement::Append)?;
        result.result = change.after.revision();
        result.effect = OperationEffect::Complete;
        result.created = state.created;
        result.affected = affected;
        result.compile_impact = compile_impact;
        Ok(Some(preparation::PreparedChange {
            document: Box::new(prepared),
            history: Box::new(change),
            movement: history::HistoryMovement::Append,
        }))
    }
}

// An exhaustive vocabulary of directly editable records. New entity kinds
// require defining their comparison and compile effect rather than falling
// through a catch-all that can silently discard a real edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EditedEntity {
    ProjectEditor,
    Song,
    Group(crate::identity::GroupId),
    Track(TrackId),
    Placement(PlacementId),
    Node(NodeId),
    Graph(GraphId),
    Edge(EdgeId),
    Lane(AutomationLaneId),
    Note(NoteId),
    Pattern(PatternId),
    Clip(ClipId),
    Instrument(InstrumentId),
    Patch(PatchId),
    Channel(ChannelId),
    Bus(BusId),
    Layout(crate::identity::EditorLayoutId),
    Sample(crate::identity::SampleId),
    SampleMap(crate::identity::SampleMapId),
    SampleZone(crate::identity::SampleZoneId),
}
impl EditedEntity {
    fn reference(self) -> AffectedReference {
        if self == Self::Song {
            return AffectedReference::Song;
        }
        match self.entity() {
            Some(entity) => AffectedReference::Entity(entity),
            None => AffectedReference::ProjectEditor,
        }
    }
    fn entity(self) -> Option<EntityIdentity> {
        Some(match self {
            Self::ProjectEditor | Self::Song => return None,
            Self::Group(id) => EntityIdentity::of(id),
            Self::Track(id) => EntityIdentity::of(id),
            Self::Placement(id) => EntityIdentity::of(id),
            Self::Node(id) => EntityIdentity::of(id),
            Self::Graph(id) => EntityIdentity::of(id),
            Self::Edge(id) => EntityIdentity::of(id),
            Self::Lane(id) => EntityIdentity::of(id),
            Self::Note(id) => EntityIdentity::of(id),
            Self::Pattern(id) => EntityIdentity::of(id),
            Self::Clip(id) => EntityIdentity::of(id),
            Self::Instrument(id) => EntityIdentity::of(id),
            Self::Patch(id) => EntityIdentity::of(id),
            Self::Channel(id) => EntityIdentity::of(id),
            Self::Bus(id) => EntityIdentity::of(id),
            Self::Layout(id) => EntityIdentity::of(id),
            Self::Sample(id) => EntityIdentity::of(id),
            Self::SampleMap(id) => EntityIdentity::of(id),
            Self::SampleZone(id) => EntityIdentity::of(id),
        })
    }
    fn changed(self, old: &ProjectCandidate, new: &ProjectCandidate) -> bool {
        edits::changed(self, old, new)
    }
    fn removed(&self, new: &ProjectCandidate) -> bool {
        !edits::present(*self, new)
    }
    fn compile_impact(&self, old: &ProjectCandidate, new: &ProjectCandidate) -> CompileImpact {
        edits::compile_impact(*self, old, new)
    }
}

#[derive(Debug, Error)]
enum EditError {
    #[error(transparent)]
    RecordedMaterial(#[from] RecordedAudioMaterialError),
    #[error("cannot allocate a fresh domain identity: {0}")]
    Allocation(#[from] AllocationError),
    #[error("requested target kind, role or owner is unavailable: {0:?}")]
    Missing(EntityIdentity),
    #[error(transparent)]
    ParameterField(#[from] super::parameter_fields::FieldError),
    #[error("parameter value does not match the target node kind")]
    ParameterKind,
    #[error("track dependency must name an earlier CreateTrack in this atomic edit")]
    TrackDependency,
    #[error("Script parameter reservation failed: {0}")]
    Script(#[from] crate::script_parameters::ScriptParameterStateError),
    #[error("{0}")]
    Invalid(&'static str),
}
impl EditError {
    fn at(self, path: DiagnosticPath) -> OperationDiagnostic {
        let (code, path) = match &self {
            Self::RecordedMaterial(error) => (
                match error {
                    RecordedAudioMaterialError::Definition(_)
                    | RecordedAudioMaterialError::Encoding(_) => DiagnosticCode::InvalidOperation,
                    _ => DiagnosticCode::ResourceLimit,
                },
                path,
            ),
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
            Self::ParameterKind
            | Self::TrackDependency
            | Self::Invalid(_)
            | Self::Script(_)
            | Self::ParameterField(_) => (DiagnosticCode::InvalidOperation, path),
        };
        diagnostic(code, path, self.to_string())
    }
}

struct OperationState {
    created: Vec<EntityIdentity>,
    touched: BTreeSet<EditedEntity>,
    tracks: Vec<Option<TrackId>>,
    samples: samples::SampleState,
    additional_preparation_bytes: u64,
    factories: factories::FactoryState,
}
impl OperationState {
    fn new(assets: crate::assets::CanonicalAssets) -> Self {
        Self {
            created: vec![],
            touched: BTreeSet::new(),
            tracks: vec![],
            samples: samples::SampleState::new(assets),
            additional_preparation_bytes: 0,
            factories: factories::FactoryState::new(),
        }
    }
    fn finish_step(&mut self, track: Option<TrackId>) {
        self.tracks.push(track);
        self.samples.finish_step();
        self.factories.finish_step();
    }
}

fn apply_operation(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    operation: ProjectOperation,
    state: &mut OperationState,
) -> Result<Option<TrackId>, EditError> {
    let OperationState {
        created,
        touched,
        tracks,
        samples,
        factories,
        ..
    } = state;
    match operation {
        ProjectOperation::InsertRecordedSampler(request) => {
            audio_import::apply(candidate, base, batch, *request, state)?;
            Ok(None)
        }
        ProjectOperation::CommitNotes(commit) => {
            note_commit::apply(candidate, base, batch, commit, created, touched)?;
            Ok(None)
        }
        ProjectOperation::LocalGraph(edit) => {
            locals::edit(
                candidate,
                base,
                factories,
                batch,
                edit,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            Ok(None)
        }
        ProjectOperation::BindInstrument { track, instrument } => {
            locals::bind_track(
                candidate, base, factories, tracks, track, instrument, touched,
            )?;
            Ok(None)
        }
        ProjectOperation::Editor(edit) => {
            editing::editor(candidate, base, factories, batch, edit, created, touched)?;
            Ok(None)
        }
        ProjectOperation::Musical(edit) => {
            editing::musical(candidate, base, factories, edit, touched)?;
            Ok(None)
        }
        ProjectOperation::SetNodeConfiguration {
            graph,
            node,
            configuration,
        } => {
            let graph = locals::graph(base, factories, graph)?;
            let node = locals::node(base, factories, graph, node)?;
            editing::configuration(
                candidate,
                base,
                batch,
                graph,
                node,
                configuration,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            Ok(None)
        }
        ProjectOperation::Grid(edit) => {
            grids::apply(candidate, base, batch, edit, created, touched)?;
            Ok(None)
        }
        ProjectOperation::SetGridField { node, change } => {
            if super::parameter_fields::grid::GridSource::find(base.data(), node).is_none() {
                return Err(EditError::Missing(EntityIdentity::of(node)));
            }
            super::parameter_fields::grid::apply(candidate, node, &change)?;
            grids::references(candidate, node, base)?;
            touched.insert(EditedEntity::Node(node));
            Ok(None)
        }
        ProjectOperation::SetParameterField { node, change } => {
            if !super::parameter_fields::nodes(base).any(|(_, id, _)| id == node) {
                return Err(EditError::Missing(EntityIdentity::of(node)));
            }
            let target = candidate
                .parameter_module_mut(node)
                .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
            change.apply(target)?;
            touched.insert(EditedEntity::Node(node));
            Ok(None)
        }
        ProjectOperation::SetDeclaredScriptParameter {
            node,
            parameter,
            value,
        } => {
            let owner = super::parameter_fields::script_owner(base.data(), node)
                .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
            let module = candidate
                .parameter_module_mut(owner)
                .ok_or(EditError::Missing(EntityIdentity::of(owner)))?;
            module.for_each_script_mut(owner, &mut |id, script| {
                if id == node {
                    super::parameter_fields::change_script(script, parameter, value)?;
                }
                Ok::<(), EditError>(())
            })?;
            touched.insert(EditedEntity::Node(owner));
            Ok(None)
        }
        ProjectOperation::SetNodeDescription {
            graph,
            node,
            description,
        } => {
            let graph = locals::graph(base, factories, graph)?;
            let node = locals::node(base, factories, graph, node)?;
            let target = candidate
                .dsp_graphs_mut()
                .find(|g| g.id == graph)
                .and_then(|g| g.nodes.iter_mut().find(|n| n.id == node))
                .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
            target.description = description;
            touched.insert(EditedEntity::Node(node));
            Ok(None)
        }
        ProjectOperation::SetScriptValues {
            graph,
            node,
            values,
        } => {
            let graph = locals::graph(base, factories, graph)?;
            let node = locals::node(base, factories, graph, node)?;
            editing::script_values(candidate, graph, node, values, touched)?;
            Ok(None)
        }
        ProjectOperation::ResetSong(reset) => {
            replacement::reset_song(candidate, reset, touched);
            Ok(None)
        }
        ProjectOperation::ReplaceInstrumentPatch { instrument, draft } => {
            factories::replace_patch(
                candidate,
                base,
                batch,
                instrument,
                *draft,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            Ok(None)
        }
        ProjectOperation::CreateInstrument(draft) => {
            let track = factories::instrument(
                candidate,
                base,
                batch,
                *draft,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            let instrument = candidate.instruments.last().ok_or(EditError::Invalid(
                "instrument factory produced no instrument",
            ))?;
            factories.pending_instrument = Some(factories::InstrumentOutput::capture(instrument));
            Ok(track)
        }
        ProjectOperation::AddNode { graph, draft } => {
            let graph = locals::graph(base, factories, graph)?;
            let node = factories::add_node(
                candidate,
                base,
                batch,
                graph,
                draft,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            factories.pending_node = Some((graph, node));
            Ok(None)
        }
        ProjectOperation::CreatePattern(draft) => {
            factories.create_pattern(
                candidate,
                base,
                batch,
                draft,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            Ok(None)
        }
        ProjectOperation::AddNote { pattern, draft } => {
            let pattern = factories.pattern(base, pattern)?;
            factories::add_note(
                candidate,
                base,
                batch,
                pattern,
                draft,
                &mut factories::FactoryEffects {
                    created,
                    touched,
                    samples,
                },
            )?;
            Ok(None)
        }
        ProjectOperation::SetScriptSource {
            graph,
            node,
            source,
            reserve_names,
        } => {
            let graph = locals::graph(base, factories, graph)?;
            let node = locals::node(base, factories, graph, node)?;
            factories::script_source(candidate, graph, node, source, reserve_names, touched)?;
            Ok(None)
        }
        ProjectOperation::SetScriptBindings {
            graph,
            node,
            bindings,
        } => {
            let graph = locals::graph(base, factories, graph)?;
            let node = locals::node(base, factories, graph, node)?;
            factories::script_bindings(candidate, graph, node, bindings, touched)?;
            Ok(None)
        }
        ProjectOperation::ForkInstrument(_) => Err(EditError::Invalid(
            "instrument fork must be the sole atomic operation",
        )),
        ProjectOperation::ImportPcmSample(import) => {
            samples.import(candidate, batch, import, created, touched)?;
            Ok(None)
        }
        ProjectOperation::BindSamplerMap { graph, node, map } => {
            samples.bind(candidate, base, graph, node, map, touched)?;
            Ok(None)
        }
        ProjectOperation::SetNotePitch {
            pattern,
            note,
            pitch,
        } => {
            edits::note_pitch(candidate, base, pattern, note, pitch, touched)?;
            Ok(None)
        }
        ProjectOperation::Graph(edit) => {
            edits::graph(candidate, base, batch, edit, created, touched)?;
            Ok(None)
        }
        ProjectOperation::Track(edit) => {
            edits::track(candidate, base, edit, touched)?;
            Ok(None)
        }
        ProjectOperation::Routing(edit) => {
            edits::routing(candidate, base, edit, touched)?;
            Ok(None)
        }
        ProjectOperation::Instrument(edit) => {
            edits::instrument(candidate, base, edit, touched)?;
            Ok(None)
        }
        ProjectOperation::Automation(edit) => {
            edits::automation(candidate, base, batch, edit, tracks, created, touched)?;
            Ok(None)
        }
        ProjectOperation::Delete(edit) => {
            edits::delete(candidate, base, edit, touched)?;
            Ok(None)
        }
        ProjectOperation::CreateTrack(draft) => {
            edits::validate_track_draft(base, &draft)?;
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
            let original = base
                .dsp_graph(graph)
                .ok_or(EditError::Missing(EntityIdentity::of(graph)))?;
            if !original.nodes.iter().any(|n| n.id == node) {
                return Err(EditError::Missing(EntityIdentity::of(node)));
            }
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
        ProjectOperation::PlaceClip(mut draft) => {
            draft.source = match draft.source {
                ClipSource::LocalPattern {
                    pattern,
                    transpose,
                    gain,
                } => ClipSource::Pattern {
                    pattern: factories.pattern(base, PatternTarget::CreatedBy(pattern))?,
                    transpose,
                    gain,
                },
                ClipSource::Pattern {
                    pattern,
                    transpose,
                    gain,
                } => ClipSource::Pattern {
                    pattern: factories.pattern(base, PatternTarget::Existing(pattern))?,
                    transpose,
                    gain,
                },
                ClipSource::Automation(clip) => {
                    if !base.data().automation_clips.iter().any(|c| c.id == clip) {
                        return Err(EditError::Missing(EntityIdentity::of(clip)));
                    }
                    ClipSource::Automation(clip)
                }
            };
            for binding in &draft.node_bindings {
                if let Some(node) = binding.node
                    && !base.data().dsp_nodes().any(|n| n.id == node)
                {
                    return Err(EditError::Missing(EntityIdentity::of(node)));
                }
            }
            let track = match draft.track {
                TrackTarget::Existing(id) => {
                    if !base.data().tracks.iter().any(|track| track.id() == id) {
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
                ClipSource::LocalPattern { .. } => {
                    return Err(EditError::Invalid("unresolved local pattern dependency"));
                }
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

fn deletion_diagnostic(
    error: RevisionError,
    removed: &BTreeSet<EntityIdentity>,
) -> OperationDiagnostic {
    use crate::{document::DocumentError, sampling::SamplingError};
    let missing = match &error {
        RevisionError::Document(document) => match document.as_ref() {
            DocumentError::Reference {
                error: IdentityTableError::Missing(target),
                ..
            }
            | DocumentError::Sampling(SamplingError::Identity(IdentityTableError::Missing(
                target,
            ))) => Some(*target),
            DocumentError::Sampling(SamplingError::MissingSample(id)) => {
                Some(EntityIdentity::of(*id))
            }
            _ => None,
        },
        _ => None,
    };
    if let Some(target) = missing
        && removed.contains(&target)
    {
        return diagnostic(
            DiagnosticCode::ReferenceInUse,
            DiagnosticPath::Entity(target),
            format!("deletion leaves a retained reference: {error}"),
        );
    }
    revision_diagnostic(error)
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
        // Declaration identities and ownership are prepared by the service.
        // A failed declaration census is a preparation defect, not bad intent.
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
pub(super) mod tests;

fn asset_byte_length(assets: &crate::assets::CanonicalAssets) -> Option<RetainedAssetByteCount> {
    assets
        .iter()
        .try_fold(0_u64, |total, asset| {
            total.checked_add(asset.payload_bytes().ok()?.as_u64())
        })
        .map(RetainedAssetByteCount::new)
}

#[cfg(test)]
mod origin_tests;
