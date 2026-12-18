//! Typed native editing intents. These are neither wire nor persisted schemas.
use super::*;
use crate::{
    automation::{AbsoluteTarget, AutomationPoint, TargetOwner, TrackLaneTarget},
    document::{
        AllocationMode, AudioTap, ChannelMix, InstrumentCategory, MidiChannelSelection,
        Oversampling, PatchMetadata, ReturnSend, StealingStrategy,
    },
    graph::{GraphDefinition, GraphEndpoint},
    sampling::{KeyRange, UnitValue},
    timeline::{ClipPoint, RelativeTarget},
    tuning::TuningSelection,
    values::{AuthoredCents, GlideTime, PreviewOctave, ProjectColor, VoiceLimit},
};

mod automation;
mod instruments;
mod probes;
mod routing;

/// A new independently identified edge. Parallel edges and summed inputs are
/// retained authoring intent; structural admission is not DSP compilation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphConnection {
    pub graph: GraphId,
    pub from: GraphEndpoint,
    pub to: GraphEndpoint,
}
#[derive(Debug, Clone, PartialEq)]
pub enum GraphEdit {
    Connect(GraphConnection),
    Disconnect {
        graph: GraphId,
        edge: EdgeId,
    },
    SetOutput {
        graph: GraphId,
        output: Option<GraphEndpoint>,
    },
    SetEffectOrder {
        graph: GraphId,
        order: Vec<NodeId>,
    },
}

