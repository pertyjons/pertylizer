//! Canonical root validation, independent of engine, frontend and file envelope.
//!
//! Candidate DTO fields are public boundary data. A validated ProjectDocument
//! exposes immutable access or transfers its data back into a candidate; the
//! native file service keeps application identity and runtime ownership separate.

#[path = "snapshot_storage/document.rs"]
mod snapshot_backing;

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};
use synth_core_v2::MidiChannel;
use thiserror::Error;

use crate::{
    assets::CanonicalAssets,
    automation::{
        AutomationError, ProjectAutomationLane, TargetOwner, TrackAutomationLane, TrackLaneTarget,
        validate_points,
    },
    editor::EditorMetadata,
    graph::GraphDefinition,
    identity::{
        AllocationState, BusId, ChannelId, GraphId, InstrumentId, PatchId, PersistentId, TrackId,
        TuningId,
    },
    identity_table::{
        EntityDeclaration, EntityIdentity, EntityOwner, IdentityTable, IdentityTableError,
    },
    sampling::{KeyRange, SamplingData, SamplingError, UnitValue},
    schema::required_option,
    tuning::{TuningDefinition, TuningSelection},
    values::{
        AuthoredCents, GlideTime, LinearGain, Pan, PreviewOctave, ProjectColor, ProjectSeed,
        Transpose, VoiceLimit,
    },
};

