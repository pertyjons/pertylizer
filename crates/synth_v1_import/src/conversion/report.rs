//! Immutable conversion diagnostics, with no publication or native-save authority.
#[cfg(test)]
mod role_tests;
mod sampler_resource;
pub use sampler_resource::SamplerResourceEvidence;
mod sample_decode;
pub use sample_decode::{SampleDecodeEvidence, SampleMappings};
mod captured;
mod project;
pub(crate) use project::Stage as ProjectReportStage;
mod scripts;
mod sources;
mod target;
use super::{
    catalogue::Catalogue,
    source::{
        JsonIndex, JsonIndexLimits, JsonPointer, JsonPointerBytes, JsonValueCount, SourceCapture,
        SourceCoordinate, SourceDocument, SourceMemberKind, SourceMemberName,
    },
};
pub use captured::{CapturedEvidence, CapturedSourceScope};
pub(crate) use captured::{Origin as CapturedOrigin, Stage as CapturedStage};
use serde::Serialize;
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    io::{self, Write},
    sync::Arc,
};
use synth_project_v2::{
    document::ProjectDocument,
    identity::{EntityKind, GraphId, NodeId, PersistentId, ProjectNamespace, SampleId},
    identity_table::EntityIdentity,
    scripts::{ScriptDefinition, ScriptParameterId},
};
pub(crate) use target::NativeReportTarget;
use target::TargetDigest;

