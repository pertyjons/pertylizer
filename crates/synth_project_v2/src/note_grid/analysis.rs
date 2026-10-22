//! Off-thread topology analysis only. No event expansion, source admission or VM.

use super::{NoteGrid, NoteGridOutput, NoteInput, NoteSignal};
use crate::{
    document::ProjectDocument,
    identity::{GraphId, NodeId, NoteId, PatternId},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    num::NonZeroU32,
};
use thiserror::Error;

macro_rules! capacity {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[must_use]
        pub struct $name(NonZeroU32);
        impl $name {
            pub const fn get(self) -> u32 {
                self.0.get()
            }
        }
        impl TryFrom<u32> for $name {
            type Error = NoteGridAnalysisError;
            fn try_from(value: u32) -> Result<Self, Self::Error> {
                NonZeroU32::new(value)
                    .map(Self)
                    .ok_or(NoteGridAnalysisError::ZeroCapacity)
            }
        }
    };
}
capacity!(GraphNodeCapacity);
capacity!(GraphEdgeCapacity);

/// Caller-owned analysis budgets, not persisted graph fields or a declaration
/// of event-rendering capacity. An event compiler needs separate admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct NoteGridAnalysisLimits {
    pub nodes: GraphNodeCapacity,
    pub edges: GraphEdgeCapacity,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct NoteGridAnalysis {
    graph: GraphId,
    processing_order: Vec<NodeId>,
    stream_spine: Vec<NodeId>,
    external_reads: Vec<NoteGridRead>,
    active_nodes: Vec<NodeId>,
    native_external_reads: Vec<NoteGridRead>,
    seeded_input: NoteGridSeedInput,
}
impl NoteGridAnalysis {
    pub const fn seeded_input(&self) -> NoteGridSeedInput {
        self.seeded_input
    }
    /// Original conservative whole-graph view inventory, retained for V1
    /// comparison. Use native_external_reads() for native preparation.
    pub fn external_reads(&self) -> &[NoteGridRead] {
        &self.external_reads
    }
    /// Selected terminal's complete drawn dependency closure, including scalar
    /// inputs, in deterministic topological order. Source output has none.
    pub fn active_nodes(&self) -> &[NodeId] {
        &self.active_nodes
    }

