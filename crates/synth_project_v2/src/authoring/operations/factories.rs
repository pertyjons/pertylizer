//! Typed authoring factories. Local positions select newly minted records only.
use super::*;
use crate::{
    document::{
        ChannelMix, ChannelStrip, InstrumentCategory, InstrumentInstance, PatchDefinition,
        PatchMetadata, PerformanceSettings,
    },
    graph::{GraphDefinition, GraphEdge, GraphEndpoint, GraphNode},
    notes::{ClipTick, Note, NoteExpression, NoteGlide, NoteVelocity, Ornament},
    patterns::{ClipLength, Pattern},
    script_bindings::ScriptBindingTable,
    script_parameters::ScriptParameterState,
    scripts::{ScriptDefinition, ScriptDomain, ScriptSourceText},
    values::{ParameterKey, PortKey, ProjectColor},
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryEndpoint {
    pub node: FactoryNodePosition,
    pub port: PortKey,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryConnection {
    pub from: FactoryEndpoint,
    pub to: FactoryEndpoint,
}
#[derive(Debug, Clone, PartialEq)]
pub struct NodeDraft {
    pub description: String,
    pub factory: NativeNodeFactory,
}
#[derive(Debug, Clone, PartialEq)]
pub struct GraphDraft {
    pub nodes: Vec<NodeDraft>,
    pub connections: Vec<FactoryConnection>,
    pub output: Option<FactoryEndpoint>,
}

/// Every sampler voice field, separate from the qualified map reference.
#[derive(Debug, Clone, PartialEq)]
pub struct SamplerParameters {
    pub pitch_tracking: bool,
    pub level: LinearGain,
    pub play_mode: crate::choices::SamplerPlayMode,
    pub direction: crate::choices::PlayDirection,
    pub velocity_sensitivity: crate::sampling::UnitValue,
    pub fine_tune: crate::values::AuthoredCents,
    pub start_offset: crate::sampling::UnitValue,
}
macro_rules! native_factories {
    ($($variant:ident($definition:ty)),* $(,)?) => {
        /// Factory payloads never contain caller-supplied creation identities.
        /// A Mod Matrix is created empty: its routes are set by field edits,
        /// which the document's reference rules check. Factories for hosted
        /// modules or references remain a separate scope.
        #[derive(Debug, Clone, PartialEq)]
        pub enum NativeNodeFactory {
            $($variant($definition),)*
            Mseg(Box<crate::native::MsegDefinition>),
            ModMatrix(crate::choices::ModMatrixGridSize),
            Sampler {map:SampleMapTarget,parameters:SamplerParameters},
            Script { domain: ScriptDomain, source: ScriptSourceText, reserve_names: Vec<ParameterKey> },
        }
        impl NativeNodeFactory {
            pub(super) fn create(self, base: &ProjectDocument, batch: &mut AllocationBatch, created: &mut Vec<EntityIdentity>, samples:&samples::SampleState) -> Result<NodeDefinition,EditError> {
                Ok(match self {
                    $(Self::$variant(config) => NodeDefinition::$variant(config),)*
                    Self::Mseg(config)=>NodeDefinition::Mseg(*config),
                    Self::ModMatrix(grid_size)=>NodeDefinition::ModMatrix(Box::new(crate::mod_matrix::ModMatrixDefinition::empty(grid_size))),
                    Self::Sampler {map,parameters} => {
                        let map=samples.resolve_map(base,map)?;
                        let SamplerParameters {pitch_tracking,level,play_mode,direction,velocity_sensitivity,fine_tune,start_offset}=parameters;
                        NodeDefinition::Sampler(crate::graph::SamplerDefinition {map,pitch_tracking,level,play_mode,direction,velocity_sensitivity,fine_tune,start_offset})
                    }
                    Self::Script {domain,source,reserve_names} => {
                        let state = batch.allocate()?;
                        let definition = ScriptDefinition::new(domain,source.clone(),state,ScriptParameterState::empty(),ScriptBindingTable::empty())
                            .stage_source(source,reserve_names)?;
                        created.push(EntityIdentity::of(state));
                        NodeDefinition::Script(definition)
                    }
                })
            }
        }
    };
}
native_factories! {
    Oscillator(crate::graph::OscillatorDefinition), Amplifier(crate::graph::AmplifierDefinition),
    LevelMeter(crate::native::LevelMeterDefinition), Oscilloscope(crate::native::OscilloscopeDefinition),
    SignalMonitor(crate::native::SignalMonitorDefinition), SpectrumAnalyzer(crate::native::SpectrumAnalyzerDefinition),
    AudioInput(crate::native::AudioInputDefinition), Chorus(crate::native::ChorusDefinition),
    Compressor(crate::native::CompressorDefinition), Delay(crate::native::DelayDefinition),
    Waveshaper(crate::native::WaveshaperDefinition),
    Phaser(crate::native::PhaserDefinition),
    Univibe(crate::native::UnivibeDefinition),
    Flanger(crate::native::FlangerDefinition),
    EnsembleChorus(crate::native::EnsembleChorusDefinition),
    TransientShaper(crate::native::TransientShaperDefinition),
    CrossoverSplitter(crate::native::CrossoverSplitterDefinition),
    FrequencyShifter(crate::native::FrequencyShifterDefinition),
    ModalResonator(crate::native::ModalResonatorDefinition),
    BbdDelay(crate::native::BbdDelayDefinition),
    ReverseGateReverb(crate::native::ReverseGateReverbDefinition),
    GranularFx(crate::native::GranularFxDefinition),
    ShimmerReverb(crate::native::ShimmerReverbDefinition),
    Vocoder(crate::native::VocoderDefinition),
    SubOscillator(crate::native::SubOscillatorDefinition),
    AdditiveOsc(crate::native::AdditiveOscDefinition),
    AmFormant(crate::native::AmFormantDefinition),
    MechanicalNoise(crate::native::MechanicalNoiseDefinition),
    RingMod(crate::native::RingModDefinition),
    LadderFilter(crate::native::LadderFilterDefinition),
    FormantFilter(crate::native::FormantFilterDefinition),
    BodyResonance(crate::native::BodyResonanceDefinition),
    EnvelopeFollower(crate::native::EnvelopeFollowerDefinition),
    DriftGenerator(crate::native::DriftGeneratorDefinition),
    BeatDetector(crate::native::BeatDetectorDefinition),
    ChaoticOsc(crate::native::ChaoticOscDefinition),
    Convolver(crate::native::ConvolverDefinition),
    Euclidean(crate::native::EuclideanDefinition),
    Fof(crate::native::FofDefinition),
    Fooglers(crate::native::FooglersDefinition),
    FractalOsc(crate::native::FractalOscDefinition),
    GranularOsc(crate::native::GranularOscDefinition),
    KeyboardPanner(crate::native::KeyboardPannerDefinition),
    KineticModulator(crate::native::KineticModulatorDefinition),
    LaSynth(crate::native::LaSynthDefinition),
    MathOscillator(crate::native::MathOscillatorDefinition),
    PadSynth(crate::native::PadSynthDefinition),
    PhaseVocoder(crate::native::PhaseVocoderDefinition),
    PitchTracker(crate::native::PitchTrackerDefinition),
    RandomGates(crate::native::RandomGatesDefinition),
    SidOscillator(crate::native::SidOscillatorDefinition),
    SpatialPanner(crate::native::SpatialPannerDefinition),
    SpectralBlur(crate::native::SpectralBlurDefinition),
    TuringMachine(crate::native::TuringMachineDefinition),
    VectorMixer(crate::native::VectorMixerDefinition),
    VocalTract(crate::native::VocalTractDefinition),
    VoiceSynth(crate::native::VoiceSynthDefinition),
    MidSide(crate::native::MidSideDefinition),
    TiltEq(crate::native::TiltEqDefinition),
    Distortion(crate::native::DistortionDefinition), Envelope(crate::native::EnvelopeDefinition),
    Eq(crate::native::EqDefinition), Filter(crate::native::FilterDefinition), Lfo(crate::native::LfoDefinition),
    Limiter(crate::native::LimiterDefinition), Mixer(crate::native::MixerDefinition),
    Noise(crate::native::NoiseDefinition), Reverb(crate::native::ReverbDefinition), StereoOutput(crate::native::StereoOutputDefinition),
    WavetableOscillator(crate::native::WavetableOscillatorDefinition),
}
#[derive(Debug, Clone, PartialEq)]
pub struct PatchDraft {
    pub metadata: PatchMetadata,
    pub output_trim: LinearGain,
    pub graph: GraphDraft,
}
#[derive(Debug, Clone, PartialEq)]
pub struct ChannelDraft {
    pub mix: ChannelMix,
    pub graph: GraphDraft,
    pub order: Vec<FactoryNodePosition>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct BoundTrackDraft {
    pub metadata: TrackMetadata,
    pub mix: TrackPerformanceMix,
    pub sends: Vec<TrackSendBinding>,
}
/// Creates a fresh owned instrument tree on every admission, optionally with a
/// fresh bound track. Graph endpoints and effect order use local factory positions.
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentDraft {
    pub name: String,
    pub description: String,
    pub category: InstrumentCategory,
    pub color: Option<ProjectColor>,
    pub performance: PerformanceSettings,
    pub trim: LinearGain,
    pub patch: PatchDraft,
    pub channel: ChannelDraft,
    pub track: Option<BoundTrackDraft>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct NoteDraft {
    pub start: ClipTick,
    pub duration: Option<TickSpan>,
    pub pitch: synth_core_v2::MidiNote,
    pub velocity: NoteVelocity,
    pub legato: bool,
    pub glide: Option<NoteGlide>,
    pub expression: Option<NoteExpression>,
    pub ornament: Option<Ornament>,
    pub note_graph: Option<GraphId>,
}
#[derive(Debug, Clone, PartialEq)]
pub struct PatternDraft {
    pub name: String,
    pub description: String,
    pub length: ClipLength,
    pub note_graph: Option<GraphId>,
    pub notes: Vec<NoteDraft>,
}
/// Existing IDs require the captured base; local positions require an earlier
/// successful pattern factory in the same atomic edit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternTarget {
    Existing(PatternId),
    CreatedBy(OperationPosition),
}

pub(super) struct InstrumentOutput {
    pub id: InstrumentId,
    pub patch: GraphId,
    pub channel: GraphId,
    pub patch_nodes: Vec<NodeId>,
    pub channel_nodes: Vec<NodeId>,
}
impl InstrumentOutput {
    pub fn capture(instrument: &InstrumentInstance) -> Self {
        Self {
            id: instrument.id,
            patch: instrument.patch.graph.id,
            channel: instrument.channel.inserts.id,
            patch_nodes: instrument.patch.graph.nodes.iter().map(|n| n.id).collect(),
            channel_nodes: instrument
                .channel
                .inserts
                .nodes
                .iter()
                .map(|n| n.id)
                .collect(),
        }
    }
}
pub(super) struct FactoryState {
    patterns: Vec<Option<PatternId>>,
    pending_pattern: Option<PatternId>,
    pub(super) instruments: Vec<Option<InstrumentOutput>>,
    pub(super) pending_instrument: Option<InstrumentOutput>,
    pub(super) nodes: Vec<Option<(GraphId, NodeId)>>,
    pub(super) pending_node: Option<(GraphId, NodeId)>,
}
impl FactoryState {
    pub fn new() -> Self {
        Self {
            patterns: vec![],
            pending_pattern: None,
            instruments: vec![],
            pending_instrument: None,
            nodes: vec![],
            pending_node: None,
        }
    }
    pub fn finish_step(&mut self) {
        self.patterns.push(self.pending_pattern.take());
        self.instruments.push(self.pending_instrument.take());
        self.nodes.push(self.pending_node.take());
    }
    pub fn pattern(
        &self,
        base: &ProjectDocument,
        target: PatternTarget,
    ) -> Result<PatternId, EditError> {
        match target {
            PatternTarget::Existing(id) => {
                if !base.data().patterns.iter().any(|p| p.id == id) {
                    return Err(EditError::Missing(EntityIdentity::of(id)));
                }
                Ok(id)
            }
            PatternTarget::CreatedBy(position) => self
                .patterns
                .get(position.get())
                .copied()
                .flatten()
                .ok_or(EditError::Invalid(
                    "pattern dependency must name an earlier pattern factory",
                )),
        }
    }
    pub fn create_pattern(
        &mut self,
        candidate: &mut ProjectCandidate,
        base: &ProjectDocument,
        batch: &mut AllocationBatch,
        draft: PatternDraft,
        effects: &mut FactoryEffects<'_>,
    ) -> Result<(), EditError> {
        require_note_graph(base, draft.note_graph)?;
        let id = batch.allocate()?;
        let notes = draft
            .notes
            .into_iter()
            .map(|n| create_note(base, batch, n, effects))
            .collect::<Result<Vec<_>, _>>()?;
        let note_order = notes.iter().map(|n| n.id).collect();
        candidate.patterns.push(Pattern {
            id,
            name: draft.name,
            description: draft.description,
            length: draft.length,
            notes,
            note_order,
            node_slots: vec![],
            automation: vec![],
            note_graph: draft.note_graph,
        });
        effects.created.push(EntityIdentity::of(id));
        effects.touched.insert(EditedEntity::Pattern(id));
        self.pending_pattern = Some(id);
        Ok(())
    }
}
pub(super) struct FactoryEffects<'a> {
    pub created: &'a mut Vec<EntityIdentity>,
    pub touched: &'a mut BTreeSet<EditedEntity>,
    pub samples: &'a samples::SampleState,
}
fn require_note_graph(base: &ProjectDocument, graph: Option<GraphId>) -> Result<(), EditError> {
    if let Some(id) = graph
        && !base.data().note_graphs.iter().any(|g| g.id == id)
    {
        return Err(EditError::Missing(EntityIdentity::of(id)));
    }
    Ok(())
}
fn create_note(
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    draft: NoteDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<Note, EditError> {
    require_note_graph(base, draft.note_graph)?;
    let id = batch.allocate()?;
    let NoteDraft {
        start,
        duration,
        pitch,
        velocity,
        legato,
        glide,
        expression,
        ornament,
        note_graph,
    } = draft;
    effects.created.push(EntityIdentity::of(id));
    effects.touched.insert(EditedEntity::Note(id));
    Ok(Note {
        id,
        start,
        duration,
        pitch,
        velocity,
        legato,
        glide,
        expression,
        ornament,
        note_graph,
    })
}
fn create_node(
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    draft: NodeDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<GraphNode, EditError> {
    let id = batch.allocate()?;
    let definition = draft
        .factory
        .create(base, batch, effects.created, effects.samples)?;
    effects.created.push(EntityIdentity::of(id));
    effects.touched.insert(EditedEntity::Node(id));
    Ok(GraphNode {
        id,
        description: draft.description,
        definition,
    })
}
fn endpoint(endpoint: FactoryEndpoint, nodes: &[GraphNode]) -> Result<GraphEndpoint, EditError> {
    let node = nodes.get(endpoint.node.get()).ok_or(EditError::Invalid(
        "factory endpoint references an unavailable local node",
    ))?;
    Ok(GraphEndpoint {
        node: node.id,
        port: endpoint.port,
    })
}
fn create_graph(
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    draft: GraphDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<GraphDefinition, EditError> {
    let id = batch.allocate()?;
    effects.created.push(EntityIdentity::of(id));
    graph_content(base, batch, id, draft, effects)
}
fn graph_content(
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    id: GraphId,
    draft: GraphDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<GraphDefinition, EditError> {
    let nodes = draft
        .nodes
        .into_iter()
        .map(|n| create_node(base, batch, n, effects))
        .collect::<Result<Vec<_>, _>>()?;
    let mut edges = vec![];
    for connection in draft.connections {
        let edge = batch.allocate()?;
        edges.push(GraphEdge {
            id: edge,
            from: endpoint(connection.from, &nodes)?,
            to: endpoint(connection.to, &nodes)?,
        });
        effects.created.push(EntityIdentity::of(edge));
        effects.touched.insert(EditedEntity::Edge(edge));
    }
    let output = draft.output.map(|e| endpoint(e, &nodes)).transpose()?;
    effects.touched.insert(EditedEntity::Graph(id));
    let graph = GraphDefinition {
        id,
        nodes,
        edges,
        output,
    };
    for edge in &graph.edges {
        edits::validate_graph_connection(&graph, &edge.from, &edge.to)?;
    }
    Ok(graph)
}

pub(super) fn instrument(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    draft: InstrumentDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<Option<TrackId>, EditError> {
    if let crate::tuning::TuningSelection::Definition { tuning } = draft.performance.tuning {
        base.identity_table()
            .map_err(|_| EditError::Invalid("invalid captured base"))?
            .require(tuning)
            .map_err(|_| EditError::Missing(EntityIdentity::of(tuning)))?;
    }
    if let Some(tap) = draft.performance.sidechain {
        let identity = match tap.owner {
            crate::document::AudioTapOwner::Channel(id) => EntityIdentity::of(id),
            crate::document::AudioTapOwner::Bus(id) => EntityIdentity::of(id),
        };
        if !base
            .identity_table()
            .map_err(|_| EditError::Invalid("invalid captured base"))?
            .identities()
            .any(|id| id == identity)
        {
            return Err(EditError::Missing(identity));
        }
    }
    let id = batch.allocate()?;
    let patch_id = batch.allocate()?;
    let channel_id = batch.allocate()?;
    let graph = create_graph(base, batch, draft.patch.graph, effects)?;
    let inserts = create_graph(base, batch, draft.channel.graph, effects)?;
    let order = draft
        .channel
        .order
        .into_iter()
        .map(|p| {
            inserts
                .nodes
                .get(p.get())
                .map(|n| n.id)
                .ok_or(EditError::Invalid(
                    "effect order references an unavailable local node",
                ))
        })
        .collect::<Result<Vec<_>, _>>()?;
    candidate.instruments.push(InstrumentInstance {
        id,
        name: draft.name,
        description: draft.description,
        category: draft.category,
        color: draft.color,
        performance: draft.performance,
        trim: draft.trim,
        patch: PatchDefinition {
            id: patch_id,
            metadata: draft.patch.metadata,
            graph,
            output_trim: draft.patch.output_trim,
        },
        channel: ChannelStrip {
            id: channel_id,
            mix: draft.channel.mix,
            inserts,
            insert_order: order,
        },
    });
    effects.created.extend([
        EntityIdentity::of(id),
        EntityIdentity::of(patch_id),
        EntityIdentity::of(channel_id),
    ]);
    effects.touched.extend([
        EditedEntity::Instrument(id),
        EditedEntity::Patch(patch_id),
        EditedEntity::Channel(channel_id),
    ]);
    if let Some(track) = draft.track {
        for send in &track.sends {
            if !base.data().returns.iter().any(|b| b.id == send.target) {
                return Err(EditError::Missing(EntityIdentity::of(send.target)));
            }
        }
        let track_id = batch.allocate()?;
        candidate.tracks.push(Track::Instrument(InstrumentTrack {
            id: track_id,
            metadata: track.metadata,
            instrument: Some(id),
            mix: track.mix,
            sends: track.sends,
            automation: vec![],
        }));
        effects.created.push(EntityIdentity::of(track_id));
        effects.touched.insert(EditedEntity::Track(track_id));
        Ok(Some(track_id))
    } else {
        Ok(None)
    }
}
pub(super) fn add_node(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    graph: GraphId,
    draft: NodeDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<NodeId, EditError> {
    let node = create_node(base, batch, draft, effects)?;
    let id = node.id;
    candidate
        .dsp_graphs_mut()
        .find(|g| g.id == graph)
        .ok_or(EditError::Missing(EntityIdentity::of(graph)))?
        .nodes
        .push(node);
    // Adding a node to an ordered effect graph explicitly appends it to order.
    if candidate.master.effects.id == graph {
        candidate.master.effect_order.push(id);
    }
    for bus in &mut candidate.returns {
        if bus.effects.id == graph {
            bus.effect_order.push(id);
        }
    }
    for instrument in &mut candidate.instruments {
        if instrument.channel.inserts.id == graph {
            instrument.channel.insert_order.push(id);
        }
    }
    effects.touched.insert(EditedEntity::Graph(graph));
    Ok(id)
}
pub(super) fn add_note(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    pattern: PatternId,
    draft: NoteDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<(), EditError> {
    let note = create_note(base, batch, draft, effects)?;
    let pattern = candidate
        .patterns
        .iter_mut()
        .find(|p| p.id == pattern)
        .ok_or(EditError::Missing(EntityIdentity::of(pattern)))?;
    pattern.note_order.push(note.id);
    pattern.notes.push(note);
    effects.touched.insert(EditedEntity::Pattern(pattern.id));
    Ok(())
}
pub(super) fn script_source(
    candidate: &mut ProjectCandidate,
    graph: GraphId,
    node: NodeId,
    source: ScriptSourceText,
    reserve_names: Vec<ParameterKey>,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    let target = candidate
        .dsp_graphs_mut()
        .find(|g| g.id == graph)
        .and_then(|g| g.nodes.iter_mut().find(|n| n.id == node))
        .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
    let NodeDefinition::Script(definition) = &mut target.definition else {
        return Err(EditError::ParameterKind);
    };
    *definition = definition.stage_source(source, reserve_names)?;
    touched.insert(EditedEntity::Node(node));
    Ok(())
}

/// Replaces a root Script's binding table after validating every target port and
/// parameter key against the containing graph's declared node ports and parameter domains.
pub(super) fn script_bindings(
    candidate: &mut ProjectCandidate,
    graph: GraphId,
    node: NodeId,
    bindings: crate::script_bindings::ScriptBindingTable,
    touched: &mut BTreeSet<EditedEntity>,
) -> Result<(), EditError> {
    let target_graph = candidate
        .dsp_graphs_mut()
        .find(|g| g.id == graph)
        .ok_or(EditError::Missing(EntityIdentity::of(graph)))?;
    if !target_graph
        .nodes
        .iter()
        .any(|n| n.id == node && matches!(n.definition, NodeDefinition::Script(_)))
    {
        return if target_graph.nodes.iter().any(|n| n.id == node) {
            Err(EditError::ParameterKind)
        } else {
            Err(EditError::Missing(EntityIdentity::of(node)))
        };
    }
    validate_script_binding_targets_in_graph(target_graph, &bindings)?;
    let target = target_graph
        .nodes
        .iter_mut()
        .find(|n| n.id == node)
        .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
    let NodeDefinition::Script(definition) = &mut target.definition else {
        return Err(EditError::ParameterKind);
    };
    *definition = definition.with_bindings(bindings);
    touched.insert(EditedEntity::Node(node));
    Ok(())
}

fn validate_script_binding_targets_in_graph(
    graph: &GraphDefinition,
    bindings: &crate::script_bindings::ScriptBindingTable,
) -> Result<(), EditError> {
    use crate::authoring::{parameter_domains, parameter_fields::ParameterOwner};
    use crate::script_bindings::{ScriptBindingTarget, ScriptParameterAddress};

    for row in bindings.rows() {
        match &row.target {
            ScriptBindingTarget::Constant(_) => {}
            ScriptBindingTarget::Signal { node, port } => {
                let target_node = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == *node)
                    .ok_or(EditError::Missing(EntityIdentity::of(*node)))?;
                if !is_valid_script_output_port(&target_node.definition, port.as_str(), false) {
                    return Err(EditError::Invalid(
                        "script binding target port does not exist as an output on target node",
                    ));
                }
            }
            ScriptBindingTarget::AudioSignal { node, port, .. } => {
                let target_node = graph
                    .nodes
                    .iter()
                    .find(|n| n.id == *node)
                    .ok_or(EditError::Missing(EntityIdentity::of(*node)))?;
                if !is_valid_script_output_port(&target_node.definition, port.as_str(), true) {
                    return Err(EditError::Invalid(
                        "script binding audio target port does not exist as an audio output on target node",
                    ));
                }
            }
            ScriptBindingTarget::Parameter { address, .. } => match address {
                ScriptParameterAddress::Script { .. } => {
                    // Validated against root and hosted Script nodes by `ScriptBindingTable::validate_in_graph`.
                }
                ScriptParameterAddress::Native { node, parameter } => {
                    let target_node = graph
                        .nodes
                        .iter()
                        .find(|n| n.id == *node)
                        .ok_or(EditError::Missing(EntityIdentity::of(*node)))?;
                    if matches!(target_node.definition, NodeDefinition::Script(_)) {
                        return Err(EditError::ParameterKind);
                    }
                    let variant = ParameterOwner::Native(&target_node.definition)
                        .variant()
                        .map_err(|_| EditError::ParameterKind)?;
                    let key = parameter.as_str();
                    let static_match = parameter_domains::fields(&variant)
                        .any(|domain| domain.path.trim_start_matches('/') == key);
                    let dynamic_match = match &target_node.definition {
                        NodeDefinition::Mseg(mseg) => is_mseg_segment_key(mseg, key),
                        NodeDefinition::ModMatrix(matrix) => {
                            key == "grid_size" || is_mod_matrix_slot_key(matrix, key)
                        }
                        NodeDefinition::Oscillator(_) => key == "pitch",
                        _ => false,
                    };
                    if !static_match && !dynamic_match {
                        return Err(EditError::Invalid(
                            "script binding target parameter does not exist on target node",
                        ));
                    }
                }
            },
        }
    }

    Ok(())
}

fn is_valid_script_output_port(definition: &NodeDefinition, port: &str, audio_only: bool) -> bool {
    use crate::authoring::{
        parameter_fields::ParameterOwner,
        presentation::{self, PortDirection, PortType},
    };
    if let NodeDefinition::Script(script) = definition {
        return match script.domain() {
            crate::scripts::ScriptDomain::AudioMono => matches!(port, "out"),
            crate::scripts::ScriptDomain::AudioStereo => matches!(port, "out" | "out_l" | "out_r"),
            crate::scripts::ScriptDomain::Control => {
                !audio_only && matches!(port, "out" | "out1" | "out2" | "out3" | "out4")
            }
        };
    }
    if !audio_only
        && matches!(definition, NodeDefinition::KineticModulator(_))
        && matches!(port, "vel" | "acc")
    {
        return true;
    }
    let Ok(variant) = ParameterOwner::Native(definition).variant() else {
        return false;
    };
    presentation::ports(&variant).iter().any(|entry| {
        entry.direction == PortDirection::Output
            && entry.key == port
            && (!audio_only || entry.signal == PortType::Audio)
    })
}

fn is_mseg_segment_key(mseg: &crate::native::MsegDefinition, key: &str) -> bool {
    use crate::native::{MsegSegmentParameter, MsegSegmentSlot};
    let Some(rest) = key.strip_prefix("seg") else {
        return false;
    };
    let Some((slot_str, suffix)) = rest.split_once('_') else {
        return false;
    };
    let Ok(slot_num) = slot_str.parse::<u8>() else {
        return false;
    };
    if slot_num >= mseg.active_count().as_u8() {
        return false;
    }
    let Ok(slot) = MsegSegmentSlot::try_from(slot_num) else {
        return false;
    };
    let role = match suffix {
        "time" => MsegSegmentParameter::Time,
        "level" => MsegSegmentParameter::Level,
        "curve" => MsegSegmentParameter::Curve,
        _ => return false,
    };
    slot.parameter_key(role)
        .is_ok_and(|expected| expected.as_str() == key)
}

fn is_mod_matrix_slot_key(matrix: &crate::mod_matrix::ModMatrixDefinition, key: &str) -> bool {
    use crate::mod_matrix::{ModMatrixParameter, ModMatrixPosition};
    let Some(rest) = key.strip_prefix("slot_") else {
        return false;
    };
    let Some((slot_str, suffix)) = rest.split_once('_') else {
        return false;
    };
    let Ok(slot_one_based) = slot_str.parse::<u8>() else {
        return false;
    };
    let Some(slot_zero_based) = slot_one_based.checked_sub(1) else {
        return false;
    };
    if usize::from(slot_zero_based) >= matrix.grid_size().slot_count() {
        return false;
    }
    let Ok(position) = ModMatrixPosition::try_from(slot_zero_based) else {
        return false;
    };
    let role = match suffix {
        "amount" => ModMatrixParameter::Amount,
        "enabled" => ModMatrixParameter::Enabled,
        _ => return false,
    };
    position
        .parameter_key(role)
        .is_ok_and(|expected| expected.as_str() == key)
}

/// Existing structural identities survive; every replacement child is minted anew.
pub(super) fn replace_patch(
    candidate: &mut ProjectCandidate,
    base: &ProjectDocument,
    batch: &mut AllocationBatch,
    instrument: InstrumentId,
    draft: PatchDraft,
    effects: &mut FactoryEffects<'_>,
) -> Result<(), EditError> {
    let target = candidate
        .instruments
        .iter_mut()
        .find(|i| i.id == instrument)
        .ok_or(EditError::Missing(EntityIdentity::of(instrument)))?;
    let patch = &mut target.patch;
    // The caller's compound edit may not mint children and then discard them.
    // Diagnose that intent before the independent declaration census, whose
    // failures remain internal factory/audit defects.
    if patch
        .graph
        .nodes
        .iter()
        .any(|node| effects.created.contains(&EntityIdentity::of(node.id)))
        || patch
            .graph
            .edges
            .iter()
            .any(|edge| effects.created.contains(&EntityIdentity::of(edge.id)))
    {
        return Err(EditError::Invalid(
            "patch replacement cannot remove staged child creations",
        ));
    }
    effects
        .touched
        .extend(patch.graph.nodes.iter().map(|n| EditedEntity::Node(n.id)));
    effects
        .touched
        .extend(patch.graph.edges.iter().map(|e| EditedEntity::Edge(e.id)));
    let graph = graph_content(base, batch, patch.graph.id, draft.graph, effects)?;
    patch.metadata = draft.metadata;
    patch.output_trim = draft.output_trim;
    patch.graph = graph;
    effects.touched.insert(EditedEntity::Patch(patch.id));
    Ok(())
}