macro_rules! quantity {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy)]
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
quantity!(ReportBytes);
quantity!(ReportEntries);
#[derive(Debug, Clone, Copy)]
pub struct ReportLimits {
    pub entries: ReportEntries,
    pub encoded_bytes: ReportBytes,
    pub native_capture_bytes: ReportBytes,
    pub native_index_values: JsonValueCount,
    pub native_index_pointer_bytes: JsonPointerBytes,
}
macro_rules! identifier {
    ($name:ident) => {
        #[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
        #[serde(transparent)]
        #[must_use]
        pub struct $name(String);
        impl $name {
            pub fn new(value: String) -> Result<Self, ReportError> {
                if value.is_empty()
                    || value.len() > 128
                    || !value
                        .bytes()
                        .all(|b| b.is_ascii_alphanumeric() || b == b'_')
                {
                    return Err(ReportError::Identifier);
                }
                Ok(Self(value))
            }
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    };
}
identifier!(PolicyId);
identifier!(CapabilityId);
/// Diagnostic numerical intermediates cannot silently serialize infinity as null.
#[derive(Debug, Clone, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DiagnosticNumberWire {
    Finite { bits: u32, decimal: String },
    PositiveInfinity,
    NegativeInfinity,
    NotANumber { bits: u32 },
}
#[derive(Debug, Clone, Serialize)]
#[serde(transparent)]
#[must_use]
pub struct DiagnosticNumber(DiagnosticNumberWire);
impl DiagnosticNumber {
    pub fn from_binary32(value: f32) -> Self {
        let wire = if value.is_nan() {
            DiagnosticNumberWire::NotANumber {
                bits: value.to_bits(),
            }
        } else if value == f32::INFINITY {
            DiagnosticNumberWire::PositiveInfinity
        } else if value == f32::NEG_INFINITY {
            DiagnosticNumberWire::NegativeInfinity
        } else {
            DiagnosticNumberWire::Finite {
                bits: value.to_bits(),
                decimal: value.to_string(),
            }
        };
        Self(wire)
    }
}
/// An interpretation step, separate from the final native field's encoded value.
#[derive(Debug, Clone, Serialize)]
pub struct NumericEvidence {
    pub before: DiagnosticNumber,
    pub after: DiagnosticNumber,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Normalization {
    SourceRepair,
    SourceNumeric,
    SourceType,
    SourceSetter,
    SourceDefault,
    NativeDefault,
    NativeAbsence,
}
#[derive(Debug, Clone, Copy, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Omission {
    SourceIgnored,
    SourceShadowed,
    UnknownField,
    UnsupportedKind,
    InvalidValue,
    InvalidIdentity,
    InvalidTopology,
    MissingAsset,
    InvalidAsset,
    DependentOmission,
}
/// A field below the external NodeDefinition tag, distinct from source coordinates.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct NativeFieldPath(JsonPointer);
impl NativeFieldPath {
    pub fn parse(text: String) -> Result<Self, ReportError> {
        let pointer = JsonPointer::parse(text).map_err(|_| ReportError::Field)?;
        if pointer
            .as_str()
            .bytes()
            .filter(|byte| *byte == b'/')
            .count()
            < 2
        {
            return Err(ReportError::Field);
        }
        Ok(Self(pointer))
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
/// A structural field coordinate in the witnessed complete native snapshot.
/// This is not an entity identity; producers also report stable entity mappings.
#[derive(Debug, Clone)]
#[must_use]
pub struct SnapshotFieldPath(JsonPointer);
impl SnapshotFieldPath {
    pub fn parse(text: String) -> Result<Self, ReportError> {
        let pointer = JsonPointer::parse(text).map_err(|_| ReportError::Field)?;
        if pointer.as_str().is_empty() {
            return Err(ReportError::Field);
        }
        Ok(Self(pointer))
    }
    pub fn as_str(&self) -> &str {
        self.0.as_str()
    }
}
/// A typed candidate destination. A node field pointer is relative to its definition.
#[derive(Debug, Clone)]
pub enum ReportDestination {
    ScriptParameter {
        node: NodeId,
        parameter: ScriptParameterId,
    },
    Entity(EntityIdentity),
    SnapshotField {
        field: SnapshotFieldPath,
    },
    NodeField {
        graph: GraphId,
        node: NodeId,
        field: NativeFieldPath,
    },
}
impl ReportDestination {
    pub fn entity<I: PersistentId>(id: I) -> Self {
        Self::Entity(EntityIdentity::of(id))
    }
}
/// A capability owner in the witnessed candidate, including document-wide behavior.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ReportOwner {
    Document,
    Entity(EntityIdentity),
}
impl ReportOwner {
    pub fn entity<I: PersistentId>(id: I) -> Self {
        Self::Entity(EntityIdentity::of(id))
    }
}
#[derive(Debug, Clone)]
pub enum ReportAction {
    Captured {
        evidence: CapturedEvidence,
    },
    SamplerResource {
        evidence: SamplerResourceEvidence,
    },
    DecodedSample {
        sample: SampleId,
        evidence: SampleDecodeEvidence,
    },
    ValueChange {
        destination: ReportDestination,
        reason: ValueChangeReason,
        policy: PolicyId,
        before: Option<NativeValueEvidence>,
        after: NativeValueEvidence,
    },
    Exact {
        destination: ReportDestination,
    },
    Normalized {
        destination: ReportDestination,
        reason: Normalization,
        policy: PolicyId,
        evidence: Option<NumericEvidence>,
    },
    Omitted {
        reason: Omission,
    },
    Unqualified {
        owner: ReportOwner,
        capability: CapabilityId,
    },
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ValueChangeReason {
    NativeDefault,
    SourceKeyOrder,
}
/// Validated JSON text for an observed intermediate native value. It is stored
/// as text so evidence never reinterprets numbers through a JSON Value buffer.
#[derive(Debug, Clone)]
#[must_use]
pub struct NativeValueEvidence(String);
impl NativeValueEvidence {
    pub fn json(&self) -> &str {
        &self.0
    }
}
#[derive(Debug, Clone, Copy)]
enum ReportVersion {
    V1,
    V2,
    V3,
    V4,
    V5,
}
impl ReportVersion {
    const fn number(self) -> u32 {
        match self {
            Self::V1 => 1,
            Self::V2 => 2,
            Self::V3 => 3,
            Self::V4 => 4,
            Self::V5 => 5,
        }
    }
}
#[derive(Debug, thiserror::Error)]
pub enum ReportError {
    #[error("captured conversion is missing a required trace or source disposition")]
    Coverage,
    #[error("project conversion has no source disposition for {member:?} at {pointer:?}")]
    ProjectCoverage {
        member: SourceMemberName,
        pointer: JsonPointer,
    },
    #[error("this conversion step requires a project result, not a standalone package")]
    ProjectTargetRequired,
    #[error("standalone source kind, package kind or source-project context does not match")]
    StandaloneTarget,
    #[error("standalone sample evidence requires an actual standalone resource capture")]
    StandaloneCaptureRequired,
    #[error("project conversion diagnostics require a project source, not standalone content")]
    ProjectSourceRequired,
    #[error("this diagnostic action is unavailable in the selected conversion report version")]
    Version,
    #[error("invalid report policy or capability identifier")]
    Identifier,
    #[error("conversion report exceeds a trusted byte or entry budget")]
    Budget,
    #[error("conversion report preparation previously failed")]
    Failed,
    #[error("source location is absent and is not an object-member default")]
    Source,
    #[error("native report destination does not resolve in this candidate")]
    Destination,
    #[error("normalization requires a concrete native field destination")]
    Field,
    #[error("invalid native candidate census: {0}")]
    Document(#[from] synth_project_v2::document::DocumentError),
    #[error("candidate digest computation failed: {0}")]
    Digest(#[from] synth_project_v2::format::FormatError),
    #[error("report belongs to another candidate snapshot")]
    CandidateMismatch,
    #[error("native JSON indexing failed: {0}")]
    Index(#[source] super::source::SourceError),
    #[error("native parameter report capture failed: {0}")]
    NativeField(#[from] super::native_values::NativeValueError),
    #[error("report JSON encoding failed: {0}")]
    Json(#[from] serde_json::Error),
}
#[derive(Debug)]
struct Row {
    ownership: project::Ownership,
    scope: Option<CapturedSourceScope>,
    origin: Option<CapturedOrigin>,
    coordinate: Option<SourceCoordinate>,
    path: JsonPointer,
    action: ReportAction,
    native_json: Option<String>,
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Presence<'a> {
    CapturedDocument { bytes: usize, sha256: String },
    MissingMember,
    Blob { bytes: usize, sha256: String },
    Missing,
    Present { json: &'a str },
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum ActionWire<'a> {
    StandaloneSamplerReference {
        #[serde(flatten)]
        observation: captured::ReferenceWire,
    },
    ResourceNotSelected {
        source_sample: synth_core::SampleId,
        resource_kind: &'static str,
        policy: &'static str,
    },
    ExportProjectExcluded {
        policy: &'static str,
    },
    EmptySourceContainer {
        policy: &'static str,
    },
    SamplerResource {
        #[serde(flatten)]
        observation: sampler_resource::SamplerResourceWire,
    },
    DecodedSample {
        sample: SampleId,
        source_sample: synth_core::SampleId,
        policy: &'static str,
    },
    ValueChange {
        destination: DestinationWire<'a>,
        reason: ValueChangeReason,
        policy: &'a PolicyId,
        before_json: Option<&'a str>,
        after_json: &'a str,
    },
    Exact {
        destination: DestinationWire<'a>,
    },
    Normalized {
        destination: DestinationWire<'a>,
        reason: Normalization,
        policy: &'a PolicyId,
        evidence: &'a Option<NumericEvidence>,
    },
    Omitted {
        reason: Omission,
    },
    Unqualified {
        owner: OwnerWire,
        capability: &'a CapabilityId,
    },
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum DestinationWire<'a> {
    ScriptParameter {
        node: NodeId,
        parameter: ScriptParameterId,
    },
    SnapshotField {
        field: &'a str,
    },
    Entity {
        entity_kind: &'static str,
        id: synth_project_v2::identity::EntityOrdinal,
    },
    NodeField {
        graph: GraphId,
        node: NodeId,
        field: &'a str,
    },
}
#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum OwnerWire {
    Document,
    Entity {
        entity_kind: &'static str,
        id: synth_project_v2::identity::EntityOrdinal,
    },
}
fn owner_wire(owner: ReportOwner) -> OwnerWire {
    match owner {
        ReportOwner::Document => OwnerWire::Document,
        ReportOwner::Entity(id) => OwnerWire::Entity {
            entity_kind: kind_name(id.kind()),
            id: id.ordinal(),
        },
    }
}
fn entity_wire(identity: EntityIdentity) -> DestinationWire<'static> {
    DestinationWire::Entity {
        entity_kind: kind_name(identity.kind()),
        id: identity.ordinal(),
    }
}
fn destination_wire(destination: &ReportDestination) -> DestinationWire<'_> {
    match destination {
        ReportDestination::ScriptParameter { node, parameter } => {
            DestinationWire::ScriptParameter {
                node: *node,
                parameter: *parameter,
            }
        }
        ReportDestination::Entity(id) => entity_wire(*id),
        ReportDestination::SnapshotField { field } => DestinationWire::SnapshotField {
            field: field.as_str(),
        },
        ReportDestination::NodeField { graph, node, field } => DestinationWire::NodeField {
            graph: *graph,
            node: *node,
            field: field.as_str(),
        },
    }
}
fn kind_name(kind: EntityKind) -> &'static str {
    match kind {
        EntityKind::ScriptState => "script_state",
        EntityKind::Patch => "patch",
        EntityKind::Instrument => "instrument",
        EntityKind::Node => "node",
        EntityKind::Edge => "edge",
        EntityKind::Track => "track",
        EntityKind::Placement => "placement",
        EntityKind::Pattern => "pattern",
        EntityKind::Clip => "clip",
        EntityKind::AutomationLane => "automation_lane",
        EntityKind::Channel => "channel",
        EntityKind::Bus => "bus",
        EntityKind::Sample => "sample",
        EntityKind::SampleMap => "sample_map",
        EntityKind::SampleZone => "sample_zone",
        EntityKind::Graph => "graph",
        EntityKind::Mapping => "mapping",
        EntityKind::KeyboardMapping => "keyboard_mapping",
        EntityKind::EditorLayout => "editor_layout",
        EntityKind::Group => "group",
        EntityKind::Tuning => "tuning",
        EntityKind::Section => "section",
        EntityKind::Note => "note",
        EntityKind::NodeBindingSlot => "node_binding_slot",
    }
}
/// Borrowed immutable row, always bound to its report's original source.
#[derive(Clone, Copy)]
pub struct ReportEntry<'a> {
    row: &'a Row,
    source: &'a SourceDocument,
}
impl ReportEntry<'_> {
    pub const fn source_scope(&self) -> Option<CapturedSourceScope> {
        self.row.scope
    }
    pub fn path(&self) -> &JsonPointer {
        &self.row.path
    }
    pub fn original(&self) -> Option<&str> {
        if let Some(coordinate) = &self.row.coordinate {
            coordinate
                .capture()
                .member(coordinate.member())
                .and_then(|member| member.value(coordinate.pointer()))
        } else {
            self.source.value(&self.row.path)
        }
    }
    pub fn source_document(&self) -> Option<&str> {
        self.row
            .coordinate
            .as_ref()
            .map(|coordinate| coordinate.member().as_str())
    }
    pub fn action(&self) -> &ReportAction {
        &self.row.action
    }
    pub fn native_json(&self) -> Option<&str> {
        self.row.native_json.as_deref()
    }
}
impl Serialize for ReportEntry<'_> {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        #[derive(Serialize)]
        struct Wire<'a> {
            #[serde(skip_serializing_if = "Option::is_none")]
            source_scope: Option<CapturedSourceScope>,
            #[serde(skip_serializing_if = "Option::is_none")]
            source_document: Option<&'a str>,
            source_path: &'a str,
            source: Presence<'a>,
            action: ActionWire<'a>,
            native_json: Option<&'a str>,
        }
        let action = match &self.row.action {
            ReportAction::Captured { evidence } => evidence.wire(),
            ReportAction::SamplerResource { evidence } => ActionWire::SamplerResource {
                observation: evidence.wire(),
            },
            ReportAction::DecodedSample { sample, evidence } => ActionWire::DecodedSample {
                sample: *sample,
                source_sample: evidence.source_sample(),
                policy: sample_decode::POLICY,
            },
            ReportAction::ValueChange {
                destination,
                reason,
                policy,
                before,
                after,
            } => ActionWire::ValueChange {
                destination: destination_wire(destination),
                reason: *reason,
                policy,
                before_json: before.as_ref().map(NativeValueEvidence::json),
                after_json: after.json(),
            },
            ReportAction::Exact { destination } => ActionWire::Exact {
                destination: destination_wire(destination),
            },
            ReportAction::Normalized {
                destination,
                reason,
                policy,
                evidence,
            } => ActionWire::Normalized {
                destination: destination_wire(destination),
                reason: *reason,
                policy,
                evidence,
            },
            ReportAction::Omitted { reason } => ActionWire::Omitted { reason: *reason },
            ReportAction::Unqualified { owner, capability } => ActionWire::Unqualified {
                owner: owner_wire(*owner),
                capability,
            },
        };
        let source = match self
            .row
            .coordinate
            .as_ref()
            .and_then(|coordinate| coordinate.capture().member(coordinate.member()))
        {
            Some(member) if matches!(&self.row.action, ReportAction::Captured { evidence } if evidence.document_presence()) => {
                Presence::CapturedDocument {
                    bytes: member.bytes().len(),
                    sha256: member.digest().hex(),
                }
            }
            Some(member) if member.kind() != SourceMemberKind::Json => Presence::Blob {
                bytes: member.bytes().len(),
                sha256: member.digest().hex(),
            },
            _ if self.row.coordinate.as_ref().is_some_and(|coordinate| {
                coordinate.capture().member(coordinate.member()).is_none()
            }) =>
            {
                Presence::MissingMember
            }
            _ => match self.original() {
                Some(json) => Presence::Present { json },
                None => Presence::Missing,
            },
        };
        Wire {
            source_scope: self.row.scope,
            source_document: self.source_document(),
            source_path: self.row.path.as_str(),
            source,
            action,
            native_json: self.native_json(),
        }
        .serialize(serializer)
    }
}
#[derive(Serialize)]
struct Header {
    format: &'static str,
    version: u32,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_version: Option<&'static str>,
    source_sha256: String,
    catalogue_revision: String,
    native_namespace: ProjectNamespace,
    native_semantic_digest: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    module_profile: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    native_kind: Option<&'static str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_members: Option<sources::SourceMembers>,
    #[serde(skip_serializing_if = "Option::is_none")]
    source_captures: Option<captured::Inventories>,
}
#[derive(Serialize)]
struct File<'a> {
    header: &'a Header,
    entries: Vec<ReportEntry<'a>>,
}
/// The report retains raw source and copied field diagnostics, never the native snapshot.
#[must_use]
pub struct ConversionReport {
    standalone_capture: Option<Arc<super::source::StandaloneSamplerCapture>>,
    capture: Option<Arc<SourceCapture>>,
    source: Arc<SourceDocument>,
    rows: Vec<Row>,
    encoded: String,
    candidate_digest: TargetDigest,
}
impl ConversionReport {
    pub fn standalone_capture(&self) -> Option<&Arc<super::source::StandaloneSamplerCapture>> {
        self.standalone_capture.as_ref()
    }
    pub fn capture(&self) -> Option<&Arc<SourceCapture>> {
        self.capture.as_ref()
    }
    pub fn source(&self) -> &SourceDocument {
        &self.source
    }
    pub fn entries(&self) -> impl Iterator<Item = ReportEntry<'_>> {
        self.rows.iter().map(|row| ReportEntry {
            row,
            source: &self.source,
        })
    }
    /// The producer must verify this witness when pairing the report with publication.
    /// Later document edits do not invalidate this historical report's own data.
    pub fn verify_candidate(&self, native: &ProjectDocument) -> Result<(), ReportError> {
        if TargetDigest::Project(synth_project_v2::format::SemanticProjectDigest::of(native)?)
            != self.candidate_digest
        {
            return Err(ReportError::CandidateMismatch);
        }
        Ok(())
    }
    /// Verify pairing with the actual historical package, without project authority.
    pub fn verify_package(
        &self,
        native: &synth_project_v2::format::package::ValidatedPackage,
    ) -> Result<(), ReportError> {
        if TargetDigest::Package(native.semantic_digest()?) != self.candidate_digest {
            return Err(ReportError::CandidateMismatch);
        }
        Ok(())
    }
    /// Explicit export bytes. Native project serialization has no link to this data.
    pub fn export_json(&self) -> &str {
        &self.encoded
    }
}
/// This builder cannot complete after a failed record. Producer completeness is separate.
pub struct ReportBuilder<'a> {
    project: Option<project::State>,
    captured: Option<captured::State>,
    captured_origin: Option<CapturedOrigin>,
    decoded_samples: sample_decode::DecodeState,
    capture: Option<Arc<SourceCapture>>,
    scripts: BTreeMap<NodeId, &'a ScriptDefinition>,
    captured_scripts: BTreeMap<(NodeId, ScriptParameterId), String>,
    capability_sources: BTreeMap<sources::CapabilitySource, SourceCoordinate>,
    standalone_capability_paths: BTreeMap<sources::CapabilitySource, JsonPointer>,
    source: Arc<SourceDocument>,
    native: NativeReportTarget<'a>,
    profile: ReportVersion,
    snapshot_json: Option<JsonIndex>,
    snapshot_script_states: Vec<JsonPointer>,
    nodes: BTreeMap<(GraphId, NodeId), &'a synth_project_v2::graph::NodeDefinition>,
    identities: BTreeSet<EntityIdentity>,
    candidate_digest: TargetDigest,
    captured_nodes: BTreeMap<(GraphId, NodeId), JsonIndex>,
    captured_bytes: usize,
    indexed_values: usize,
    indexed_pointer_bytes: usize,
    limits: ReportLimits,
    header: Header,
    rows: Vec<Row>,
    encoded_bytes: usize,
    failed: bool,
    unqualified: BTreeSet<(ReportOwner, CapabilityId)>,
}
impl<'a> ReportBuilder<'a> {
    pub(crate) fn new_complete_project(
        capture: Arc<SourceCapture>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        let mut report = Self::new_v5(Arc::clone(&capture), native, catalogue, limits)?;
        report.project = Some(project::State::new(capture));
        Ok(report)
    }
    pub(crate) const fn is_complete_project(&self) -> bool {
        self.project.is_some()
    }
    pub(crate) fn complete_project_stage(
        &mut self,
        stage: ProjectReportStage,
    ) -> Result<(), ReportError> {
        let result = self
            .project
            .as_mut()
            .ok_or(ReportError::ProjectSourceRequired)?
            .mark(stage);
        result.map_err(|error| self.reject(error))
    }