    /// Conservative native non-edge note/time views for the active topology.
    /// All drawn scalar ports participate, including Script inputs its bytecode
    /// might not read; this analysis does not specialize on program or events.
    /// Random context, identity and
    /// fixed Script coefficients are separate explicit preparation inputs.
    /// Source passthrough additionally requires seeded_input() == Required.
    pub fn native_external_reads(&self) -> &[NoteGridRead] {
        &self.native_external_reads
    }

    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub fn processing_order(&self) -> &[NodeId] {
        &self.processing_order
    }
    /// Only nodes reaching the explicit terminal through note-stream links.
    /// An unconnected processor head receives seeded notes after articulation,
    /// ornaments and per-note probability; a generator head
    /// generates independently. Source output has an empty spine (pass-through).
    pub fn stream_spine(&self) -> &[NodeId] {
        &self.stream_spine
    }
}
/// Non-edge note/time view classification. Each inventory declares its scope
/// and execution profile; these labels are not sampled state or admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteGridReadSource {
    /// Undecorated authored source slice, distinct from the seeded event input.
    RawNotes,
    /// Caller-supplied input after note-scope graphs, ornaments and probability.
    SeededNotes,
    /// V1-oriented view; native Arpeggiator/strum use their actual input stream.
    UpstreamPitchView,
    FinalStream,
    Tempo,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NoteGridRead {
    pub node: NodeId,
    pub source: NoteGridReadSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NoteGridSeedInput {
    Required,
    Unused,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SeededNoteSource {
    pub note: NoteId,
    pub note_graph: Option<GraphId>,
}
/// Pattern binding dependencies only. Per-note graph links are recorded, not
/// recursively executed or admitted; scope-specific event lowering is separate.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct PatternNoteGridAnalysis {
    pattern: PatternId,
    graph: Option<NoteGridAnalysis>,
    seeded_sources: Vec<SeededNoteSource>,
}
impl PatternNoteGridAnalysis {
    pub const fn pattern(&self) -> PatternId {
        self.pattern
    }
    pub const fn graph(&self) -> Option<&NoteGridAnalysis> {
        self.graph.as_ref()
    }
    pub fn seeded_sources(&self) -> &[SeededNoteSource] {
        &self.seeded_sources
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum NoteGridAnalysisError {
    #[error("analysis capacity must be positive")]
    ZeroCapacity,
    #[error("graph {0} is not a root-pooled note graph")]
    NotNoteGraph(GraphId),
    #[error("pattern {0} is not declared")]
    MissingPattern(PatternId),
    #[error("selected output node {0} also has a note-stream successor")]
    OutputConsumed(NodeId),
    #[error("graph exceeds the declared analysis capacity")]
    Capacity,
    #[error("graph analysis encountered an undeclared node {0}")]
    MissingNode(NodeId),
    #[error("node {0} does not expose the requested input/output interface")]
    Port(NodeId),
    #[error("node {0} has more than one writer to the same input")]
    InputWriter(NodeId),
    #[error("node {0} has more than one note-stream successor")]
    StreamFanOut(NodeId),
    #[error("graph contains a directed dependency cycle")]
    Cycle,
}
impl ProjectDocument {
    pub fn analyze_pattern_note_graph(
        &self,
        pattern: PatternId,
        limits: NoteGridAnalysisLimits,
    ) -> Result<PatternNoteGridAnalysis, NoteGridAnalysisError> {
        let pattern = self
            .data()
            .patterns
            .iter()
            .find(|candidate| candidate.id == pattern)
            .ok_or(NoteGridAnalysisError::MissingPattern(pattern))?;
        let graph = pattern
            .note_graph
            .map(|graph| self.analyze_note_graph(graph, limits))
            .transpose()?;
        let seeded_sources = if graph
            .as_ref()
            .is_none_or(|graph| graph.seeded_input() == NoteGridSeedInput::Required)
        {
            // Hidden authored notes may own active generators/lead-in figures;
            // source dependency collection never filters them by onset/length.
            pattern
                .notes
                .iter()
                .map(|note| SeededNoteSource {
                    note: note.id,
                    note_graph: note.note_graph,
                })
                .collect()
        } else {
            vec![]
        };
        Ok(PatternNoteGridAnalysis {
            pattern: pattern.id,
            graph,
            seeded_sources,
        })
    }

    pub fn analyze_note_graph(
        &self,
        graph: GraphId,
        limits: NoteGridAnalysisLimits,
    ) -> Result<NoteGridAnalysis, NoteGridAnalysisError> {
        let graph = self
            .data()
            .note_graphs
            .iter()
            .find(|candidate| candidate.id == graph)
            .ok_or(NoteGridAnalysisError::NotNoteGraph(graph))?;
        analyze(graph, limits)
    }
}
fn analyze(
    graph: &NoteGrid,
    limits: NoteGridAnalysisLimits,
) -> Result<NoteGridAnalysis, NoteGridAnalysisError> {
    if u64::try_from(graph.nodes.len()).map_err(|_| NoteGridAnalysisError::Capacity)?
        > u64::from(limits.nodes.get())
        || u64::try_from(graph.edges.len()).map_err(|_| NoteGridAnalysisError::Capacity)?
            > u64::from(limits.edges.get())
    {
        return Err(NoteGridAnalysisError::Capacity);
    }
    let nodes: BTreeMap<_, _> = graph
        .nodes
        .iter()
        .map(|node| (node.id, &node.config))
        .collect();
    let mut incoming = BTreeMap::new();
    let mut successors = BTreeSet::new();
    let mut inputs = BTreeSet::new();
    let mut indegrees: BTreeMap<_, usize> = nodes.keys().map(|id| (*id, 0)).collect();
    let mut outgoing: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    let mut predecessors: BTreeMap<NodeId, Vec<NodeId>> = BTreeMap::new();
    for edge in &graph.edges {
        let source = nodes
            .get(&edge.from)
            .ok_or(NoteGridAnalysisError::MissingNode(edge.from))?;
        let target = nodes
            .get(&edge.to)
            .ok_or(NoteGridAnalysisError::MissingNode(edge.to))?;
        match (&edge.signal, &edge.input) {
            (NoteSignal::Notes, NoteInput::Notes) => {
                if !source.stream_output() {
                    return Err(NoteGridAnalysisError::Port(edge.from));
                }
                if !target.stream_input() {
                    return Err(NoteGridAnalysisError::Port(edge.to));
                }
                if !successors.insert(edge.from) {
                    return Err(NoteGridAnalysisError::StreamFanOut(edge.from));
                }
                incoming.insert(edge.to, edge.from);
            }
            (NoteSignal::Value | NoteSignal::Gate, NoteInput::Control(key)) => {
                if !source.value_output() {
                    return Err(NoteGridAnalysisError::Port(edge.from));
                }
                if !target.control_input(key) {
                    return Err(NoteGridAnalysisError::Port(edge.to));
                }
            }
            _ => return Err(NoteGridAnalysisError::Port(edge.to)),
        }
        if !inputs.insert((edge.to, &edge.input)) {
            return Err(NoteGridAnalysisError::InputWriter(edge.to));
        }
        let degree = indegrees
            .get_mut(&edge.to)
            .ok_or(NoteGridAnalysisError::MissingNode(edge.to))?;
        *degree += 1;
        outgoing.entry(edge.from).or_default().push(edge.to);
        predecessors.entry(edge.to).or_default().push(edge.from);
    }
    if let NoteGridOutput::Node(node) = graph.output
        && !nodes
            .get(&node)
            .ok_or(NoteGridAnalysisError::MissingNode(node))?
            .stream_output()
    {
        return Err(NoteGridAnalysisError::Port(node));
    }
    if let NoteGridOutput::Node(node) = graph.output
        && successors.contains(&node)
    {
        return Err(NoteGridAnalysisError::OutputConsumed(node));
    }
    let mut external_reads = vec![];
    for (node, config) in &nodes {
        for source in config.external_reads() {
            external_reads.push(NoteGridRead {
                node: *node,
                source,
            });
            if source == NoteGridReadSource::FinalStream
                && let NoteGridOutput::Node(terminal) = graph.output
            {
                let degree = indegrees
                    .get_mut(node)
                    .ok_or(NoteGridAnalysisError::MissingNode(*node))?;
                *degree += 1;
                outgoing.entry(terminal).or_default().push(*node);
            }
        }
    }
    let mut ready: BTreeSet<_> = indegrees
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
        .collect();
    let mut processing_order = Vec::with_capacity(nodes.len());
    while let Some(node) = ready.pop_first() {
        processing_order.push(node);
        if let Some(targets) = outgoing.get(&node) {
            for target in targets {
                let degree = indegrees
                    .get_mut(target)
                    .ok_or(NoteGridAnalysisError::MissingNode(*target))?;
                *degree = degree.checked_sub(1).ok_or(NoteGridAnalysisError::Cycle)?;
                if *degree == 0 {
                    ready.insert(*target);
                }
            }
        }
    }
    if processing_order.len() != nodes.len() {
        return Err(NoteGridAnalysisError::Cycle);
    }
    let mut stream_spine = vec![];
    if let NoteGridOutput::Node(mut node) = graph.output {
        loop {
            stream_spine.push(node);
            let Some(previous) = incoming.get(&node) else {
                break;
            };
            node = *previous;
        }
        stream_spine.reverse();
    }
    let seeded_input = if matches!(graph.output, NoteGridOutput::Source)
        || stream_spine
            .first()
            .is_some_and(|head| nodes.get(head).is_some_and(|config| config.stream_input()))
    {
        if let Some(head) = stream_spine.first() {
            external_reads.push(NoteGridRead {
                node: *head,
                source: NoteGridReadSource::SeededNotes,
            });
        }
        NoteGridSeedInput::Required
    } else {
        NoteGridSeedInput::Unused
    };
    // Drawn predecessors include both the note spine and its scalar suppliers.
    // Kahn validation above has already refused every full dependency cycle.
    let mut active = BTreeSet::new();
    let mut pending = match graph.output {
        NoteGridOutput::Node(node) => vec![node],
        NoteGridOutput::Source => vec![],
    };
    while let Some(node) = pending.pop() {
        if !active.insert(node) {
            continue;
        }
        if let Some(incoming) = predecessors.get(&node) {
            pending.extend(incoming.iter().copied());
        }
    }
    let active_nodes: Vec<_> = processing_order
        .iter()
        .copied()
        .filter(|node| active.contains(node))
        .collect();
    let mut native_external_reads = Vec::new();
    for node in &active_nodes {
        let config = nodes
            .get(node)
            .ok_or(NoteGridAnalysisError::MissingNode(*node))?;
        native_external_reads.extend(config.native_external_reads().into_iter().map(|source| {
            NoteGridRead {
                node: *node,
                source,
            }
        }));
    }
    if let Some(head) = stream_spine.first()
        && seeded_input == NoteGridSeedInput::Required
    {
        native_external_reads.push(NoteGridRead {
            node: *head,
            source: NoteGridReadSource::SeededNotes,
        });
    }
    Ok(NoteGridAnalysis {
        graph: graph.id,
        processing_order,
        stream_spine,
        external_reads,
        active_nodes,
        native_external_reads,
        seeded_input,
    })
}