#[derive(Debug, Error)]
pub enum DocumentError {
    #[error("invalid parameter reference at {field} on {owner:?}: {cause}")]
    ParameterReference {
        field: &'static str,
        owner: TargetOwner,
        #[source]
        cause: crate::parameter_reference::ParameterReferenceError,
    },
    #[error("Mod Grid tap node {node} requires an instrument track, but {track} has another role")]
    ModGridTapRole {
        node: crate::identity::NodeId,
        track: TrackId,
    },
    #[error("Script {owner} has an invalid retained binding: {cause}")]
    ScriptBinding {
        owner: crate::identity::NodeId,
        #[source]
        cause: crate::script_bindings::ScriptBindingError,
    },
    #[error("document identity census failed: {0}")]
    Identity(#[from] IdentityTableError),
    #[error("invalid reference at {field}: {error}")]
    Reference {
        field: &'static str,
        #[source]
        error: IdentityTableError,
    },
    #[error("pattern validation failed: {0}")]
    Pattern(#[from] crate::patterns::PatternError),
    #[error("saved Note Grid data failed validation: {0}")]
    NoteGrid(#[from] crate::note_grid::NoteGridDataError),
    #[error("timeline validation failed: {0}")]
    Timeline(#[from] crate::timeline::TimelineError),
    #[error("transport validation failed: {0}")]
    Transport(#[from] crate::transport::TransportError),
    #[error("sample validation failed: {0}")]
    Sampling(#[from] SamplingError),
    #[error("automation validation failed: {0}")]
    Automation(#[from] AutomationError),
    #[error("send target {0} must be a return bus, not the master")]
    SendRole(BusId),
    #[error("ordered insert list does not name each channel graph node exactly once")]
    InsertOrder,
    #[error("effect order for graph {graph} omits node {node}")]
    MissingOrderedEffect {
        graph: GraphId,
        node: crate::identity::NodeId,
    },
    #[error("source {source_entity:?} has more than one send to bus {target}")]
    DuplicateSend {
        source_entity: EntityIdentity,
        target: BusId,
    },
    #[error("more than one editor layout declares intent for graph {0}")]
    DuplicateGraphLayout(crate::identity::GraphId),
    #[error("editor scope instrument {0} is not declared")]
    EditorInstrumentMissing(InstrumentId),
    #[error("editor node {node:?} must be owned directly by one of {graphs:?}")]
    EditorNodeScope {
        node: EntityIdentity,
        graphs: Vec<GraphId>,
    },
    #[error("group membership or exposed-port endpoints are repeated")]
    DuplicateGroupReference,
    #[error("node {0} belongs to more than one editor group")]
    GroupMembershipConflict(crate::identity::NodeId),
    #[error("exposed port node {node} is not a member of group {group}")]
    ExposedPortNotMember {
        group: crate::identity::GroupId,
        node: crate::identity::NodeId,
    },
    #[error("editor layout contains repeated node positions")]
    DuplicateNodeLayout,
    #[error("editor row grid exceeds musical-time integer capacity")]
    EditorGridOverflow,
    #[error("more than one editor voice lane is assigned to the same note")]
    DuplicateNoteLane,
    #[error("reference at {field} requires a Note Grid, but {target:?} has another role")]
    GraphRole {
        field: &'static str,
        target: EntityIdentity,
    },
    #[error("reference at {field} requires a DSP node, but {target:?} has another role")]
    NodeRole {
        field: &'static str,
        target: EntityIdentity,
    },
}

pub(crate) struct DocumentWalk {
    declarations: Vec<EntityDeclaration>,
    references: Vec<Reference>,
    dsp_nodes: BTreeSet<EntityIdentity>,
    mod_grid_modules: BTreeSet<EntityIdentity>,
    note_graphs: BTreeSet<EntityIdentity>,
}

/// An immutable captured graph together with its authored role and processing order.
/// This is authoring metadata, not an execution-scope or rendering qualification.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct DspGraphCapture<'a> {
    pub(crate) graph: &'a GraphDefinition,
    pub(crate) role: crate::graph::DspGraphRole,
    pub(crate) order: Option<&'a [crate::identity::NodeId]>,
}
pub(crate) struct DspGraphCaptureMut<'a> {
    pub(crate) graph: &'a mut GraphDefinition,
    pub(crate) role: crate::graph::DspGraphRole,
    pub(crate) order: Option<&'a mut Vec<crate::identity::NodeId>>,
}
impl<'a> DspGraphCapture<'a> {
    pub const fn graph(self) -> &'a GraphDefinition {
        self.graph
    }
    pub const fn role(self) -> crate::graph::DspGraphRole {
        self.role
    }
    /// Present for channel, master and return effect chains, including empty chains.
    pub const fn processing_order(self) -> Option<&'a [crate::identity::NodeId]> {
        self.order
    }
}
enum ReferenceRole {
    Any,
    DspNode,
    ModGridModule,
    EditorGraphs(Vec<GraphId>),
    NoteGraph,
}
struct Reference {
    target: EntityIdentity,
    owner: Option<EntityOwner>,
    role: ReferenceRole,
    field: &'static str,
}
impl DocumentWalk {
    pub(crate) fn new() -> Self {
        Self {
            declarations: vec![],
            references: vec![],
            dsp_nodes: BTreeSet::new(),
            mod_grid_modules: BTreeSet::new(),
            note_graphs: BTreeSet::new(),
        }
    }
    pub(crate) fn root<I: PersistentId>(&mut self, id: I) {
        self.declarations.push(EntityDeclaration::root(id));
    }
    pub(crate) fn add_declarations(
        &mut self,
        declarations: impl IntoIterator<Item = EntityDeclaration>,
    ) {
        self.declarations.extend(declarations);
    }
    pub(crate) fn referenced_entities(&self) -> impl Iterator<Item = EntityIdentity> + '_ {
        self.references.iter().map(|reference| reference.target)
    }
    pub(crate) fn owned<I: PersistentId, O: PersistentId>(&mut self, id: I, owner: O) {
        self.declarations.push(EntityDeclaration::owned(id, owner));
    }
    pub(crate) fn reference<I: PersistentId>(&mut self, id: I, field: &'static str) {
        self.references.push(Reference {
            target: EntityIdentity::of(id),
            owner: None,
            role: ReferenceRole::Any,
            field,
        });
    }
    pub(crate) fn owned_reference<I: PersistentId>(
        &mut self,
        id: I,
        owner: EntityOwner,
        field: &'static str,
    ) {
        self.references.push(Reference {
            target: EntityIdentity::of(id),
            owner: Some(owner),
            role: ReferenceRole::Any,
            field,
        });
    }
    pub(crate) fn editor_node_reference(
        &mut self,
        node: crate::identity::NodeId,
        graphs: Vec<GraphId>,
        field: &'static str,
    ) {
        if let [graph] = graphs.as_slice() {
            self.owned_reference(node, EntityOwner::Entity(EntityIdentity::of(*graph)), field);
            return;
        }
        self.references.push(Reference {
            target: EntityIdentity::of(node),
            owner: None,
            role: ReferenceRole::EditorGraphs(graphs),
            field,
        });
    }
    pub(crate) fn register_note_graph(&mut self, graph: crate::identity::GraphId) {
        self.note_graphs.insert(EntityIdentity::of(graph));
    }
    pub(crate) fn note_graph_reference(
        &mut self,
        graph: crate::identity::GraphId,
        field: &'static str,
    ) {
        self.references.push(Reference {
            target: EntityIdentity::of(graph),
            owner: Some(EntityOwner::Document),
            role: ReferenceRole::NoteGraph,
            field,
        });
    }
    pub(crate) fn register_dsp_node(&mut self, node: crate::identity::NodeId) {
        self.dsp_nodes.insert(EntityIdentity::of(node));
    }
    pub(crate) fn register_mod_grid_module(&mut self, node: crate::identity::NodeId) {
        self.mod_grid_modules.insert(EntityIdentity::of(node));
    }
    pub(crate) fn mod_grid_module_reference(
        &mut self,
        node: crate::identity::NodeId,
        field: &'static str,
    ) {
        self.references.push(Reference {
            target: EntityIdentity::of(node),
            owner: None,
            role: ReferenceRole::ModGridModule,
            field,
        });
    }
    pub(crate) fn dsp_node_reference(
        &mut self,
        node: crate::identity::NodeId,
        field: &'static str,
    ) {
        self.references.push(Reference {
            target: EntityIdentity::of(node),
            owner: None,
            role: ReferenceRole::DspNode,
            field,
        });
    }
    pub(crate) fn validate(
        self,
        allocation: &AllocationState,
    ) -> Result<IdentityTable, DocumentError> {
        let table = IdentityTable::validate(allocation, self.declarations)?;
        for reference in self.references {
            table
                .require_erased(reference.target, reference.owner)
                .map_err(|error| DocumentError::Reference {
                    field: reference.field,
                    error,
                })?;
            if let ReferenceRole::EditorGraphs(graphs) = &reference.role {
                let owner = table.owner_of(reference.target)?;
                if !graphs
                    .iter()
                    .any(|graph| owner == EntityOwner::Entity(EntityIdentity::of(*graph)))
                {
                    return Err(DocumentError::EditorNodeScope {
                        node: reference.target,
                        graphs: graphs.clone(),
                    });
                }
            }
            if matches!(reference.role, ReferenceRole::NoteGraph)
                && !self.note_graphs.contains(&reference.target)
            {
                return Err(DocumentError::GraphRole {
                    field: reference.field,
                    target: reference.target,
                });
            }
            if matches!(reference.role, ReferenceRole::DspNode)
                && !self.dsp_nodes.contains(&reference.target)
            {
                return Err(DocumentError::NodeRole {
                    field: reference.field,
                    target: reference.target,
                });
            }
            if matches!(reference.role, ReferenceRole::ModGridModule)
                && !self.mod_grid_modules.contains(&reference.target)
            {
                return Err(DocumentError::NodeRole {
                    field: reference.field,
                    target: reference.target,
                });
            }
        }
        Ok(table)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Author {
    pub name: String,
    pub email: String,
    pub website: String,
    pub license: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectMetadata {
    pub name: String,
    pub description: String,
    /// V1's free-form song author is independent of structured project credit.
    pub song_author: String,
    #[serde(deserialize_with = "required_option")]
    pub author: Option<Author>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchMetadata {
    pub name: String,
    pub version: String,
    #[serde(deserialize_with = "required_option")]
    pub description: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub notes: Option<String>,
    #[serde(deserialize_with = "required_option")]
    pub author: Option<Author>,
    #[serde(deserialize_with = "required_option")]
    pub color: Option<ProjectColor>,
    pub tags: Vec<String>,
}

/// Same category meanings as existing analysis/OSC; wire adapters remain 10E work.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstrumentCategory {
    Uncategorized,
    Drums,
    Bass,
    Pad,
    Lead,
    Arp,
    Keys,
    Fx,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum MidiChannelSelection {
    Omni {},
    Channel(#[serde(with = "crate::units_serde::midi_channel")] MidiChannel),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AllocationMode {
    Polyphonic,
    Mono,
    Legato,
    Unison,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StealingStrategy {
    None,
    Oldest,
    Quietest,
    LowestPriority,
    SameNote,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Oversampling {
    One,
    Two,
    Four,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TapPosition {
    PreEffects,
    PostEffects,
    PreFader,
    PostFader,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum AudioTapOwner {
    Channel(ChannelId),
    Bus(BusId),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AudioTap {
    pub owner: AudioTapOwner,
    pub position: TapPosition,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PerformanceSettings {
    pub midi_channel: MidiChannelSelection,
    pub key_range: KeyRange,
    pub transpose: Transpose,
    pub max_voices: VoiceLimit,
    pub allocation_mode: AllocationMode,
    pub stealing_strategy: StealingStrategy,
    pub oversampling: Oversampling,
    pub unison_detune: AuthoredCents,
    pub unison_spread: UnitValue,
    pub velocity_amp_sensitivity: UnitValue,
    pub velocity_filter_sensitivity: UnitValue,
    pub tuning: TuningSelection,
    /// Per-instrument preview intent (STATE-0062), not global keyboard octave.
    pub preview_octave: PreviewOctave,
    #[serde(deserialize_with = "required_option")]
    pub glide_override: Option<GlideTime>,
    #[serde(deserialize_with = "required_option")]
    pub sidechain: Option<AudioTap>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PatchDefinition {
    pub id: PatchId,
    pub metadata: PatchMetadata,
    pub graph: GraphDefinition,
    pub output_trim: LinearGain,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelMix {
    pub volume: UnitValue,
    pub pan: Pan,
    pub mute: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ChannelStrip {
    pub id: ChannelId,
    pub mix: ChannelMix,
    pub inserts: GraphDefinition,
    /// Explicit processing order; graph node declaration order has no such meaning.
    pub insert_order: Vec<crate::identity::NodeId>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentInstance {
    pub id: InstrumentId,
    pub name: String,
    pub description: String,
    pub category: InstrumentCategory,
    #[serde(deserialize_with = "required_option")]
    pub color: Option<ProjectColor>,
    pub performance: PerformanceSettings,
    pub trim: LinearGain,
    pub patch: PatchDefinition,
    pub channel: ChannelStrip,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackPerformanceMix {
    pub volume: UnitValue,
    pub pan: Pan,
    pub mute: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackSendBinding {
    pub target: BusId,
    pub level: UnitValue,
    pub pre_fader: bool,
    pub enabled: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TrackMetadata {
    pub name: String,
    pub description: String,
    pub color: ProjectColor,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InstrumentTrack {
    pub id: TrackId,
    pub metadata: TrackMetadata,
    #[serde(deserialize_with = "required_option")]
    pub instrument: Option<InstrumentId>,
    pub mix: TrackPerformanceMix,
    pub sends: Vec<TrackSendBinding>,
    pub automation: Vec<TrackAutomationLane>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AutomationTrack {
    pub id: TrackId,
    pub metadata: TrackMetadata,
    pub enabled: bool,
    #[serde(deserialize_with = "required_option")]
    pub target: Option<TargetOwner>,
    pub automation: Vec<TrackAutomationLane>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
pub enum Track {
    Instrument(InstrumentTrack),
    Automation(AutomationTrack),
}
impl Track {
    pub const fn id(&self) -> TrackId {
        match self {
            Self::Instrument(track) => track.id,
            Self::Automation(track) => track.id,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnSend {
    pub target: BusId,
    pub level: UnitValue,
    pub enabled: bool,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ReturnBus {
    pub id: BusId,
    pub metadata: TrackMetadata,
    pub mix: TrackPerformanceMix,
    pub effects: GraphDefinition,
    pub effect_order: Vec<crate::identity::NodeId>,
    pub sends: Vec<ReturnSend>,
}
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MasterBus {
    pub id: BusId,
    pub volume: LinearGain,
    pub effects: GraphDefinition,
    pub effect_order: Vec<crate::identity::NodeId>,
}

/// Boundary candidate, not a validated live document. This unfinished schema is
/// intentionally not exposed by a native file reader or application save path.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ProjectCandidate {
    pub allocation: AllocationState,
    #[serde(deserialize_with = "required_option")]
    pub seed: Option<ProjectSeed>,
    pub metadata: ProjectMetadata,
    pub default_glide: GlideTime,
    pub default_tuning: TuningId,
    pub tunings: Vec<TuningDefinition>,
    pub sampling: SamplingData,
    pub patterns: Vec<crate::patterns::Pattern>,
    pub note_graphs: Vec<crate::note_grid::NoteGrid>,
    /// Ordered invocation pool; each definition requires Mod Grid version 2.
    pub mod_grids: Vec<crate::mod_grid::ModGridDefinition>,
    pub automation_clips: Vec<crate::timeline::AutomationClip>,
    pub placements: Vec<crate::timeline::Placement>,
    pub transport: crate::transport::Transport,
    pub instruments: Vec<InstrumentInstance>,
    pub tracks: Vec<Track>,
    pub master: MasterBus,
    pub returns: Vec<ReturnBus>,
    pub automation: Vec<ProjectAutomationLane>,
    pub editor: EditorMetadata,
}

/// Immutable validated snapshot of the currently implemented root schema.
/// It is not Deserialize: all candidates need census and asset validation.
///
/// ```compile_fail
/// use synth_project_v2::document::ProjectDocument;
/// let unchecked: ProjectDocument = serde_json::from_str("{}").unwrap();
/// ```
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(transparent)]
#[must_use]
pub struct ProjectDocument(ProjectCandidate);
impl ProjectDocument {
    pub const fn data(&self) -> &ProjectCandidate {
        &self.0
    }

    /// Borrow a captured DSP graph by its owned identity across patch, channel,
    /// master and return locations. No execution scope or owner processing is inferred.
    pub fn dsp_graph(&self, id: GraphId) -> Option<&GraphDefinition> {
        self.dsp_graph_capture(id).map(DspGraphCapture::graph)
    }
    /// Borrow the graph and its authored role/order from the same central census.
    pub fn dsp_graph_capture(&self, id: GraphId) -> Option<DspGraphCapture<'_>> {
        self.0
            .dsp_graph_captures()
            .find(|capture| capture.graph.id == id)
    }
    pub fn candidate(&self) -> ProjectCandidate {
        self.0.clone()
    }
    /// Transfer validated authored data into a new boundary without duplicating it.
    pub fn into_candidate(self) -> ProjectCandidate {
        self.0
    }
    pub fn identity_table(&self) -> Result<IdentityTable, DocumentError> {
        self.0.walk()?.validate(&self.0.allocation)
    }
}

impl InstrumentInstance {
    /// Does not walk project-only entities; emitted references may name them
    /// and still require resolution in the enclosing admission context.
    pub(crate) fn walk(&self, walk: &mut DocumentWalk) {
        walk.root(self.id);
        walk.owned(self.patch.id, self.id);
        self.patch.graph.walk(self.patch.id, walk);
        walk.owned(self.channel.id, self.id);
        self.channel.inserts.walk(self.channel.id, walk);
        for id in &self.channel.insert_order {
            walk.owned_reference(
                *id,
                EntityOwner::Entity(EntityIdentity::of(self.channel.inserts.id)),
                "channel.insert_order",
            );
        }
        if let TuningSelection::Definition { tuning } = self.performance.tuning {
            walk.reference(tuning, "instrument.tuning");
        }
        if let Some(tap) = self.performance.sidechain {
            match tap.owner {
                AudioTapOwner::Channel(id) => walk.reference(id, "sidechain.channel"),
                AudioTapOwner::Bus(id) => walk.reference(id, "sidechain.bus"),
            }
        }
    }
}

impl ProjectCandidate {
    pub fn validate(mut self, assets: &CanonicalAssets) -> Result<ProjectDocument, DocumentError> {
        self.canonicalize();
        let _identities = self.walk()?.validate(&self.allocation)?;
        self.sampling.validate(&self.allocation, assets)?;
        self.validate_structure()?;
        self.validate_parameter_references()?;
        Ok(ProjectDocument(self))
    }

    pub fn canonicalize(&mut self) {
        self.tunings.sort_by_key(TuningDefinition::id);
        for graph in self.dsp_graphs_mut() {
            graph.canonicalize();
        }
        self.note_graphs.sort_by_key(|graph| graph.id);
        for graph in &mut self.note_graphs {
            graph.canonicalize();
        }
        self.patterns.sort_by_key(|pattern| pattern.id);
        for pattern in &mut self.patterns {
            pattern.canonicalize();
        }
        self.automation_clips.sort_by_key(|clip| clip.id);
        for clip in &mut self.automation_clips {
            clip.canonicalize();
        }
        for placement in &mut self.placements {
            placement.canonicalize();
        }
        self.transport.canonicalize();
        self.editor.canonicalize();
    }

    fn dsp_graphs(&self) -> impl Iterator<Item = &GraphDefinition> {
        self.dsp_graph_captures().map(|capture| capture.graph)
    }
    pub fn dsp_graph_captures(&self) -> impl Iterator<Item = DspGraphCapture<'_>> {
        use crate::graph::DspGraphRole;
        self.instruments
            .iter()
            .flat_map(|instance| {
                [
                    DspGraphCapture {
                        graph: &instance.patch.graph,
                        role: DspGraphRole::Patch,
                        order: None,
                    },
                    DspGraphCapture {
                        graph: &instance.channel.inserts,
                        role: DspGraphRole::Channel,
                        order: Some(&instance.channel.insert_order),
                    },
                ]
            })
            .chain(std::iter::once(DspGraphCapture {
                graph: &self.master.effects,
                role: DspGraphRole::Master,
                order: Some(&self.master.effect_order),
            }))
            .chain(self.returns.iter().map(|bus| DspGraphCapture {
                graph: &bus.effects,
                role: DspGraphRole::Return,
                order: Some(&bus.effect_order),
            }))
    }
    pub(crate) fn parameter_module_mut(
        &mut self,
        id: crate::identity::NodeId,
    ) -> Option<&mut crate::graph::NodeDefinition> {
        if let Some(grid) = self
            .mod_grids
            .iter()
            .position(|g| g.module_definitions().any(|(owner, _)| owner == id))
        {
            return self
                .mod_grids
                .get_mut(grid)?
                .module_definitions_mut()
                .find_map(|(owner, def)| (owner == id).then_some(def));
        }
        self.dsp_nodes_mut()
            .find(|n| n.id == id)
            .map(|n| &mut n.definition)
    }
    pub(crate) fn dsp_graphs_mut(&mut self) -> impl Iterator<Item = &mut GraphDefinition> {
        self.dsp_graph_captures_mut().map(|capture| capture.graph)
    }
    pub(crate) fn dsp_graph_captures_mut(
        &mut self,
    ) -> impl Iterator<Item = DspGraphCaptureMut<'_>> {
        use crate::graph::DspGraphRole;
        self.instruments
            .iter_mut()
            .flat_map(|instance| {
                [
                    DspGraphCaptureMut {
                        graph: &mut instance.patch.graph,
                        role: DspGraphRole::Patch,
                        order: None,
                    },
                    DspGraphCaptureMut {
                        graph: &mut instance.channel.inserts,
                        role: DspGraphRole::Channel,
                        order: Some(&mut instance.channel.insert_order),
                    },
                ]
            })
            .chain(std::iter::once(DspGraphCaptureMut {
                graph: &mut self.master.effects,
                role: DspGraphRole::Master,
                order: Some(&mut self.master.effect_order),
            }))
            .chain(self.returns.iter_mut().map(|bus| DspGraphCaptureMut {
                graph: &mut bus.effects,
                role: DspGraphRole::Return,
                order: Some(&mut bus.effect_order),
            }))
    }
    /// Current DSP graphs share canonicalization and Script-floor traversal.
    /// Note Grid Script follows its separate stateless occurrence law.
    pub fn dsp_nodes(&self) -> impl Iterator<Item = &crate::graph::GraphNode> {
        self.dsp_graphs().flat_map(|graph| graph.nodes.iter())
    }
    pub(crate) fn dsp_nodes_mut(&mut self) -> impl Iterator<Item = &mut crate::graph::GraphNode> {
        self.dsp_graphs_mut()
            .flat_map(|graph| graph.nodes.iter_mut())
    }
    pub(crate) fn for_each_script<E>(
        &self,
        visit: &mut impl FnMut(
            crate::identity::NodeId,
            &crate::scripts::ScriptDefinition,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        for node in self.dsp_nodes() {
            node.definition.for_each_script(node.id, visit)?;
        }
        for grid in &self.mod_grids {
            for (node, definition) in grid.module_definitions() {
                definition.for_each_script(node, visit)?;
            }
        }
        Ok(())
    }
    pub(crate) fn for_each_script_mut<E>(
        &mut self,
        visit: &mut impl FnMut(
            crate::identity::NodeId,
            &mut crate::scripts::ScriptDefinition,
        ) -> Result<(), E>,
    ) -> Result<(), E> {
        for node in self.dsp_nodes_mut() {
            node.definition.for_each_script_mut(node.id, visit)?;
        }
        for grid in &mut self.mod_grids {
            grid.for_each_script_mut(visit)?;
        }
        Ok(())
    }

    fn walk(&self) -> Result<DocumentWalk, DocumentError> {
        let mut walk = DocumentWalk::new();
        walk.reference(self.default_tuning, "project.default_tuning");
        for tuning in &self.tunings {
            walk.declarations.extend(tuning.identity_declarations());
        }
        walk.declarations
            .extend(self.sampling.identity_declarations());
        for map in self.sampling.maps() {
            for zone in map.zones() {
                walk.reference(zone.sample(), "sample_zone.sample");
            }
        }
        for instrument in &self.instruments {
            instrument.walk(&mut walk);
        }
        for track in &self.tracks {
            walk.root(track.id());
            let lanes = match track {
                Track::Instrument(track) => {
                    if let Some(id) = track.instrument {
                        walk.reference(id, "track.instrument");
                    }
                    for send in &track.sends {
                        walk.reference(send.target, "track.send");
                    }
                    &track.automation
                }
                Track::Automation(track) => {
                    if let Some(target) = &track.target {
                        target.walk(&mut walk);
                    }
                    &track.automation
                }
            };
            for lane in lanes {
                walk.owned(lane.id, track.id());
                if let TrackLaneTarget::Absolute(target) = &lane.target {
                    target.owner.walk(&mut walk);
                }
            }
        }
        walk.root(self.master.id);
        self.master.effects.walk(self.master.id, &mut walk);
        walk_order(&self.master.effects, &self.master.effect_order, &mut walk);
        for bus in &self.returns {
            walk.root(bus.id);
            bus.effects.walk(bus.id, &mut walk);
            walk_order(&bus.effects, &bus.effect_order, &mut walk);
            for send in &bus.sends {
                walk.reference(send.target, "bus.send");
            }
        }
        for lane in &self.automation {
            walk.root(lane.id);
            lane.target.owner.walk(&mut walk);
        }
        for graph in &self.note_graphs {
            graph.walk(&mut walk);
        }
        for graph in &self.mod_grids {
            graph.walk(&mut walk);
        }
        for pattern in &self.patterns {
            pattern.walk(&mut walk);
        }
        for clip in &self.automation_clips {
            clip.walk(&mut walk);
        }
        for placement in &self.placements {
            placement.walk(&mut walk);
        }
        self.transport.walk(&mut walk);
        self.editor.walk(&mut walk, &self.instruments)?;
        Ok(walk)
    }

    fn validate_structure(&self) -> Result<(), DocumentError> {
        for grid in &self.mod_grids {
            let modules = grid.module_definitions().collect::<Vec<_>>();
            for (node, definition) in &modules {
                definition.for_each_script(*node, &mut |owner, script| {
                    script
                        .bindings()
                        .validate_in_nodes(&modules)
                        .map_err(|cause| DocumentError::ScriptBinding { owner, cause })
                })?;
            }
            for node in &grid.data().nodes {
                if let crate::mod_grid::ModGridConfig::AudioTap {
                    source: crate::mod_grid::ModGridAudioTap::TrackSourceChannel { track, .. },
                } = node.config
                    && !self.tracks.iter().any(|candidate| matches!(candidate, Track::Instrument(value) if value.id == track)) {
                    return Err(DocumentError::ModGridTapRole { node: node.id, track });
                }
            }
        }
        for graph in self.dsp_graphs() {
            graph.validate_script_bindings()?;
        }
        let returns: BTreeSet<_> = self.returns.iter().map(|bus| bus.id).collect();
        for track in &self.tracks {
            let (lanes, relative_allowed) = match track {
                Track::Instrument(track) => {
                    let mut targets = BTreeSet::new();
                    for send in &track.sends {
                        if !targets.insert(send.target) {
                            return Err(DocumentError::DuplicateSend {
                                source_entity: EntityIdentity::of(track.id),
                                target: send.target,
                            });
                        }
                        if !returns.contains(&send.target) {
                            return Err(DocumentError::SendRole(send.target));
                        }
                    }
                    (&track.automation, false)
                }
                Track::Automation(track) => (&track.automation, true),
            };
            for lane in lanes {
                validate_points(&lane.points)?;
                if !relative_allowed && matches!(lane.target, TrackLaneTarget::ThisTarget(_)) {
                    return Err(AutomationError::RelativeOwner.into());
                }
            }
        }
        for lane in &self.automation {
            validate_points(&lane.points)?;
        }
        for instrument in &self.instruments {
            validate_order(
                &instrument.channel.inserts,
                &instrument.channel.insert_order,
            )?;
        }
        for bus in &self.returns {
            let mut targets = BTreeSet::new();
            for send in &bus.sends {
                if !targets.insert(send.target) {
                    return Err(DocumentError::DuplicateSend {
                        source_entity: EntityIdentity::of(bus.id),
                        target: send.target,
                    });
                }
                if !returns.contains(&send.target) {
                    return Err(DocumentError::SendRole(send.target));
                }
            }
        }
        validate_order(&self.master.effects, &self.master.effect_order)?;
        for bus in &self.returns {
            validate_order(&bus.effects, &bus.effect_order)?;
        }
        for graph in &self.note_graphs {
            graph.validate_structure()?;
        }
        for pattern in &self.patterns {
            pattern.validate_structure()?;
        }
        for clip in &self.automation_clips {
            crate::timeline::validate_lanes(&clip.lanes)?;
        }
        for placement in &self.placements {
            placement.validate_structure(&self.patterns, &self.automation_clips, &self.tracks)?;
        }
        self.transport.validate_structure()?;
        self.editor.validate_structure(&self.instruments)?;
        Ok(())
    }
}

fn walk_order(graph: &GraphDefinition, order: &[crate::identity::NodeId], walk: &mut DocumentWalk) {
    for id in order {
        walk.owned_reference(
            *id,
            EntityOwner::Entity(EntityIdentity::of(graph.id)),
            "effect.order",
        );
    }
}
pub(crate) fn validate_order(
    graph: &GraphDefinition,
    order: &[crate::identity::NodeId],
) -> Result<(), DocumentError> {
    let unique: BTreeSet<_> = order.iter().copied().collect();
    let nodes: BTreeSet<_> = graph.nodes.iter().map(|node| node.id).collect();
    if let Some(&node) = nodes.difference(&unique).next() {
        return Err(DocumentError::MissingOrderedEffect {
            graph: graph.id,
            node,
        });
    }
    if unique.len() != order.len() || unique != nodes {
        return Err(DocumentError::InsertOrder);
    }
    Ok(())
}