    pub(crate) fn new_captured_standalone(
        pair: Arc<super::source::StandaloneSamplerCapture>,
        native: &'a synth_project_v2::format::package::ValidatedPackage,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        let mut report = Self::new_standalone(
            Arc::clone(pair.source().primary()),
            native,
            catalogue,
            limits,
        )?;
        report.header.version = 2;
        report.header.source_captures = Some(captured::Inventories(Arc::clone(&pair)));
        report.captured = Some(captured::State::new(pair));
        report.encoded_bytes = measure(
            &File {
                header: &report.header,
                entries: Vec::new(),
            },
            limits.encoded_bytes.get(),
        )?;
        Ok(report)
    }
    pub(crate) fn binds_captured(
        &self,
        pair: &Arc<super::source::StandaloneSamplerCapture>,
    ) -> bool {
        self.captured
            .as_ref()
            .is_some_and(|state| Arc::ptr_eq(&state.pair, pair))
    }
    pub(crate) fn captured_pair(&self) -> Option<&Arc<super::source::StandaloneSamplerCapture>> {
        self.captured.as_ref().map(|state| &state.pair)
    }
    pub(crate) fn with_captured_origin<T>(
        &mut self,
        origin: CapturedOrigin,
        emit: impl FnOnce(&mut Self) -> Result<T, ReportError>,
    ) -> Result<T, ReportError> {
        let previous = self.captured_origin;
        if self.captured.is_some() || self.project.is_some() {
            self.captured_origin = Some(origin);
        }
        let result = emit(self);
        self.captured_origin = previous;
        result.map_err(|error| self.reject(error))
    }
    pub(crate) fn complete_captured_stage(
        &mut self,
        stage: CapturedStage,
    ) -> Result<(), ReportError> {
        let state = self
            .captured
            .as_mut()
            .ok_or(ReportError::StandaloneCaptureRequired)?;
        state.mark(stage).map_err(|error| self.reject(error))
    }
    pub(crate) fn record_captured(
        &mut self,
        evidence: CapturedEvidence,
    ) -> Result<(), ReportError> {
        self.record_at(
            evidence.coordinate().clone(),
            ReportAction::Captured { evidence },
        )
    }
    /// Immutable interpreters emit actual indexed leaf dispositions, never a
    /// subtree-completeness grant. Generic record/record_at do not expand rows.
    pub(crate) fn record_interpreted(
        &mut self,
        path: JsonPointer,
        action: ReportAction,
    ) -> Result<(), ReportError> {
        if self.project.is_some() {
            let capture = self.capture.as_ref().ok_or(ReportError::Source)?;
            let coordinate = capture
                .coordinate(&capture.primary_member_name(), path)
                .map_err(|_| self.reject(ReportError::Source))?;
            return self.record_at_interpreted(coordinate, action);
        }
        if let Some(pair) = self.captured_pair() {
            let coordinate = pair
                .source()
                .coordinate(&pair.source().primary_member_name(), path)
                .map_err(|_| self.reject(ReportError::Source))?;
            self.record_at_interpreted(coordinate, action)
        } else {
            self.record(path, action)
        }
    }
    pub(crate) fn record_at_interpreted(
        &mut self,
        coordinate: SourceCoordinate,
        action: ReportAction,
    ) -> Result<(), ReportError> {
        let omitted = match &action {
            ReportAction::Omitted { reason } => Some(*reason),
            _ => None,
        };
        let project_owned = self.project.is_some()
            && !matches!(
                self.captured_origin,
                Some(CapturedOrigin::Creation | CapturedOrigin::LibraryAnchor)
            );
        if project_owned
            && omitted.is_some()
            && coordinate.member() == &coordinate.capture().primary_member_name()
            && coordinate.pointer().as_str().is_empty()
        {
            return Err(self.reject(ReportError::Coverage));
        }
        let ownership = if project_owned {
            project::Ownership::Interpreted
        } else {
            project::Ownership::Unproven
        };
        self.record_at_owned(coordinate.clone(), action, ownership)?;
        if self.captured.is_some()
            && let Some(reason) = omitted
        {
            let prefix = format!("{}/", coordinate.pointer().as_str());
            let member = coordinate
                .capture()
                .member(coordinate.member())
                .ok_or_else(|| self.reject(ReportError::Source))?;
            for path in member.json_leaf_descendants(&prefix) {
                let leaf = coordinate
                    .capture()
                    .coordinate(coordinate.member(), path.clone())
                    .map_err(|_| self.reject(ReportError::Source))?;
                let reason = if project_owned {
                    Omission::DependentOmission
                } else {
                    reason
                };
                self.record_at_owned(leaf, ReportAction::Omitted { reason }, ownership)?;
            }
        }
        Ok(())
    }
    /// An explicit whole-value omission, distinct from an execution-only row.
    /// Project interpreters must retain this decision in their immutable traces.
    pub(crate) fn omit_interpreted_value(
        &mut self,
        path: JsonPointer,
        reason: Omission,
    ) -> Result<(), ReportError> {
        if self.project.is_none() {
            return self.record_interpreted(path, ReportAction::Omitted { reason });
        }
        let capture = self.capture.as_ref().ok_or(ReportError::Source)?;
        let coordinate = capture
            .coordinate(&capture.primary_member_name(), path)
            .map_err(|_| self.reject(ReportError::Source))?;
        self.omit_at_interpreted_value(coordinate, reason)
    }
    pub(crate) fn omit_at_interpreted_value(
        &mut self,
        coordinate: SourceCoordinate,
        reason: Omission,
    ) -> Result<(), ReportError> {
        self.record_at_interpreted(coordinate.clone(), ReportAction::Omitted { reason })?;
        if self.project.is_some() {
            let prefix = format!("{}/", coordinate.pointer().as_str());
            let member = coordinate
                .capture()
                .member(coordinate.member())
                .ok_or_else(|| self.reject(ReportError::Source))?;
            for pointer in member.json_leaf_descendants(&prefix) {
                let leaf = coordinate
                    .capture()
                    .coordinate(coordinate.member(), pointer.clone())
                    .map_err(|_| self.reject(ReportError::Source))?;
                self.record_at_interpreted(
                    leaf,
                    ReportAction::Omitted {
                        reason: Omission::DependentOmission,
                    },
                )?;
            }
        }
        Ok(())
    }
    /// Called only from an immutable interpreter's recorded whole-value repair.
    pub(crate) fn rejected_compound(
        &mut self,
        path: &JsonPointer,
        field: &str,
    ) -> Result<(), ReportError> {
        // The tags interpreter already records each rejected array element.
        // A whole-array NativeDefault only says that none survived.
        if field == "/tags"
            && self
                .source
                .value(path)
                .is_some_and(|raw| raw.starts_with('['))
        {
            return Ok(());
        }
        if self.captured.is_some()
            && self
                .source
                .value(path)
                .is_some_and(|raw| raw.starts_with(['{', '[']) || field == "/tags")
        {
            self.record_interpreted(
                path.clone(),
                ReportAction::Omitted {
                    reason: Omission::InvalidValue,
                },
            )?;
        }
        Ok(())
    }
    pub(crate) const fn version(&self) -> u32 {
        self.profile.number()
    }
    pub(crate) fn candidate(&self) -> Result<&ProjectDocument, ReportError> {
        self.native.project()
    }
    pub(crate) fn candidate_digest(
        &self,
    ) -> Result<synth_project_v2::format::SemanticProjectDigest, ReportError> {
        self.candidate_digest.project()
    }
    pub(crate) const fn target(&self) -> NativeReportTarget<'a> {
        self.native
    }
    /// An omitted node reserves its ordinal across every entity kind.
    pub(crate) fn contains_node_allocation(&self, node: NodeId) -> bool {
        self.identities
            .iter()
            .any(|identity| identity.ordinal() == node.ordinal())
    }
    /// Validate an intermediate JSON value without reinterpreting its numeric lexeme.
    /// Any failure poisons a version 3 builder; older profiles retain their policy.
    pub fn value_evidence(&mut self, text: &str) -> Result<NativeValueEvidence, ReportError> {
        let result = (|| {
            if self.failed && self.version() >= 3 {
                return Err(ReportError::Failed);
            }
            if text.len() > self.limits.encoded_bytes.get() {
                return Err(ReportError::Budget);
            }
            let value: &serde_json::value::RawValue = serde_json::from_str(text)?;
            Ok(NativeValueEvidence(value.get().to_owned()))
        })();
        if result.is_err() && self.version() >= 3 {
            self.failed = true;
        }
        result
    }
    pub(crate) fn binds_catalogue(&self, revision: &str) -> bool {
        self.header.catalogue_revision == revision
    }
    pub(crate) fn binds_source(&self, source: &Arc<SourceDocument>) -> bool {
        Arc::ptr_eq(&self.source, source)
    }
    pub(crate) fn binds_node(
        &self,
        graph: GraphId,
        node: NodeId,
        definition: &synth_project_v2::graph::NodeDefinition,
    ) -> bool {
        self.native.dsp_graph(graph).is_some()
            && self
                .nodes
                .get(&(graph, node))
                .is_some_and(|actual| *actual == definition)
    }
    pub(crate) fn binds_mod_grid_node(
        &self,
        graph: GraphId,
        node: NodeId,
        definition: &synth_project_v2::graph::NodeDefinition,
    ) -> bool {
        self.native.project().is_ok_and(|project| {
            project
                .data()
                .mod_grids
                .iter()
                .any(|grid| grid.data().id == graph)
        }) && self
            .nodes
            .get(&(graph, node))
            .is_some_and(|actual| *actual == definition)
    }
    pub(crate) fn reject(&mut self, error: ReportError) -> ReportError {
        self.failed = true;
        error
    }
    pub(crate) fn binds_script_child(
        &self,
        graph: GraphId,
        parent: NodeId,
        position: synth_project_v2::mod_matrix::ModMatrixPosition,
        node: NodeId,
        expected: &synth_project_v2::graph::NodeDefinition,
    ) -> bool {
        if self.native.dsp_graph(graph).is_none() {
            return false;
        }
        let Some(synth_project_v2::graph::NodeDefinition::ModMatrix(matrix)) =
            self.nodes.get(&(graph, parent)).copied()
        else {
            return false;
        };
        let synth_project_v2::graph::NodeDefinition::Script(expected) = expected else {
            return false;
        };
        matrix
            .slots()
            .iter()
            .find(|slot| slot.position == position)
            .and_then(|slot| slot.script.as_ref())
            .is_some_and(|script| script.id() == node && script.definition() == expected)
    }
    pub fn new(
        source: Arc<SourceDocument>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        Self::with_version(source, native, catalogue, limits, ReportVersion::V1, None)
    }
    /// Diagnostics over an actual validated source-less package. This creates no
    /// project, source context, file receipt or publication authority. Plain
    /// sources cannot certify decoded samples or intended resource bindings.
    pub fn new_standalone(
        source: Arc<SourceDocument>,
        native: &'a synth_project_v2::format::package::ValidatedPackage,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        let super::source::ConversionSourceKind::Standalone(kind) = source.kind() else {
            return Err(ReportError::StandaloneTarget);
        };
        let target = NativeReportTarget::Package(native);
        if !target.matches_source(kind) {
            return Err(ReportError::StandaloneTarget);
        }
        Self::with_target(source, target, catalogue, limits, ReportVersion::V5, None)
    }
    /// Select the additional format with explicit intermediate native values.
    /// The existing `new` constructor continues to write report version 1.
    pub fn new_v2(
        source: Arc<SourceDocument>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        Self::with_version(source, native, catalogue, limits, ReportVersion::V2, None)
    }
    /// Select the additional multi-member, logical Script diagnostic format.
    pub fn new_v3(
        capture: Arc<SourceCapture>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        Self::with_version(
            capture.primary().clone(),
            native,
            catalogue,
            limits,
            ReportVersion::V3,
            Some(capture),
        )
    }
    /// Select explicit best-effort metadata repair/ignored/shadowed diagnostics.
    pub fn new_v4(
        capture: Arc<SourceCapture>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        Self::with_version(
            capture.primary().clone(),
            native,
            catalogue,
            limits,
            ReportVersion::V4,
            Some(capture),
        )
    }
    /// Select typed Sampler intended-resource observations without changing V1-V4.
    pub fn new_v5(
        capture: Arc<SourceCapture>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
    ) -> Result<Self, ReportError> {
        Self::with_version(
            capture.primary().clone(),
            native,
            catalogue,
            limits,
            ReportVersion::V5,
            Some(capture),
        )
    }
    pub fn record_sampler_resource(
        &mut self,
        evidence: SamplerResourceEvidence,
    ) -> Result<(), ReportError> {
        if self.failed {
            return Err(ReportError::Failed);
        }
        if matches!(self.native, NativeReportTarget::Package(_)) {
            return Err(self.reject(ReportError::StandaloneCaptureRequired));
        }
        self.record_at_interpreted(
            evidence.coordinate().clone(),
            ReportAction::SamplerResource { evidence },
        )
    }
    fn with_version(
        source: Arc<SourceDocument>,
        native: &'a ProjectDocument,
        catalogue: &Catalogue,
        limits: ReportLimits,
        version: ReportVersion,
        capture: Option<Arc<SourceCapture>>,
    ) -> Result<Self, ReportError> {
        if source.kind() != super::source::ConversionSourceKind::Project {
            return Err(ReportError::ProjectSourceRequired);
        }
        Self::with_target(
            source,
            NativeReportTarget::Project(native),
            catalogue,
            limits,
            version,
            capture,
        )
    }
    fn with_target(
        source: Arc<SourceDocument>,
        native: NativeReportTarget<'a>,
        catalogue: &Catalogue,
        limits: ReportLimits,
        version: ReportVersion,
        capture: Option<Arc<SourceCapture>>,
    ) -> Result<Self, ReportError> {
        let identities = native.identities()?;
        let nodes = native.nodes();
        let candidate_digest = native.digest()?;
        let native_semantic_digest = candidate_digest.hex();
        let standalone = matches!(native, NativeReportTarget::Package(_));
        let source_sha256 = Sha256::digest(source.text().as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        let header = Header {
            format: if standalone {
                "pertylizer.v1_standalone_conversion_report"
            } else {
                "pertylizer.v1_conversion_report"
            },
            version: if standalone { 1 } else { version.number() },
            source_version: (!standalone).then_some(match source.version() {
                synth_project_v2::format::LegacyProjectVersion::V1_0 => "1.0",
                synth_project_v2::format::LegacyProjectVersion::V1_1 => "1.1",
            }),
            source_kind: match source.kind() {
                super::source::ConversionSourceKind::Project => None,
                super::source::ConversionSourceKind::Standalone(
                    super::source::StandaloneSourceKind::Patch,
                ) => Some("patch"),
                super::source::ConversionSourceKind::Standalone(
                    super::source::StandaloneSourceKind::GroupTemplate,
                ) => Some("group_template"),
            },
            module_profile: standalone.then_some("current_v1"),
            native_kind: native.package_kind(),
            source_sha256,
            catalogue_revision: catalogue.source_revision().to_owned(),
            native_namespace: native.namespace(),
            native_semantic_digest,
            source_members: capture
                .as_ref()
                .map(|capture| sources::SourceMembers(capture.clone())),
            source_captures: None,
        };
        let encoded_bytes = measure(
            &File {
                header: &header,
                entries: Vec::new(),
            },
            limits.encoded_bytes.get(),
        )?;
        Ok(Self {
            project: None,
            captured: None,
            captured_origin: None,
            decoded_samples: sample_decode::DecodeState::default(),
            scripts: if standalone {
                scripts::census_definitions(
                    nodes
                        .iter()
                        .map(|((_, node), definition)| (*node, *definition)),
                )
            } else if capture.is_some() {
                scripts::census(native.project()?)
            } else {
                BTreeMap::new()
            },
            captured_scripts: BTreeMap::new(),
            capability_sources: BTreeMap::new(),
            standalone_capability_paths: BTreeMap::new(),
            capture,
            source,
            native,
            profile: version,
            snapshot_json: None,
            snapshot_script_states: Vec::new(),
            nodes,
            identities,
            candidate_digest,
            captured_nodes: BTreeMap::new(),
            captured_bytes: 0,
            indexed_values: 0,
            indexed_pointer_bytes: 0,
            limits,
            header,
            rows: Vec::new(),
            encoded_bytes,
            failed: false,
            unqualified: BTreeSet::new(),
        })
    }
    /// Bind the intended retained resource identities before recording any decode.
    pub fn bind_sample_mappings(&mut self, mappings: SampleMappings) -> Result<(), ReportError> {
        if self.failed {
            return Err(ReportError::Failed);
        }
        if matches!(self.native, NativeReportTarget::Package(_)) && self.captured.is_none() {
            return Err(self.reject(ReportError::StandaloneCaptureRequired));
        }
        let capture = self
            .captured
            .as_ref()
            .map(|state| state.pair.library_export())
            .or(self.capture.as_ref());
        let result = if let Some(capture) = capture {
            self.decoded_samples.bind(mappings, capture, self.native)
        } else {
            Err(ReportError::Version)
        };
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    /// Evidence was prepared before its decoder was consumed into candidate assets.
    pub fn record_sample_decode(
        &mut self,
        evidence: SampleDecodeEvidence,
    ) -> Result<(), ReportError> {
        if self.failed {
            return Err(ReportError::Failed);
        }
        if matches!(self.native, NativeReportTarget::Package(_)) && self.captured.is_none() {
            return Err(self.reject(ReportError::StandaloneCaptureRequired));
        }
        if self.version() < 3 {
            return Err(self.reject(ReportError::Version));
        }
        let sample = self
            .decoded_samples
            .target(&evidence)
            .map_err(|error| self.reject(error))?;
        self.record_at_interpreted(
            evidence.coordinate().clone(),
            ReportAction::DecodedSample { sample, evidence },
        )
    }
    pub fn record(&mut self, path: JsonPointer, action: ReportAction) -> Result<(), ReportError> {
        if self.failed {
            return Err(ReportError::Failed);
        }
        let coordinate = if let Some(state) = &self.captured {
            Some(
                state
                    .pair
                    .source()
                    .coordinate(&state.pair.source().primary_member_name(), path.clone())
                    .map_err(|_| self.reject(ReportError::Source))?,
            )
        } else if let Some(capture) = &self.capture {
            Some(
                capture
                    .coordinate(&SourceMemberName::primary(), path.clone())
                    .map_err(|_| self.reject(ReportError::Source))?,
            )
        } else {
            None
        };
        self.record_inner(path, coordinate, action, project::Ownership::Unproven)
    }
    pub fn record_at(
        &mut self,
        coordinate: SourceCoordinate,
        action: ReportAction,
    ) -> Result<(), ReportError> {
        self.record_at_owned(coordinate, action, project::Ownership::Unproven)
    }
    fn record_at_owned(
        &mut self,
        coordinate: SourceCoordinate,
        action: ReportAction,
        ownership: project::Ownership,
    ) -> Result<(), ReportError> {
        if self.failed {
            return Err(ReportError::Failed);
        }
        if let Some(state) = &self.captured {
            state
                .scope(&coordinate)
                .map_err(|error| self.reject(error))?;
        } else {
            let Some(capture) = &self.capture else {
                return Err(self.reject(ReportError::Version));
            };
            if !coordinate.belongs_to(capture) {
                return Err(self.reject(ReportError::Source));
            }
        }
        self.record_inner(
            coordinate.pointer().clone(),
            Some(coordinate),
            action,
            ownership,
        )
    }
    fn record_inner(
        &mut self,
        path: JsonPointer,
        coordinate: Option<SourceCoordinate>,
        action: ReportAction,
        ownership: project::Ownership,
    ) -> Result<(), ReportError> {
        let result = self.record_checked(path, coordinate, action, ownership);
        if result.is_err() {
            self.failed = true;
        }
        result
    }
    fn record_checked(
        &mut self,
        path: JsonPointer,
        coordinate: Option<SourceCoordinate>,
        action: ReportAction,
        ownership: project::Ownership,
    ) -> Result<(), ReportError> {
        if matches!(action, ReportAction::Captured { .. }) && self.captured.is_none() {
            return Err(ReportError::Version);
        }
        if matches!(self.native, NativeReportTarget::Package(_))
            && (matches!(action, ReportAction::SamplerResource { .. })
                || (self.captured.is_none()
                    && matches!(action, ReportAction::DecodedSample { .. })))
        {
            return Err(ReportError::StandaloneCaptureRequired);
        }
        if matches!(action, ReportAction::SamplerResource { .. }) && self.version() < 5 {
            return Err(ReportError::Version);
        }
        if self.version() < 4
            && matches!(
                action,
                ReportAction::Normalized {
                    reason: Normalization::SourceRepair,
                    ..
                } | ReportAction::Omitted {
                    reason: Omission::SourceIgnored | Omission::SourceShadowed
                }
            )
        {
            return Err(ReportError::Version);
        }
        if matches!(action, ReportAction::DecodedSample { .. }) && self.version() < 3 {
            return Err(ReportError::Version);
        }
        if matches!(action, ReportAction::ValueChange { .. }) && self.version() < 2 {
            return Err(ReportError::Version);
        }
        if matches!(
            &action,
            ReportAction::Exact {
                destination: ReportDestination::ScriptParameter { .. }
            } | ReportAction::Normalized {
                destination: ReportDestination::ScriptParameter { .. },
                ..
            } | ReportAction::ValueChange {
                destination: ReportDestination::ScriptParameter { .. },
                ..
            }
        ) && self.version() < 3
        {
            return Err(ReportError::Version);
        }
        if let Some(coordinate) = &coordinate {
            sources::validate(coordinate, &action, self.profile)?;
            if let ReportAction::SamplerResource { evidence } = &action {
                evidence.validate(self, coordinate)?;
            }
            if self
                .captured
                .as_ref()
                .is_none_or(|state| coordinate.belongs_to(state.pair.library_export()))
            {
                self.decoded_samples.check_action(coordinate, &action)?;
            }
            if let ReportAction::Captured { evidence } = &action {
                evidence.validate(self, coordinate)?;
            }
            if let ReportAction::DecodedSample { sample, evidence } = &action
                && self.decoded_samples.validate(
                    coordinate,
                    *sample,
                    evidence,
                    self.native,
                    &self.capability_sources,
                )?
            {
                return Ok(());
            }
        }
        if coordinate.is_none() && matches!(self.native, NativeReportTarget::Package(_)) {
            let present = self.source.value(&path).is_some();
            if !present && !self.source.missing_member(&path) {
                return Err(ReportError::Source);
            }
            sources::validate_json_presence(present, &action, self.profile)?;
        } else if coordinate.is_none()
            && self.source.value(&path).is_none()
            && (!matches!(
                action,
                ReportAction::Normalized {
                    reason: Normalization::SourceDefault
                        | Normalization::NativeDefault
                        | Normalization::NativeAbsence,
                    ..
                }
            ) || !self.source.missing_member(&path))
        {
            return Err(ReportError::Source);
        }
        if let ReportAction::Unqualified { owner, capability } = &action
            && self.unqualified.contains(&(*owner, capability.clone()))
        {
            if let Some(coordinate) = &coordinate {
                let previous = self
                    .capability_sources
                    .get(&(*owner, capability.clone()))
                    .ok_or(ReportError::Source)?;
                if !sources::same_coordinate(previous, coordinate) {
                    return Err(ReportError::Source);
                }
            } else if matches!(self.native, NativeReportTarget::Package(_)) {
                let previous = self
                    .standalone_capability_paths
                    .get(&(*owner, capability.clone()))
                    .ok_or(ReportError::Source)?;
                if previous != &path {
                    return Err(ReportError::Source);
                }
            }
            return Ok(());
        }
        if self.rows.len() >= self.limits.entries.get() {
            return Err(ReportError::Budget);
        }
        let native_json = match &action {
            ReportAction::Captured { .. } => None,
            ReportAction::SamplerResource { evidence } => {
                if let Some(map) = evidence.map() {
                    let index = self
                        .native
                        .project()?
                        .data()
                        .sampling
                        .maps()
                        .binary_search_by_key(&map, synth_project_v2::sampling::SampleMap::id)
                        .map_err(|_| ReportError::Destination)?;
                    self.resolve(&ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(format!("/sampling/maps/{index}"))?,
                    })?
                } else {
                    None
                }
            }
            ReportAction::DecodedSample { sample, .. } => Some(self.resolve_sample_pcm(*sample)?),
            ReportAction::Exact { destination } => self.resolve(destination)?,
            ReportAction::Normalized { destination, .. }
            | ReportAction::ValueChange { destination, .. } => {
                Some(self.resolve(destination)?.ok_or(ReportError::Field)?)
            }
            ReportAction::Unqualified { owner, .. } => {
                if let ReportOwner::Entity(id) = owner {
                    self.require(*id)?;
                }
                None
            }
            ReportAction::Omitted { .. } => None,
        };
        if matches!(
            action,
            ReportAction::Normalized {
                reason: Normalization::NativeAbsence,
                ..
            }
        ) && native_json.as_deref() != Some("null")
        {
            return Err(ReportError::Field);
        }
        if matches!(
            &action,
            ReportAction::Exact {
                destination: ReportDestination::ScriptParameter { .. }
            } | ReportAction::Normalized {
                destination: ReportDestination::ScriptParameter { .. },
                ..
            } | ReportAction::ValueChange {
                destination: ReportDestination::ScriptParameter { .. },
                ..
            }
        ) && native_json.as_deref() == Some("null")
            && !matches!(
                action,
                ReportAction::Normalized {
                    reason: Normalization::NativeAbsence,
                    ..
                }
            )
        {
            return Err(ReportError::Field);
        }
        let scope = self
            .captured
            .as_ref()
            .map(|state| state.scope(coordinate.as_ref().ok_or(ReportError::Source)?))
            .transpose()?;
        let row = Row {
            ownership,
            scope,
            origin: self.captured_origin,
            coordinate,
            path,
            action,
            native_json,
        };
        let length = measure(
            &ReportEntry {
                row: &row,
                source: &self.source,
            },
            self.limits.encoded_bytes.get(),
        )?;
        let total = self
            .encoded_bytes
            .checked_add(length)
            .and_then(|v| v.checked_add(usize::from(!self.rows.is_empty())))
            .filter(|v| *v <= self.limits.encoded_bytes.get())
            .ok_or(ReportError::Budget)?;
        if let ReportAction::Unqualified { owner, capability } = &row.action {
            self.unqualified.insert((*owner, capability.clone()));
            if let Some(coordinate) = &row.coordinate {
                self.capability_sources
                    .insert((*owner, capability.clone()), coordinate.clone());
            } else if matches!(self.native, NativeReportTarget::Package(_)) {
                self.standalone_capability_paths
                    .insert((*owner, capability.clone()), row.path.clone());
            }
        }
        if let Some(coordinate) = &row.coordinate
            && self
                .captured
                .as_ref()
                .is_none_or(|state| coordinate.belongs_to(state.pair.library_export()))
        {
            self.decoded_samples.accept(coordinate, &row.action);
        }
        if let Some(state) = &mut self.captured {
            state.accept(&row)?;
        }
        self.rows.push(row);
        self.encoded_bytes = total;
        Ok(())
    }
    fn require(&self, id: EntityIdentity) -> Result<(), ReportError> {
        if self.identities.contains(&id) {
            Ok(())
        } else {
            Err(ReportError::Destination)
        }
    }
    fn resolve(&mut self, target: &ReportDestination) -> Result<Option<String>, ReportError> {
        match target {
            ReportDestination::ScriptParameter { node, parameter } => {
                self.resolve_script(*node, *parameter)
            }
            ReportDestination::SnapshotField { field } => {
                if self.snapshot_json.is_none() {
                    let remaining = self
                        .limits
                        .native_capture_bytes
                        .get()
                        .checked_sub(self.captured_bytes)
                        .ok_or(ReportError::Budget)?;
                    let encoded = self.native.body_json(remaining)?;
                    self.captured_bytes = self
                        .captured_bytes
                        .checked_add(encoded.len())
                        .ok_or(ReportError::Budget)?;
                    let indexed = self.index_capture(encoded)?;
                    self.snapshot_script_states = scripts::state_paths(&indexed).cloned().collect();
                    self.snapshot_json = Some(indexed);
                }
                let encoded = self
                    .snapshot_json
                    .as_ref()
                    .ok_or(ReportError::Destination)?;
                if self.version() >= 3
                    && scripts::intersects_paths(self.snapshot_script_states.iter(), &field.0)
                {
                    return Err(ReportError::Field);
                }
                let raw = encoded.value(&field.0).ok_or(ReportError::Destination)?;
                Ok(Some(self.copy_fragment(raw)?))
            }
            ReportDestination::Entity(id) => {
                self.require(*id)?;
                Ok(None)
            }
            ReportDestination::NodeField { graph, node, field } => {
                let definition = self
                    .nodes
                    .get(&(*graph, *node))
                    .ok_or(ReportError::Destination)?;
                let key = (*graph, *node);
                if !self.captured_nodes.contains_key(&key) {
                    let remaining = self
                        .limits
                        .native_capture_bytes
                        .get()
                        .checked_sub(self.captured_bytes)
                        .ok_or(ReportError::Budget)?;
                    let encoded = encode(definition, remaining)?;
                    self.captured_bytes = self
                        .captured_bytes
                        .checked_add(encoded.len())
                        .ok_or(ReportError::Budget)?;
                    let indexed = self.index_capture(encoded)?;
                    self.captured_nodes.insert(key, indexed);
                }
                let encoded = self
                    .captured_nodes
                    .get(&key)
                    .ok_or(ReportError::Destination)?;
                if self.version() >= 3 && scripts::intersects_state(encoded, &field.0) {
                    return Err(ReportError::Field);
                }
                let raw = encoded.value(&field.0).ok_or(ReportError::Destination)?;
                Ok(Some(self.copy_fragment(raw)?))
            }
        }
    }
    fn resolve_sample_pcm(&mut self, sample: SampleId) -> Result<String, ReportError> {
        if self.decoded_samples.cached(sample).is_none() {
            let pcm = sample_decode::sample(self.native, sample)?.pcm();
            let remaining = self
                .limits
                .native_capture_bytes
                .get()
                .checked_sub(self.captured_bytes)
                .ok_or(ReportError::Budget)?;
            let encoded = encode(&pcm, remaining)?;
            self.captured_bytes = self
                .captured_bytes
                .checked_add(encoded.len())
                .ok_or(ReportError::Budget)?;
            self.decoded_samples.capture(sample, encoded);
        }
        self.copy_fragment(
            self.decoded_samples
                .cached(sample)
                .ok_or(ReportError::Destination)?,
        )
    }
    fn resolve_script(
        &mut self,
        node: NodeId,
        parameter: ScriptParameterId,
    ) -> Result<Option<String>, ReportError> {
        let key = (node, parameter);
        if !self.captured_scripts.contains_key(&key) {
            let value = scripts::value(&self.scripts, node, parameter)?;
            let remaining = self
                .limits
                .native_capture_bytes
                .get()
                .checked_sub(self.captured_bytes)
                .ok_or(ReportError::Budget)?;
            let captured = encode(&value, remaining)?;
            self.captured_bytes = self
                .captured_bytes
                .checked_add(captured.len())
                .ok_or(ReportError::Budget)?;
            self.captured_scripts.insert(key, captured);
        }
        let raw = self
            .captured_scripts
            .get(&key)
            .ok_or(ReportError::Destination)?;
        Ok(Some(self.copy_fragment(raw)?))
    }
    fn index_capture(&mut self, encoded: String) -> Result<JsonIndex, ReportError> {
        let remaining_values = self
            .limits
            .native_index_values
            .get()
            .checked_sub(self.indexed_values)
            .ok_or(ReportError::Budget)?;
        let remaining_pointers = self
            .limits
            .native_index_pointer_bytes
            .get()
            .checked_sub(self.indexed_pointer_bytes)
            .ok_or(ReportError::Budget)?;
        let length = encoded.len();
        let limits = JsonIndexLimits {
            json: synth_project_v2::json::CanonicalJsonLimits {
                bytes: synth_project_v2::json::CanonicalJsonBytes::new(length),
                depth: synth_project_v2::json::CanonicalJsonDepth::MAX,
            },
            values: JsonValueCount::new(remaining_values),
            pointer_bytes: JsonPointerBytes::new(remaining_pointers),
        };
        let index = JsonIndex::decode(Arc::from(encoded), limits).map_err(|error| match error {
            super::source::SourceError::Index
            | super::source::SourceError::Depth
            | super::source::SourceError::Bytes => ReportError::Budget,
            error => ReportError::Index(error),
        })?;
        self.indexed_values = self
            .indexed_values
            .checked_add(index.value_count())
            .ok_or(ReportError::Budget)?;
        self.indexed_pointer_bytes = self
            .indexed_pointer_bytes
            .checked_add(index.pointer_bytes())
            .ok_or(ReportError::Budget)?;
        Ok(index)
    }
    fn copy_fragment(&self, raw: &str) -> Result<String, ReportError> {
        // The quoted JSON text alone needs at least its UTF-8 bytes plus two
        // quotes. Refuse before copying a field that cannot fit the remaining
        // report budget; exact escaping/row overhead is charged below.
        let remaining = self
            .limits
            .encoded_bytes
            .get()
            .checked_sub(self.encoded_bytes)
            .ok_or(ReportError::Budget)?;
        if raw
            .len()
            .checked_add(2)
            .is_none_or(|minimum| minimum > remaining)
        {
            return Err(ReportError::Budget);
        }
        Ok(raw.to_owned())
    }
    pub fn finish(self) -> Result<ConversionReport, ReportError> {
        if self.failed {
            return Err(ReportError::Failed);
        }
        self.decoded_samples.finish(&self.capability_sources)?;
        if let Some(state) = &self.captured {
            state.finish()?;
        }
        if let Some(state) = &self.project {
            state.finish(&self.rows, self.limits)?;
        }
        let file = File {
            header: &self.header,
            entries: self
                .rows
                .iter()
                .map(|row| ReportEntry {
                    row,
                    source: &self.source,
                })
                .collect(),
        };
        let encoded = encode(&file, self.limits.encoded_bytes.get())?;
        if encoded.len() != self.encoded_bytes {
            return Err(ReportError::Budget);
        }
        Ok(ConversionReport {
            standalone_capture: self.captured.map(|state| state.pair),
            capture: self.capture,
            source: self.source,
            rows: self.rows,
            encoded,
            candidate_digest: self.candidate_digest,
        })
    }
}
struct Sink {
    bytes: Option<Vec<u8>>,
    count: usize,
    limit: usize,
    exceeded: bool,
}
impl Write for Sink {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        let Some(total) = self
            .count
            .checked_add(bytes.len())
            .filter(|v| *v <= self.limit)
        else {
            self.exceeded = true;
            return Err(io::Error::other("conversion report budget exceeded"));
        };
        if let Some(output) = &mut self.bytes {
            output.extend_from_slice(bytes);
        }
        self.count = total;
        Ok(bytes.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}
fn measured(value: &impl Serialize, limit: usize, collect: bool) -> Result<Sink, ReportError> {
    let mut sink = Sink {
        bytes: collect.then(Vec::new),
        count: 0,
        limit,
        exceeded: false,
    };
    let result = serde_json::to_writer(&mut sink, value);
    if sink.exceeded {
        return Err(ReportError::Budget);
    }
    result?;
    Ok(sink)
}
fn measure(value: &impl Serialize, limit: usize) -> Result<usize, ReportError> {
    Ok(measured(value, limit, false)?.count)
}
fn encode(value: &impl Serialize, limit: usize) -> Result<String, ReportError> {
    let sink = measured(value, limit, true)?;
    String::from_utf8(sink.bytes.ok_or(ReportError::Budget)?).map_err(|_| ReportError::Budget)
}