/// Preview proves only endpoint ownership in this captured document revision.
/// Port descriptors, signal types, cycles and resources remain compile checks.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct ConnectionPreview {
    revision: ProjectRevision,
    connection: GraphConnection,
}
impl ConnectionPreview {
    pub const fn revision(&self) -> ProjectRevision {
        self.revision
    }
    pub fn connection(&self) -> &GraphConnection {
        &self.connection
    }
}
impl ApplicationCore {
    pub fn preview_connection(
        &self,
        expected: ExpectedRevision,
        connection: GraphConnection,
    ) -> Result<ConnectionPreview, OperationDiagnostic> {
        self.owner
            .check_expected(expected)
            .map_err(revision_diagnostic)?;
        let snapshot = self.snapshot();
        validate_connection(snapshot.document().data(), &connection)
            .map_err(|error| error.at(DiagnosticPath::Candidate))?;
        Ok(ConnectionPreview {
            revision: snapshot.revision(),
            connection,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum TrackEdit {
    SetMetadata {
        track: TrackId,
        metadata: TrackMetadata,
    },
    SetMix {
        track: TrackId,
        mix: TrackPerformanceMix,
    },
    BindInstrument {
        track: TrackId,
        instrument: Option<InstrumentId>,
    },
    SetSends {
        track: TrackId,
        sends: Vec<TrackSendBinding>,
    },
    SetAutomationTarget {
        track: TrackId,
        target: Option<TargetOwner>,
    },
    SetAutomationEnabled {
        track: TrackId,
        enabled: bool,
    },
}
/// One authored instrument setting. Each edit leaves every sibling unchanged.
/// Mix, trim and sidechain belong to [`RoutingEdit`].
#[derive(Debug, Clone, PartialEq)]
pub enum InstrumentProperty {
    Name(String),
    Description(String),
    Category(InstrumentCategory),
    /// `None` removes the authored color.
    Color(Option<ProjectColor>),
    MidiChannel(MidiChannelSelection),
    KeyRange(KeyRange),
    Transpose(Transpose),
    MaxVoices(VoiceLimit),
    AllocationMode(AllocationMode),
    StealingStrategy(StealingStrategy),
    Oversampling(Oversampling),
    UnisonDetune(AuthoredCents),
    UnisonSpread(UnitValue),
    VelocityAmpSensitivity(UnitValue),
    VelocityFilterSensitivity(UnitValue),
    Tuning(TuningSelection),
    PreviewOctave(PreviewOctave),
    /// `None` follows the project's default glide.
    GlideOverride(Option<GlideTime>),
}
#[derive(Debug, Clone, PartialEq)]
pub enum InstrumentEdit {
    SetProperty {
        instrument: InstrumentId,
        property: InstrumentProperty,
    },
    /// Replace the credit and notes that travel with the instrument's patch.
    SetPatchMetadata {
        instrument: InstrumentId,
        patch: PatchId,
        metadata: PatchMetadata,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub enum RoutingEdit {
    SetChannelMix {
        instrument: InstrumentId,
        channel: ChannelId,
        mix: ChannelMix,
    },
    SetInstanceTrim {
        instrument: InstrumentId,
        trim: LinearGain,
    },
    SetPatchTrim {
        instrument: InstrumentId,
        patch: PatchId,
        trim: LinearGain,
    },
    SetSidechain {
        instrument: InstrumentId,
        tap: Option<AudioTap>,
    },
    SetMasterVolume {
        master: BusId,
        volume: LinearGain,
    },
    SetReturnMix {
        bus: BusId,
        mix: TrackPerformanceMix,
    },
    SetReturnSends {
        bus: BusId,
        sends: Vec<ReturnSend>,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutomationLaneOwner {
    Project,
    Track(TrackId),
    Pattern(PatternId),
    Clip(ClipId),
}
/// Creation has no caller-supplied lane identity. Update keeps an existing ID
/// under its original owner; changing owners requires an explicit new creation.
#[derive(Debug, Clone, PartialEq)]
pub enum AutomationLaneDraft {
    Project {
        target: AbsoluteTarget,
        points: Vec<AutomationPoint>,
    },
    Track {
        track: TrackTarget,
        target: TrackLaneTarget,
        points: Vec<AutomationPoint>,
    },
    Pattern {
        pattern: PatternId,
        target: RelativeTarget,
        points: Vec<ClipPoint>,
    },
    Clip {
        clip: ClipId,
        target: RelativeTarget,
        points: Vec<ClipPoint>,
    },
}
#[derive(Debug, Clone, PartialEq)]
pub enum AutomationEdit {
    Create(AutomationLaneDraft),
    Update {
        lane: AutomationLaneId,
        draft: AutomationLaneDraft,
    },
}

/// Ordinary deletion removes owned content only. It never silently cleans up
/// graph outputs, connections, editor intent or other non-owning references.
/// Explicit companion edits may resolve dependencies in this same transaction;
/// full final-candidate validation otherwise refuses the entire edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeleteEntity {
    Instrument(InstrumentId),
    Pattern(PatternId),
    Note {
        pattern: PatternId,
        note: NoteId,
    },
    EditorLayout(crate::identity::EditorLayoutId),
    Sample(crate::identity::SampleId),
    SampleMap(crate::identity::SampleMapId),
    Track(TrackId),
    Placement(PlacementId),
    Node {
        graph: GraphId,
        node: NodeId,
    },
    Edge {
        graph: GraphId,
        edge: EdgeId,
    },
    AutomationLane {
        owner: AutomationLaneOwner,
        lane: AutomationLaneId,
    },
}

pub(super) fn graph(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    edit: GraphEdit,
    created: &mut Vec<EntityIdentity>,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    match edit {
        GraphEdit::Connect(connection) => {
            // The base check prevents guessing an ID created earlier in an edit.
            validate_connection(base.data(), &connection)?;
            // Preview and actual admission use this exact structural policy.
            validate_connection(candidate, &connection)?;
            let id = batch.allocate()?;
            graph_mut(candidate, connection.graph)?
                .edges
                .push(crate::graph::GraphEdge {
                    id,
                    from: connection.from,
                    to: connection.to,
                });
            created.push(EntityIdentity::of(id));
            touched.insert(EditedEntity::Edge(id));
            touched.insert(EditedEntity::Graph(connection.graph));
        }
        GraphEdit::Disconnect { graph, edge } => {
            require_edge(base.data(), graph, edge)?;
            let selected = graph_mut(candidate, graph)?;
            if !selected.edges.iter().any(|value| value.id == edge) {
                return Err(EditError::Missing(EntityIdentity::of(edge)));
            }
            selected.edges.retain(|value| value.id != edge);
            touched.insert(EditedEntity::Edge(edge));
            touched.insert(EditedEntity::Graph(graph));
        }
        GraphEdit::SetOutput { graph, output } => {
            require_graph(base.data(), graph)?;
            if let Some(endpoint) = &output {
                require_node(base.data(), graph, endpoint.node)?;
                require_node(candidate, graph, endpoint.node)?;
            }
            graph_mut(candidate, graph)?.output = output;
            touched.insert(EditedEntity::Graph(graph));
        }
        GraphEdit::SetEffectOrder { graph, order } => {
            let original = base
                .data()
                .dsp_graph_captures()
                .find(|g| g.graph().id == graph)
                .ok_or(EditError::Missing(EntityIdentity::of(graph)))?;
            if original.processing_order().is_none() {
                return Err(EditError::Invalid(
                    "patch graphs do not have an effect-chain order",
                ));
            }
            for node in &order {
                require_node(base.data(), graph, *node)?;
            }
            set_order(candidate, graph, order)?;
            touched.insert(EditedEntity::Graph(graph));
        }
    }
    Ok(())
}

pub(super) fn validate_connection(
    data: &ProjectCandidate,
    connection: &GraphConnection,
) -> Result<(), EditError> {
    let graph = require_graph(data, connection.graph)?;
    validate_graph_connection(graph, &connection.from, &connection.to)
}
pub(super) fn validate_graph_connection(
    graph: &GraphDefinition,
    from: &GraphEndpoint,
    to: &GraphEndpoint,
) -> Result<(), EditError> {
    for endpoint in [from, to] {
        if !graph.nodes.iter().any(|n| n.id == endpoint.node) {
            return Err(EditError::Missing(EntityIdentity::of(endpoint.node)));
        }
    }
    Ok(())
}
pub(super) fn graph_ref(data: &ProjectCandidate, graph: GraphId) -> Option<&GraphDefinition> {
    data.dsp_graph_captures()
        .find(|g| g.graph().id == graph)
        .map(|g| g.graph())
}
fn require_graph(data: &ProjectCandidate, graph: GraphId) -> Result<&GraphDefinition, EditError> {
    graph_ref(data, graph).ok_or(EditError::Missing(EntityIdentity::of(graph)))
}
fn graph_mut(
    data: &mut ProjectCandidate,
    graph: GraphId,
) -> Result<&mut GraphDefinition, EditError> {
    data.dsp_graphs_mut()
        .find(|g| g.id == graph)
        .ok_or(EditError::Missing(EntityIdentity::of(graph)))
}
fn require_node(data: &ProjectCandidate, graph: GraphId, node: NodeId) -> Result<(), EditError> {
    if !require_graph(data, graph)?
        .nodes
        .iter()
        .any(|n| n.id == node)
    {
        return Err(EditError::Missing(EntityIdentity::of(node)));
    }
    Ok(())
}
fn require_edge(data: &ProjectCandidate, graph: GraphId, edge: EdgeId) -> Result<(), EditError> {
    if !require_graph(data, graph)?
        .edges
        .iter()
        .any(|e| e.id == edge)
    {
        return Err(EditError::Missing(EntityIdentity::of(edge)));
    }
    Ok(())
}
pub(super) fn set_order(
    data: &mut ProjectCandidate,
    graph: GraphId,
    order: Vec<NodeId>,
) -> Result<(), EditError> {
    for instrument in &mut data.instruments {
        if instrument.channel.inserts.id == graph {
            instrument.channel.insert_order = order;
            return Ok(());
        }
    }
    if data.master.effects.id == graph {
        data.master.effect_order = order;
        return Ok(());
    }
    for bus in &mut data.returns {
        if bus.effects.id == graph {
            bus.effect_order = order;
            return Ok(());
        }
    }
    Err(EditError::Missing(EntityIdentity::of(graph)))
}

pub(super) fn track(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    edit: TrackEdit,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    routing::track(candidate, base, edit, touched)
}
pub(super) fn routing(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    edit: RoutingEdit,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    routing::apply(candidate, base, edit, touched)
}
pub(super) fn instrument(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    edit: InstrumentEdit,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    instruments::apply(candidate, base, edit, touched)
}
pub(super) fn automation(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    edit: AutomationEdit,
    tracks: &[Option<TrackId>],
    created: &mut Vec<EntityIdentity>,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    automation::apply(candidate, base, batch, edit, tracks, created, touched)
}
pub(super) fn delete(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    edit: DeleteEntity,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    match edit {
        DeleteEntity::Instrument(id) => {
            if !base.data().instruments.iter().any(|i| i.id == id) {
                return Err(EditError::Missing(EntityIdentity::of(id)));
            }
            let instrument = candidate
                .instruments
                .iter()
                .find(|i| i.id == id)
                .ok_or(EditError::Missing(EntityIdentity::of(id)))?;
            touched.extend([
                EditedEntity::Instrument(id),
                EditedEntity::Patch(instrument.patch.id),
                EditedEntity::Channel(instrument.channel.id),
            ]);
            for graph in [&instrument.patch.graph, &instrument.channel.inserts] {
                touched.insert(EditedEntity::Graph(graph.id));
                touched.extend(graph.nodes.iter().map(|n| EditedEntity::Node(n.id)));
                touched.extend(graph.edges.iter().map(|e| EditedEntity::Edge(e.id)));
            }
            candidate.instruments.retain(|i| i.id != id);
        }
        DeleteEntity::Pattern(id) => {
            if !base.data().patterns.iter().any(|p| p.id == id) {
                return Err(EditError::Missing(EntityIdentity::of(id)));
            }
            let pattern = candidate
                .patterns
                .iter()
                .find(|p| p.id == id)
                .ok_or(EditError::Missing(EntityIdentity::of(id)))?;
            touched.insert(EditedEntity::Pattern(id));
            touched.extend(pattern.notes.iter().map(|n| EditedEntity::Note(n.id)));
            touched.extend(pattern.automation.iter().map(|l| EditedEntity::Lane(l.id)));
            candidate.patterns.retain(|p| p.id != id);
        }
        DeleteEntity::Note { pattern, note } => {
            if !base
                .data()
                .patterns
                .iter()
                .any(|p| p.id == pattern && p.notes.iter().any(|n| n.id == note))
            {
                return Err(EditError::Missing(EntityIdentity::of(note)));
            }
            let pattern = candidate
                .patterns
                .iter_mut()
                .find(|p| p.id == pattern)
                .ok_or(EditError::Missing(EntityIdentity::of(pattern)))?;
            if !pattern.notes.iter().any(|n| n.id == note) {
                return Err(EditError::Missing(EntityIdentity::of(note)));
            }
            pattern.notes.retain(|n| n.id != note);
            pattern.note_order.retain(|id| *id != note);
            touched.extend([EditedEntity::Note(note), EditedEntity::Pattern(pattern.id)]);
        }
        DeleteEntity::EditorLayout(id) => {
            if !base.data().editor.layouts.iter().any(|l| l.id == id) {
                return Err(EditError::Missing(EntityIdentity::of(id)));
            }
            let layout = candidate
                .editor
                .layouts
                .iter()
                .find(|l| l.id == id)
                .ok_or(EditError::Missing(EntityIdentity::of(id)))?;
            touched.insert(EditedEntity::Layout(id));
            touched.extend(layout.groups.iter().map(|g| EditedEntity::Group(g.id)));
            candidate.editor.layouts.retain(|l| l.id != id);
        }

        DeleteEntity::Sample(id) => {
            if !base.data().sampling.samples().iter().any(|s| s.id() == id)
                || !candidate.sampling.samples().iter().any(|s| s.id() == id)
            {
                return Err(EditError::Missing(EntityIdentity::of(id)));
            }
            candidate.sampling = crate::sampling::SamplingData::new(
                candidate
                    .sampling
                    .samples()
                    .iter()
                    .filter(|s| s.id() != id)
                    .cloned()
                    .collect(),
                candidate.sampling.maps().to_vec(),
            )
            .map_err(|_| EditError::Invalid("invalid sample deletion"))?;
            touched.insert(EditedEntity::Sample(id));
        }
        DeleteEntity::SampleMap(id) => {
            if !base.data().sampling.maps().iter().any(|m| m.id() == id) {
                return Err(EditError::Missing(EntityIdentity::of(id)));
            }
            let map = candidate
                .sampling
                .maps()
                .iter()
                .find(|m| m.id() == id)
                .ok_or(EditError::Missing(EntityIdentity::of(id)))?;
            touched.extend(map.zones().iter().map(|z| EditedEntity::SampleZone(z.id())));
            candidate.sampling = crate::sampling::SamplingData::new(
                candidate.sampling.samples().to_vec(),
                candidate
                    .sampling
                    .maps()
                    .iter()
                    .filter(|m| m.id() != id)
                    .cloned()
                    .collect(),
            )
            .map_err(|_| EditError::Invalid("invalid sample map deletion"))?;
            touched.insert(EditedEntity::SampleMap(id));
        }

        DeleteEntity::Track(id) => {
            require_track(base.data(), id)?;
            let track = require_track(candidate, id)?;
            for lane in track_lanes(track) {
                touched.insert(EditedEntity::Lane(lane.id));
            }
            candidate.tracks.retain(|value| value.id() != id);
            touched.insert(EditedEntity::Track(id));
        }
        DeleteEntity::Placement(id) => {
            if !base.data().placements.iter().any(|p| p.id() == id)
                || !candidate.placements.iter().any(|p| p.id() == id)
            {
                return Err(EditError::Missing(EntityIdentity::of(id)));
            }
            candidate.placements.retain(|p| p.id() != id);
            touched.insert(EditedEntity::Placement(id));
        }
        DeleteEntity::Node { graph, node } => {
            require_node(base.data(), graph, node)?;
            require_node(candidate, graph, node)?;
            graph_mut(candidate, graph)?.nodes.retain(|n| n.id != node);
            touched.insert(EditedEntity::Node(node));
            touched.insert(EditedEntity::Graph(graph));
        }
        DeleteEntity::Edge { graph, edge } => {
            require_edge(base.data(), graph, edge)?;
            require_edge(candidate, graph, edge)?;
            graph_mut(candidate, graph)?.edges.retain(|e| e.id != edge);
            touched.insert(EditedEntity::Edge(edge));
            touched.insert(EditedEntity::Graph(graph));
        }
        DeleteEntity::AutomationLane { owner, lane } => {
            automation::delete(candidate, base, owner, lane, touched)?;
        }
    }
    Ok(())
}
fn require_track(data: &ProjectCandidate, id: TrackId) -> Result<&Track, EditError> {
    data.tracks
        .iter()
        .find(|t| t.id() == id)
        .ok_or(EditError::Missing(EntityIdentity::of(id)))
}
fn track_lanes(track: &Track) -> &[crate::automation::TrackAutomationLane] {
    match track {
        Track::Instrument(t) => &t.automation,
        Track::Automation(t) => &t.automation,
    }
}
pub(super) use probes::{changed, compile_impact, present};

pub(super) fn note_pitch(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    pattern: PatternId,
    note: NoteId,
    pitch: synth_core_v2::MidiNote,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    let original = base
        .data()
        .patterns
        .iter()
        .find(|p| p.id == pattern)
        .ok_or(EditError::Missing(EntityIdentity::of(pattern)))?;
    if !original.notes.iter().any(|n| n.id == note) {
        return Err(EditError::Missing(EntityIdentity::of(note)));
    }
    let selected = candidate
        .patterns
        .iter_mut()
        .find(|p| p.id == pattern)
        .ok_or(EditError::Missing(EntityIdentity::of(pattern)))?;
    selected
        .notes
        .iter_mut()
        .find(|n| n.id == note)
        .ok_or(EditError::Missing(EntityIdentity::of(note)))?
        .pitch = pitch;
    touched.insert(EditedEntity::Note(note));
    Ok(())
}

pub(super) fn validate_track_draft(
    base: &ProjectDocument,
    draft: &CreateTrack,
) -> Result<(), EditError> {
    match draft {
        CreateTrack::Instrument {
            instrument, sends, ..
        } => {
            if let Some(id) = instrument {
                routing::require_target(base.data(), &TargetOwner::Instance(*id))?;
            }
            for send in sends {
                routing::require_return(base.data(), send.target)?;
            }
        }
        CreateTrack::Automation { target, .. } => {
            if let Some(target) = target {
                routing::require_target(base.data(), target)?;
            }
        }
    }
    Ok(())
}
