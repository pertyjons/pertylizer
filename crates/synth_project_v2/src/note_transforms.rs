//! Finite Note Grid transforms, before window/admission qualification.
//! Unsupported active stages refuse; no shipping saved-input consumer is enabled.

#[cfg(test)]
use std::collections::BTreeMap;

#[path = "note_preparation_storage.rs"]
mod storage;
use storage::{FixedMap, push as push_metadata, reserve as reserve_metadata};
pub use storage::{
    NotePreparationEntries, NotePreparationStorageBytes, NotePreparationStorageQuote,
};

#[path = "note_partition.rs"]
mod partition;
pub use partition::NotePartitionStorageBytes;
use partition::SourcePartition;

#[path = "note_material_storage.rs"]
mod material_storage;
pub(crate) use material_storage::{MaterialBuffer, sort_held};
pub use material_storage::{
    NoteMaterialPathSteps, NoteMaterialStorageBytes, NoteMaterialStorageQuote,
};

#[path = "note_script_cache_storage.rs"]
mod script_storage;
pub use script_storage::{NoteScriptCacheStorageBytes, NoteScriptCacheStorageQuote};

#[path = "placement_source_storage.rs"]
mod pipeline_storage;
pub use pipeline_storage::{
    PlacementSourceStorageBytes, PlacementSourceStorageError, PlacementSourceStorageQuote,
};

use synth_core_v2::MidiNote;
use thiserror::Error;

use crate::{
    document::ProjectDocument,
    identity::{GraphId, NodeId, NoteId, PatternId, PlacementId},
    note_arpeggiator::{ArpProcessor, ArpeggiatorError},
    note_clock::{NoteClockSegmentCount, PreparedProjectNoteClock, SignedSongTick},
    note_controls::{ControlSource, NoteControlError},
    note_generation::GeneratorWindow,
    note_grid::{
        NoteGridAnalysisError, NoteGridAnalysisLimits, NoteGridConfig, NoteGridSeedInput,
        PitchClass, ScaleMask, StrumDirection,
    },
    note_placement_clock::{NoteClockBinding, PlacementNoteClockError},
    note_random::{NodeRandomDomain, NoteRandomContext},
    note_script::{NoteScriptDiagnostic, NoteScriptError, PreparedScript},
    note_sources::{
        NoteSourceCount, NoteSourceError, NoteSourceRecord, PreparedNoteSources, SelectedNoteIds,
    },
    notes::{NoteVelocity, TickSpan},
    occurrence::{
        EmissionOrdinal, EmissionRole, EmissionStep, LocalNoteTick, NoteHost, NoteOrigin,
        OccurrenceError, PlacementPass, TransportPass,
    },
    placement_source::{NoteStreamBoundary, NoteStreamRejection},
    sampling::UnitValue,
    timeline::Placement,
};

macro_rules! count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
count!(NoteMaterialCount);
count!(NoteTransformWork);

/// Caller-owned preparation budgets, not renderer capacity or byte charges.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct NoteTransformLimits {
    pub graph: NoteGridAnalysisLimits,
    pub sources: NoteSourceCount,
    pub material: NoteMaterialCount,
    pub work: NoteTransformWork,
}

/// Unfiltered transform material plus its original source intent. Probability,
/// expression execution and placement/pass window/cut laws still need lowering.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PreparedNoteTransforms {
    stream_rejections: Vec<NoteStreamRejection>,
    sources: PreparedNoteSources,
    notes: Vec<NoteSourceRecord>,
    work: NoteTransformWork,
}
impl PreparedNoteTransforms {
    pub const fn sources(&self) -> &PreparedNoteSources {
        &self.sources
    }
    pub fn notes(&self) -> &[NoteSourceRecord] {
        &self.notes
    }
    pub const fn work(&self) -> NoteTransformWork {
        self.work
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NoteTransformError {
    #[error("note preparation storage layout overflows")]
    StorageLayout,
    #[error("note preparation storage allocation refused for {0}")]
    StorageAllocation(&'static str),
    #[error("note preparation storage grant/capacity violated for {0}")]
    StorageCapacity(&'static str),
    #[error("transform placement is missing or is not a pattern placement")]
    Placement,
    #[error("transform pattern is missing")]
    Pattern,
    #[error("source material is missing authored note {note:?}")]
    SourcePartition { note: NoteId },
    #[error("source preparation failed: {0}")]
    Sources(#[from] NoteSourceError),
    #[error("graph analysis failed: {0}")]
    Analysis(#[from] NoteGridAnalysisError),
    #[error("graph {graph:?} node {node:?} has no qualified deterministic transform")]
    Unsupported { graph: GraphId, node: NodeId },
    #[error("node {node:?} requires {required:?} branches, capacity is {capacity:?}")]
    FanOut {
        node: NodeId,
        required: NoteMaterialCount,
        capacity: NoteMaterialCount,
    },
    #[error("stage {node:?} requires {required:?} material records, capacity is {capacity:?}")]
    Material {
        node: Option<NodeId>,
        required: NoteMaterialCount,
        capacity: NoteMaterialCount,
    },
    #[error("stage {node:?} exceeds transform work capacity {capacity:?}")]
    Work {
        node: Option<NodeId>,
        capacity: NoteTransformWork,
    },
    #[error("node {node:?} produces a pitch outside MIDI range for {origin:?}")]
    Pitch { node: NodeId, origin: NoteOrigin },
    #[error("node {node:?} produces an unrepresentable onset or velocity")]
    Arithmetic { node: NodeId },
    #[error("node {node:?} occurrence is invalid: {cause}")]
    Occurrence {
        node: NodeId,
        #[source]
        cause: OccurrenceError,
    },
}

struct Program<'a> {
    stages: Vec<(NodeId, &'a NoteGridConfig)>,
    controls: ControlGraph<'a>,
    generator: Option<(NodeId, &'a NoteGridConfig)>,
    requires_seeded: bool,
    scripts: Option<&'a ScriptCache<'a>>,
}

#[derive(Debug)]
pub(crate) enum ExecutionError {
    Script {
        graph: GraphId,
        node: NodeId,
        cause: NoteScriptError,
    },
    Transform(NoteTransformError),
    Arpeggiator {
        node: NodeId,
        cause: ArpeggiatorError,
    },
}
impl ExecutionError {
    fn into_transform(self) -> NoteTransformError {
        match self {
            Self::Transform(error) => error,
            Self::Script { node, .. } => NoteTransformError::Arithmetic { node },
            // Legacy entry points never enable Arpeggiator execution. Preserve
            // their exhaustive error families even if that invariant is broken.
            Self::Arpeggiator { node, .. } => NoteTransformError::Arithmetic { node },
        }
    }
}
impl From<NoteTransformError> for ExecutionError {
    fn from(value: NoteTransformError) -> Self {
        Self::Transform(value)
    }
}
impl From<NoteSourceError> for ExecutionError {
    fn from(value: NoteSourceError) -> Self {
        Self::Transform(value.into())
    }
}
impl From<NoteGridAnalysisError> for ExecutionError {
    fn from(value: NoteGridAnalysisError) -> Self {
        Self::Transform(value.into())
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ArpeggiatedNoteTransformError {
    #[error("arpeggiator input preparation failed: {0}")]
    Input(#[from] ControlledNoteTransformError),
    #[error("arpeggiator placement clock failed: {0}")]
    Clock(#[from] PlacementNoteClockError),
    #[error("note transformation failed: {0}")]
    Transform(#[from] NoteTransformError),
    #[error("arpeggiator node {node:?} failed: {cause}")]
    Arpeggiator {
        node: NodeId,
        #[source]
        cause: ArpeggiatorError,
    },
}
impl From<ExecutionError> for ArpeggiatedNoteTransformError {
    fn from(value: ExecutionError) -> Self {
        match value {
            ExecutionError::Transform(error) => Self::Transform(error),
            ExecutionError::Script { node, .. } => {
                Self::Transform(NoteTransformError::Arithmetic { node })
            }
            ExecutionError::Arpeggiator { node, cause } => Self::Arpeggiator { node, cause },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ScriptedNoteTransformError {
    #[error("scripted preparation requires an explicit authored project seed")]
    MissingProjectSeed,
    #[error("scripted transformation failed: {0}")]
    Transform(#[from] NoteTransformError),
    #[error("scripted control preparation failed: {0}")]
    Control(#[from] NoteControlError),
    #[error("scripted placement clock failed: {0}")]
    Clock(#[from] PlacementNoteClockError),
    #[error("arpeggiator node {node:?} failed: {cause}")]
    Arpeggiator {
        node: NodeId,
        #[source]
        cause: ArpeggiatorError,
    },
    #[error("graph {graph:?} Script node {node:?} failed: {cause}")]
    Script {
        graph: GraphId,
        node: NodeId,
        #[source]
        cause: NoteScriptError,
    },
}
impl From<ControlledNoteTransformError> for ScriptedNoteTransformError {
    fn from(value: ControlledNoteTransformError) -> Self {
        match value {
            ControlledNoteTransformError::MissingProjectSeed => Self::MissingProjectSeed,
            ControlledNoteTransformError::Transform(error) => Self::Transform(error),
            ControlledNoteTransformError::Control(error) => Self::Control(error),
        }
    }
}
impl From<ExecutionError> for ScriptedNoteTransformError {
    fn from(value: ExecutionError) -> Self {
        match value {
            ExecutionError::Script { graph, node, cause } => Self::Script { graph, node, cause },
            ExecutionError::Transform(error) => Self::Transform(error),
            ExecutionError::Arpeggiator { node, cause } => Self::Arpeggiator { node, cause },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PreparedScriptedNoteTransforms {
    material: PreparedSeededNoteTransforms,
    script_rejections: NoteMaterialCount,
    diagnostics: Vec<NoteScriptDiagnostic>,
}
#[must_use]
pub(crate) struct ScriptedPreparationParts {
    pub sources: PreparedNoteSources,
    pub notes: Vec<NoteSourceRecord>,
    pub work: NoteTransformWork,
    pub probability_rejections: NoteMaterialCount,
    pub script_rejections: NoteMaterialCount,
    pub diagnostics: Vec<NoteScriptDiagnostic>,
    pub stream_rejections: Vec<NoteStreamRejection>,
}
impl PreparedScriptedNoteTransforms {
    pub(crate) fn into_preparation_parts(self) -> ScriptedPreparationParts {
        let PreparedSeededNoteTransforms {
            material,
            probability_rejections,
        } = self.material;
        ScriptedPreparationParts {
            stream_rejections: material.stream_rejections,
            sources: material.sources,
            notes: material.notes,
            work: material.work,
            probability_rejections,
            script_rejections: self.script_rejections,
            diagnostics: self.diagnostics,
        }
    }

    pub fn notes(&self) -> &[NoteSourceRecord] {
        self.material.notes()
    }
    pub const fn sources(&self) -> &PreparedNoteSources {
        self.material.sources()
    }
    pub const fn work(&self) -> NoteTransformWork {
        self.material.work()
    }
    pub const fn probability_rejections(&self) -> NoteMaterialCount {
        self.material.probability_rejections()
    }
    pub const fn script_rejections(&self) -> NoteMaterialCount {
        self.script_rejections
    }
    pub fn diagnostics(&self) -> &[NoteScriptDiagnostic] {
        &self.diagnostics
    }
}

#[must_use]
pub struct CheckedImportedNoteSources {
    pub diagnostics: Vec<NoteScriptDiagnostic>,
    pub inactive_scripts: Vec<crate::note_script::InactiveNoteScript>,
}

struct ScriptCache<'a> {
    programs: FixedMap<NodeId, PreparedScript<'a>>,
    work: NoteTransformWork,
}
#[derive(Clone, Copy)]
struct ProgramCapabilities<'a> {
    seeded: bool,
    generation: bool,
    arpeggiation: bool,
    scripts: Option<&'a ScriptCache<'a>>,
}

type ControlGraph<'a> = FixedMap<NodeId, ControlSource<'a>>;
type ControlCache<'a> = FixedMap<GraphId, ControlGraph<'a>>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum NotePipelineTarget {
    Placement(PlacementId),
    Pattern {
        pattern: PatternId,
        origin: SignedSongTick,
        local_end: LocalNoteTick,
    },
}

#[derive(Clone, Copy)]
pub(crate) struct NoteTransformRequest {
    pub(crate) target: NotePipelineTarget,
    pub(crate) placement_pass: PlacementPass,
    pub(crate) transport_pass: TransportPass,
    pub(crate) window: GeneratorWindow,
    pub(crate) limits: NoteTransformLimits,
    pub(crate) clock_capacity: NoteClockSegmentCount,
    pub(crate) stream_domain: Option<GeneratorWindow>,
}

#[derive(Default)]
struct Preparation<'a> {
    stream_domain: Option<GeneratorWindow>,
    random: Option<NoteRandomContext>,
    sources: Option<PreparedNoteSources>,
    controls: Option<&'a ControlCache<'a>>,
    scripts: Option<&'a ScriptCache<'a>>,
    generation: Option<GenerationContext>,
    arpeggiation: Option<ArpeggiationContext<'a>>,
}

#[derive(Clone, Copy)]
struct ArpeggiationContext<'a> {
    binding: NoteClockBinding,
    clock: Option<&'a PreparedProjectNoteClock>,
}

#[derive(Clone, Copy)]
struct GenerationContext {
    target: NotePipelineTarget,
    placement_pass: PlacementPass,
    transport_pass: TransportPass,
    window: GeneratorWindow,
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum ControlledNoteTransformError {
    #[error("controlled note preparation requires an explicit authored project seed")]
    MissingProjectSeed,
    #[error("controlled note preparation failed: {0}")]
    Transform(#[from] NoteTransformError),
    #[error("control preparation failed: {0}")]
    Control(#[from] NoteControlError),
}

/// Seeded material is separate from the legacy unfiltered four-stage family.
/// Scalar controls and generation are selected by the preparing entry point.
/// Other expressions, Script and playback/admission qualification remain pending.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PreparedSeededNoteTransforms {
    material: PreparedNoteTransforms,
    probability_rejections: NoteMaterialCount,
}
impl PreparedSeededNoteTransforms {
    pub const fn sources(&self) -> &PreparedNoteSources {
        self.material.sources()
    }
    pub fn notes(&self) -> &[NoteSourceRecord] {
        self.material.notes()
    }
    pub const fn work(&self) -> NoteTransformWork {
        self.material.work()
    }
    pub const fn probability_rejections(&self) -> NoteMaterialCount {
        self.probability_rejections
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum SeededNoteTransformError {
    #[error("seeded note preparation requires an explicit authored project seed")]
    MissingProjectSeed,
    #[error("seeded note preparation failed: {0}")]
    Transform(#[from] NoteTransformError),
}

pub(crate) struct Ledger<'a> {
    stream_domain: Option<GeneratorWindow>,
    stream_rejections: Vec<NoteStreamRejection>,
    limits: NoteTransformLimits,
    work: NoteTransformWork,
    random: Option<NoteRandomContext>,
    probability_rejections: NoteMaterialCount,
    script_rejections: NoteMaterialCount,
    generation: Option<GenerationContext>,
    arpeggiation: Option<ArpeggiationContext<'a>>,
}
impl Ledger<'_> {
    pub(crate) const fn work_capacity(&self) -> NoteTransformWork {
        self.limits.work
    }
    pub(crate) const fn material_capacity(&self) -> NoteMaterialCount {
        self.limits.material
    }

    fn filter_stream(
        &mut self,
        notes: &mut Vec<NoteSourceRecord>,
        boundary: NoteStreamBoundary,
    ) -> Result<(), NoteTransformError> {
        let node = match boundary {
            NoteStreamBoundary::BeforeStage(node) => Some(node),
            NoteStreamBoundary::Input | NoteStreamBoundary::Output => None,
        };
        let Some(domain) = self.stream_domain else {
            return Ok(());
        };
        self.charge_work(NoteTransformWork::new(notes.len()), node)?;
        for note in notes.extract_if(.., |note| {
            note.onset() < domain.start() || note.onset() >= domain.end()
        }) {
            self.charge(node)?;
            let count =
                self.stream_rejections
                    .len()
                    .checked_add(1)
                    .ok_or(NoteTransformError::Work {
                        node,
                        capacity: self.limits.work,
                    })?;
            self.material(count, node)?;
            push_metadata(
                &mut self.stream_rejections,
                NoteStreamRejection::new(note, boundary),
                "stream rejections",
            )?;
        }
        Ok(())
    }
    fn reject(&mut self, count: usize, node: Option<NodeId>) -> Result<(), NoteTransformError> {
        let total = self.probability_rejections.get().checked_add(count).ok_or(
            NoteTransformError::Work {
                node,
                capacity: self.limits.work,
            },
        )?;
        self.probability_rejections = NoteMaterialCount::new(total);
        Ok(())
    }
    pub(crate) fn charge(&mut self, node: Option<NodeId>) -> Result<(), NoteTransformError> {
        self.charge_work(NoteTransformWork::new(1), node)
    }
    fn charge_work(
        &mut self,
        amount: NoteTransformWork,
        node: Option<NodeId>,
    ) -> Result<(), NoteTransformError> {
        let next = self
            .work
            .get()
            .checked_add(amount.get())
            .filter(|n| *n <= self.limits.work.get())
            .ok_or(NoteTransformError::Work {
                node,
                capacity: self.limits.work,
            })?;
        self.work = NoteTransformWork::new(next);
        Ok(())
    }
    fn material(&self, count: usize, node: Option<NodeId>) -> Result<(), NoteTransformError> {
        if count > self.limits.material.get() {
            return Err(NoteTransformError::Material {
                node,
                required: NoteMaterialCount::new(count),
                capacity: self.limits.material,
            });
        }
        Ok(())
    }
    pub(crate) fn emit(
        &mut self,
        out: &mut MaterialBuffer,
        note: NoteSourceRecord,
        node: Option<NodeId>,
    ) -> Result<(), NoteTransformError> {
        if let Some(node) = node
            && note.duration().is_some_and(|duration| {
                note.onset()
                    .get()
                    .checked_add(i128::from(duration.as_u64()))
                    .is_none()
            })
        {
            return Err(NoteTransformError::Arithmetic { node });
        }
        // Merge-only emissions have already passed a node emission check or
        // come directly from validated authored u64 onset/end coordinates.
        let count = out
            .len()
            .checked_add(1)
            .ok_or(NoteTransformError::Material {
                node,
                required: NoteMaterialCount::new(usize::MAX),
                capacity: self.limits.material,
            })?;
        self.material(count, node)?;
        self.charge(node)?;
        if note.occurrence().path().len()
            > NoteMaterialPathSteps::for_graph(self.limits.graph)?.get()
        {
            return Err(NoteTransformError::StorageCapacity(
                "material occurrence path",
            ));
        }
        out.push(note)
    }
}

impl ProjectDocument {
    fn resolve_target_pattern(
        &self,
        target: NotePipelineTarget,
    ) -> Result<&crate::patterns::Pattern, NoteTransformError> {
        match target {
            NotePipelineTarget::Placement(placement) => {
                let Some(Placement::Pattern(placed)) =
                    self.data().placements.iter().find(|p| p.id() == placement)
                else {
                    return Err(NoteTransformError::Placement);
                };
                self.data()
                    .patterns
                    .iter()
                    .find(|pattern| pattern.id == placed.pattern)
                    .ok_or(NoteTransformError::Placement)
            }
            NotePipelineTarget::Pattern { pattern, .. } => self
                .data()
                .patterns
                .iter()
                .find(|candidate| candidate.id == pattern)
                .ok_or(NoteTransformError::Pattern),
        }
    }

    /// Only selection/control/program metadata backings; source, topology, VM
    /// and event material need their own grants. Quotation executes no graph.
    pub fn note_preparation_storage_quote(
        &self,
        placement: PlacementId,
        limits: NoteTransformLimits,
    ) -> Result<NotePreparationStorageQuote, NoteTransformError> {
        let pattern = self.resolve_target_pattern(NotePipelineTarget::Placement(placement))?;
        NotePreparationStorageQuote::for_pattern(self, pattern, limits)
    }

    /// Finite Script, Arpeggiator and previously qualified Note Grid execution.
    /// Preserves exact unwritten fields and source intent. The finite generator
    /// window does not imply playback clipping or generated prehistory recovery.
    pub fn prepare_scripted_note_transforms(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        window: GeneratorWindow,
        limits: NoteTransformLimits,
        clock_capacity: NoteClockSegmentCount,
    ) -> Result<PreparedScriptedNoteTransforms, ScriptedNoteTransformError> {
        self.prepare_scripted_note_transforms_with_request(NoteTransformRequest {
            target: NotePipelineTarget::Placement(placement),
            placement_pass,
            transport_pass,
            window,
            limits,
            clock_capacity,
            stream_domain: None,
        })
    }
    pub(crate) fn prepare_scripted_note_transforms_with_request(
        &self,
        request: NoteTransformRequest,
    ) -> Result<PreparedScriptedNoteTransforms, ScriptedNoteTransformError> {
        let NoteTransformRequest {
            target,
            placement_pass,
            transport_pass,
            window,
            limits,
            clock_capacity,
            stream_domain,
        } = request;
        let (sources, controls, tempo_required) =
            self.prepare_generation_inputs(target, placement_pass, transport_pass, limits)?;
        let random = self.data().seed.map(NoteRandomContext::new);
        // Straight authored notes have no random operand. Preserve an absent
        // seed, while still refusing graph processing and probability gates
        // that would otherwise run without their explicit seed context.
        if random.is_none()
            && (controls.keys().next().is_some()
                || sources.raw().iter().any(|source| {
                    source
                        .expression()
                        .is_some_and(|expression| expression.probability.is_some())
                }))
        {
            return Err(ControlledNoteTransformError::MissingProjectSeed.into());
        }
        let scripts =
            self.prepare_script_cache(|| controls.keys().copied(), limits.graph, limits.work)?;
        let (binding, clock) = match target {
            NotePipelineTarget::Placement(placement) => {
                let binding = self.placement_clock_binding(placement, placement_pass)?;
                let clock = if tempo_required {
                    Some(
                        self.prepare_placement_note_clock(
                            placement,
                            placement_pass,
                            clock_capacity,
                        )?
                        .into_project_clock(),
                    )
                } else {
                    None
                };
                (NoteClockBinding::from(binding), clock)
            }
            NotePipelineTarget::Pattern {
                origin, local_end, ..
            } => {
                let binding = NoteClockBinding::for_pattern(origin);
                let _origin_point = binding.at_tick(LocalNoteTick::new(0))?;
                let _end_point = binding.at_tick(local_end)?;
                let clock = if tempo_required {
                    Some(
                        self.prepare_project_note_clock(clock_capacity)
                            .map_err(PlacementNoteClockError::from)?,
                    )
                } else {
                    None
                };
                (binding, clock)
            }
        };
        let (material, probability_rejections, script_rejections) = self
            .prepare_transform_material(
                target,
                placement_pass,
                transport_pass,
                limits,
                Preparation {
                    stream_domain,
                    random,
                    sources: Some(sources),
                    controls: Some(&controls),
                    scripts: Some(&scripts),
                    generation: Some(GenerationContext {
                        target,
                        placement_pass,
                        transport_pass,
                        window,
                    }),
                    arpeggiation: Some(ArpeggiationContext {
                        binding,
                        clock: clock.as_ref(),
                    }),
                },
            )?;
        let diagnostics = scripts.into_diagnostics()?;
        Ok(PreparedScriptedNoteTransforms {
            material: PreparedSeededNoteTransforms {
                material,
                probability_rejections,
            },
            script_rejections,
            diagnostics,
        })
    }

    pub fn check_imported_note_graph_sources<I: Iterator<Item = GraphId>>(
        &self,
        graphs: impl Fn() -> I,
        graph_limits: NoteGridAnalysisLimits,
        source_work: NoteTransformWork,
    ) -> Result<CheckedImportedNoteSources, ScriptedNoteTransformError> {
        let quote = NoteScriptCacheStorageQuote::for_iter(self, graphs(), graph_limits)?;
        let mut inactive_scripts =
            reserve_metadata(quote.program_entries().get(), "inactive scripts")?;
        for graph in graphs() {
            let analysis = self
                .analyze_note_graph(graph, graph_limits)
                .map_err(NoteTransformError::from)?;
            let data = self
                .data()
                .note_graphs
                .iter()
                .find(|g| g.id == graph)
                .ok_or(NoteTransformError::Analysis(
                    NoteGridAnalysisError::NotNoteGraph(graph),
                ))?;
            for node in &data.nodes {
                if analysis.active_nodes().contains(&node.id) && node.config.value_output() {
                    let _checked = ControlSource::prepare(graph, node.id, &node.config)?;
                }
                if matches!(node.config, NoteGridConfig::Script { .. })
                    && !analysis.stream_spine().contains(&node.id)
                {
                    push_metadata(
                        &mut inactive_scripts,
                        crate::note_script::InactiveNoteScript {
                            graph,
                            node: node.id,
                        },
                        "inactive scripts",
                    )?;
                }
            }
        }
        let cache = self.prepare_script_cache(graphs, graph_limits, source_work)?;
        let diagnostics = cache.into_diagnostics()?;
        Ok(CheckedImportedNoteSources {
            diagnostics,
            inactive_scripts,
        })
    }

    fn prepare_script_cache<I: Iterator<Item = GraphId>>(
        &self,
        graphs: impl Fn() -> I,
        graph_limits: NoteGridAnalysisLimits,
        source_work: NoteTransformWork,
    ) -> Result<ScriptCache<'_>, ScriptedNoteTransformError> {
        let quote = NoteScriptCacheStorageQuote::for_iter(self, graphs(), graph_limits)?;
        let mut cache = ScriptCache {
            programs: FixedMap::prepare(quote.program_entries(), "script cache")?,
            work: NoteTransformWork::new(0),
        };
        for graph in graphs() {
            let analysis = self
                .analyze_note_graph(graph, graph_limits)
                .map_err(NoteTransformError::from)?;
            let data = self
                .data()
                .note_graphs
                .iter()
                .find(|g| g.id == graph)
                .ok_or(NoteTransformError::Analysis(
                    NoteGridAnalysisError::NotNoteGraph(graph),
                ))?;
            for node in analysis.stream_spine() {
                let Some(NoteGridConfig::Script { source }) =
                    data.nodes.iter().find(|n| n.id == *node).map(|n| &n.config)
                else {
                    continue;
                };
                let required = cache
                    .work
                    .get()
                    .checked_add(source.len())
                    .and_then(|n| n.checked_add(1))
                    .filter(|n| *n <= source_work.get())
                    .ok_or(NoteTransformError::Work {
                        node: Some(*node),
                        capacity: source_work,
                    })?;
                cache.work = NoteTransformWork::new(required);
                let mut controls = [None; 4];
                for edge in data.edges.iter().filter(|e| e.to == *node) {
                    let crate::note_grid::NoteInput::Control(port) = &edge.input else {
                        continue;
                    };
                    let index = match port.as_str() {
                        "in1" => 0,
                        "in2" => 1,
                        "in3" => 2,
                        "in4" => 3,
                        _ => {
                            return Err(ScriptedNoteTransformError::Script {
                                graph,
                                node: *node,
                                cause: NoteScriptError::Binding,
                            });
                        }
                    };
                    let config = data
                        .nodes
                        .iter()
                        .find(|n| n.id == edge.from)
                        .map(|n| &n.config)
                        .ok_or(NoteTransformError::Analysis(
                            NoteGridAnalysisError::MissingNode(edge.from),
                        ))?;
                    let control =
                        ControlSource::prepare(graph, edge.from, config).map_err(|cause| {
                            ScriptedNoteTransformError::Script {
                                graph,
                                node: *node,
                                cause: NoteScriptError::Control(cause),
                            }
                        })?;
                    let slot =
                        controls
                            .get_mut(index)
                            .ok_or(ScriptedNoteTransformError::Script {
                                graph,
                                node: *node,
                                cause: NoteScriptError::Binding,
                            })?;
                    if slot.replace(control).is_some() {
                        return Err(ScriptedNoteTransformError::Script {
                            graph,
                            node: *node,
                            cause: NoteScriptError::Binding,
                        });
                    }
                }
                let script = PreparedScript::compile(graph, source, controls).map_err(|cause| {
                    ScriptedNoteTransformError::Script {
                        graph,
                        node: *node,
                        cause,
                    }
                })?;
                let _replaced = cache.programs.insert(*node, script)?;
            }
        }
        Ok(cache)
    }

    /// Finite actual-stream Arpeggiator execution, plus previously qualified
    /// transforms, controls and Euclidean generation. Playback/cut admission
    /// and Script are separate; all failures discard the complete preparation.
    /// Every generator is instantiated only in this finite trigger window;
    /// generated prehistory outside it is not implicitly reconstructed. Full
    /// playback dependency-window selection remains a separate compiler task.
    pub fn prepare_arpeggiated_note_transforms(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        window: GeneratorWindow,
        limits: NoteTransformLimits,
        clock_capacity: NoteClockSegmentCount,
    ) -> Result<PreparedSeededNoteTransforms, ArpeggiatedNoteTransformError> {
        let seed = self
            .data()
            .seed
            .ok_or(ControlledNoteTransformError::MissingProjectSeed)?;
        let target = NotePipelineTarget::Placement(placement);
        let (sources, controls, tempo_required) =
            self.prepare_generation_inputs(target, placement_pass, transport_pass, limits)?;
        let binding = self.placement_clock_binding(placement, placement_pass)?;
        let clock = if tempo_required {
            Some(self.prepare_placement_note_clock(placement, placement_pass, clock_capacity)?)
        } else {
            None
        };
        let (material, probability_rejections, _) = self.prepare_transform_material(
            target,
            placement_pass,
            transport_pass,
            limits,
            Preparation {
                stream_domain: None,
                random: Some(NoteRandomContext::new(seed)),
                sources: Some(sources),
                controls: Some(&controls),
                scripts: None,
                generation: Some(GenerationContext {
                    target,
                    placement_pass,
                    transport_pass,
                    window,
                }),
                arpeggiation: Some(ArpeggiationContext {
                    binding: NoteClockBinding::from(binding),
                    clock: clock.as_ref().map(|c| c.project_clock()),
                }),
            },
        )?;
        Ok(PreparedSeededNoteTransforms {
            material,
            probability_rejections,
        })
    }
    /// Execute the currently qualified deterministic transforms in note scope,
    /// then pattern scope. Bound source preparation before caching programs;
    /// preflight every active program before executing any transform.
    /// no result escapes on unsupported behavior, capacity or arithmetic failure.
    /// This deliberately does not claim full saved Note Grid compilation.
    pub fn prepare_note_transforms(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        limits: NoteTransformLimits,
    ) -> Result<PreparedNoteTransforms, NoteTransformError> {
        self.prepare_transform_material(
            NotePipelineTarget::Placement(placement),
            placement_pass,
            transport_pass,
            limits,
            Preparation::default(),
        )
        .map_err(ExecutionError::into_transform)
        .map(|(material, _, _)| material)
    }

    /// Native note-random v1 with an explicit project seed. Per-note probability
    /// gates whole articulations before note-scope processing; graph probability
    /// and Humanize use their own stable, placement-qualified node domains.
    pub fn prepare_seeded_note_transforms(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        limits: NoteTransformLimits,
    ) -> Result<PreparedSeededNoteTransforms, SeededNoteTransformError> {
        let seed = self
            .data()
            .seed
            .ok_or(SeededNoteTransformError::MissingProjectSeed)?;
        let (material, probability_rejections, _) = self
            .prepare_transform_material(
                NotePipelineTarget::Placement(placement),
                placement_pass,
                transport_pass,
                limits,
                Preparation {
                    stream_domain: None,
                    random: Some(NoteRandomContext::new(seed)),
                    ..Preparation::default()
                },
            )
            .map_err(ExecutionError::into_transform)?;
        Ok(PreparedSeededNoteTransforms {
            material,
            probability_rejections,
        })
    }

    /// Seeded preparation with qualified scalar threshold inputs. The older
    /// seeded entry retains its explicit control refusal. No window/admission
    /// or Script/StreamOnset fallback is implied by this additional capability.
    pub fn prepare_controlled_note_transforms(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        limits: NoteTransformLimits,
    ) -> Result<PreparedSeededNoteTransforms, ControlledNoteTransformError> {
        let seed = self
            .data()
            .seed
            .ok_or(ControlledNoteTransformError::MissingProjectSeed)?;
        let sources = self
            .prepare_note_sources(placement, placement_pass, transport_pass, limits.sources)
            .map_err(NoteTransformError::from)?;
        let Some(Placement::Pattern(placed)) =
            self.data().placements.iter().find(|p| p.id() == placement)
        else {
            return Err(NoteTransformError::Placement.into());
        };
        let pattern = self
            .data()
            .patterns
            .iter()
            .find(|p| p.id == placed.pattern)
            .ok_or(NoteTransformError::Placement)?;
        let quote = self.note_preparation_storage_quote(placement, limits)?;
        let mut controls = ControlCache::prepare(quote.cache_entries(), "control cache")?;
        for graph in pattern
            .note_graph
            .into_iter()
            .chain(pattern.notes.iter().filter_map(|n| n.note_graph))
        {
            if !controls.contains_key(&graph) {
                let _previous =
                    controls.insert(graph, self.prepare_control_graph(graph, limits.graph)?)?;
            }
        }
        let (material, probability_rejections, _) = self
            .prepare_transform_material(
                NotePipelineTarget::Placement(placement),
                placement_pass,
                transport_pass,
                limits,
                Preparation {
                    stream_domain: None,
                    random: Some(NoteRandomContext::new(seed)),
                    sources: Some(sources),
                    controls: Some(&controls),
                    scripts: None,
                    generation: None,
                    arpeggiation: None,
                },
            )
            .map_err(ExecutionError::into_transform)?;
        Ok(PreparedSeededNoteTransforms {
            material,
            probability_rejections,
        })
    }

    /// Finite Euclidean trigger generation plus qualified transforms/controls.
    /// The window does not clip authored material or downstream transform tails.
    pub fn prepare_generated_note_transforms(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        window: GeneratorWindow,
        limits: NoteTransformLimits,
    ) -> Result<PreparedSeededNoteTransforms, ControlledNoteTransformError> {
        let seed = self
            .data()
            .seed
            .ok_or(ControlledNoteTransformError::MissingProjectSeed)?;
        let target = NotePipelineTarget::Placement(placement);
        let (sources, controls, _) =
            self.prepare_generation_inputs(target, placement_pass, transport_pass, limits)?;
        let (material, probability_rejections, _) = self
            .prepare_transform_material(
                target,
                placement_pass,
                transport_pass,
                limits,
                Preparation {
                    stream_domain: None,
                    random: Some(NoteRandomContext::new(seed)),
                    sources: Some(sources),
                    controls: Some(&controls),
                    scripts: None,
                    generation: Some(GenerationContext {
                        target,
                        placement_pass,
                        transport_pass,
                        window,
                    }),
                    arpeggiation: None,
                },
            )
            .map_err(ExecutionError::into_transform)?;
        Ok(PreparedSeededNoteTransforms {
            material,
            probability_rejections,
        })
    }

    fn prepare_generation_inputs(
        &self,
        target: NotePipelineTarget,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        limits: NoteTransformLimits,
    ) -> Result<(PreparedNoteSources, ControlCache<'_>, bool), ControlledNoteTransformError> {
        let pattern = self.resolve_target_pattern(target)?;
        // Bound hosts before allocating graph-analysis/cache entries.
        if pattern.notes.len() > limits.sources.get() {
            return Err(NoteTransformError::Sources(NoteSourceError::Capacity {
                required: NoteSourceCount::new(pattern.notes.len()),
                capacity: limits.sources,
            })
            .into());
        }
        let quote = NotePreparationStorageQuote::for_pattern(self, pattern, limits)?;
        let pattern_requires = match pattern.note_graph {
            Some(graph) => {
                self.analyze_note_graph(graph, limits.graph)
                    .map_err(NoteTransformError::from)?
                    .seeded_input()
                    == NoteGridSeedInput::Required
            }
            None => true,
        };
        let mut selected =
            SelectedNoteIds::prepare(quote.raw_hosts()).map_err(NoteTransformError::from)?;
        if pattern_requires {
            let mut inputs = FixedMap::prepare(
                NotePreparationEntries::new(quote.raw_hosts().get()),
                "seed decisions",
            )?;
            for note in &pattern.notes {
                let required = if let Some(graph) = note.note_graph {
                    if !inputs.contains_key(&graph) {
                        let _previous = inputs.insert(
                            graph,
                            self.analyze_note_graph(graph, limits.graph)
                                .map_err(NoteTransformError::from)?
                                .seeded_input()
                                == NoteGridSeedInput::Required,
                        )?;
                    }
                    *inputs.get(&graph).ok_or(NoteTransformError::Analysis(
                        NoteGridAnalysisError::NotNoteGraph(graph),
                    ))?
                } else {
                    true
                };
                if required {
                    selected.insert(note.id).map_err(NoteTransformError::from)?;
                }
            }
        }
        let sources = match target {
            NotePipelineTarget::Placement(placement) => self.prepare_selected_sources(
                placement,
                placement_pass,
                transport_pass,
                limits.sources,
                Some(&selected),
            ),
            NotePipelineTarget::Pattern { pattern, .. } => self.prepare_selected_pattern_sources(
                pattern,
                placement_pass,
                transport_pass,
                limits.sources,
                Some(&selected),
            ),
        }
        .map_err(NoteTransformError::from)?;
        let mut controls = ControlCache::prepare(quote.cache_entries(), "control cache")?;
        let mut tempo_required = false;
        for graph in pattern.note_graph.into_iter().chain(
            pattern
                .notes
                .iter()
                .filter(|_| pattern_requires)
                .filter_map(|n| n.note_graph),
        ) {
            if !controls.contains_key(&graph) {
                let analysis = self
                    .analyze_note_graph(graph, limits.graph)
                    .map_err(NoteTransformError::from)?;
                tempo_required |= analysis
                    .native_external_reads()
                    .iter()
                    .any(|read| read.source == crate::note_grid::NoteGridReadSource::Tempo);
                let _previous =
                    controls.insert(graph, self.prepare_control_graph(graph, limits.graph)?)?;
            }
        }
        Ok((sources, controls, tempo_required))
    }

    fn prepare_control_graph(
        &self,
        graph: GraphId,
        limits: NoteGridAnalysisLimits,
    ) -> Result<ControlGraph<'_>, ControlledNoteTransformError> {
        let analysis = self
            .analyze_note_graph(graph, limits)
            .map_err(NoteTransformError::from)?;
        let graph_data = self
            .data()
            .note_graphs
            .iter()
            .find(|g| g.id == graph)
            .ok_or(NoteTransformError::Analysis(
                NoteGridAnalysisError::NotNoteGraph(graph),
            ))?;
        let mut sources = ControlGraph::prepare(
            NotePreparationEntries::new(graph_data.nodes.len()),
            "control graph",
        )?;
        for node in analysis.stream_spine() {
            if !matches!(
                graph_config(graph_data, *node)?,
                NoteGridConfig::ProbabilityGate { .. }
            ) {
                continue;
            }
            for edge in graph_data.edges.iter().filter(|edge| {
                edge.to == *node && matches!(&edge.input, crate::note_grid::NoteInput::Control(_))
            }) {
                let config = graph_config(graph_data, edge.from)?;
                let source = ControlSource::prepare(graph, edge.from, config)?;
                if sources.insert(*node, source)?.is_some() {
                    return Err(
                        NoteTransformError::Analysis(NoteGridAnalysisError::InputWriter(*node))
                            .into(),
                    );
                }
            }
        }
        Ok(sources)
    }

    fn prepare_transform_material<'a>(
        &'a self,
        target: NotePipelineTarget,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        limits: NoteTransformLimits,
        input: Preparation<'a>,
    ) -> Result<(PreparedNoteTransforms, NoteMaterialCount, NoteMaterialCount), ExecutionError>
    {
        let pattern = self.resolve_target_pattern(target)?;
        // Bound source hosts before allocating one cached program per distinct
        // bound graph, so an undersized source budget cannot first allocate
        // programs for every note in an arbitrarily large document.
        let sources = match input.sources {
            Some(sources) => sources,
            None => match target {
                NotePipelineTarget::Placement(placement) => self.prepare_note_sources(
                    placement,
                    placement_pass,
                    transport_pass,
                    limits.sources,
                )?,
                NotePipelineTarget::Pattern { pattern, .. } => self
                    .prepare_selected_pattern_sources(
                        pattern,
                        placement_pass,
                        transport_pass,
                        limits.sources,
                        None,
                    )?,
            },
        };
        let quote = NotePreparationStorageQuote::for_pattern(self, pattern, limits)?;
        let raw_onsets = prepare_raw_onsets(&sources, input.controls.is_some())?;
        let requires_seeded = if input.generation.is_some() {
            match pattern.note_graph {
                Some(graph) => {
                    self.analyze_note_graph(graph, limits.graph)?.seeded_input()
                        == NoteGridSeedInput::Required
                }
                None => true,
            }
        } else {
            true
        };
        let programs = self.prepare_program_cache(
            pattern,
            requires_seeded,
            quote.cache_entries(),
            limits.graph,
            input.controls,
            ProgramCapabilities {
                seeded: input.random.is_some(),
                generation: input.generation.is_some(),
                arpeggiation: input.arpeggiation.is_some(),
                scripts: input.scripts,
            },
        )?;
        let _material_quote = NoteMaterialStorageQuote::for_limits(limits)?;
        let mut ledger = Ledger {
            stream_domain: input.stream_domain,
            stream_rejections: reserve_metadata(
                if input.stream_domain.is_some() {
                    limits.material.get()
                } else {
                    0
                },
                "stream rejections",
            )?,
            limits,
            work: input
                .scripts
                .map_or(NoteTransformWork::new(0), |scripts| scripts.work),
            random: input.random,
            probability_rejections: NoteMaterialCount::new(0),
            script_rejections: NoteMaterialCount::new(0),
            generation: input.generation,
            arpeggiation: input.arpeggiation,
        };
        ledger.material(sources.ornamented().len(), None)?;
        let mut by_note = SourcePartition::prepare(&sources, &mut ledger)?;
        let mut seeded = MaterialBuffer::prepare(limits.material)?;
        for source in sources.raw().iter().filter(|_| requires_seeded) {
            let NoteOrigin::Authored(id) = source.occurrence().origin() else {
                return Err(NoteTransformError::Placement.into());
            };
            let program = source
                .note_graph()
                .map(|graph| {
                    programs
                        .get(&graph)
                        .ok_or(NoteGridAnalysisError::NotNoteGraph(graph))
                })
                .transpose()?;
            let mut notes = match by_note.take(id)? {
                Some(notes) => notes,
                None if program.is_some_and(|p| !p.requires_seeded) => Vec::new(),
                None => return Err(NoteTransformError::SourcePartition { note: id }.into()),
            };
            ledger.filter_stream(&mut notes, NoteStreamBoundary::Input)?;
            if let Some(random) = ledger.random {
                ledger.charge(None)?;
                if let Some(probability) = source.expression().and_then(|e| e.probability)
                    && !random
                        .note_probability(source.occurrence())
                        .keeps(probability)
                {
                    ledger.reject(notes.len(), None)?;
                    continue;
                }
            }
            if let Some(program) = program {
                notes = self.run_transforms(
                    program,
                    NoteHost::Note(id),
                    notes,
                    &mut ledger,
                    &[source.onset()],
                )?;
            }
            for note in notes {
                ledger.emit(&mut seeded, note, None)?;
            }
        }
        let seeded = seeded.finish()?;
        let notes = if let Some(graph) = pattern.note_graph {
            let program = programs
                .get(&graph)
                .ok_or(NoteGridAnalysisError::NotNoteGraph(graph))?;
            self.run_transforms(
                program,
                NoteHost::Pattern(pattern.id),
                seeded,
                &mut ledger,
                &raw_onsets,
            )?
        } else {
            seeded
        };
        Ok((
            PreparedNoteTransforms {
                stream_rejections: ledger.stream_rejections,
                sources,
                notes,
                work: ledger.work,
            },
            ledger.probability_rejections,
            ledger.script_rejections,
        ))
    }

    fn prepare_program_cache<'a>(
        &'a self,
        pattern: &crate::patterns::Pattern,
        requires_seeded: bool,
        entries: NotePreparationEntries,
        limits: NoteGridAnalysisLimits,
        controls: Option<&ControlCache<'a>>,
        capability: ProgramCapabilities<'a>,
    ) -> Result<FixedMap<GraphId, Program<'a>>, NoteTransformError> {
        let mut programs = FixedMap::prepare(entries, "program cache")?;
        for graph in pattern.note_graph.into_iter().chain(
            pattern
                .notes
                .iter()
                .filter(|_| requires_seeded)
                .filter_map(|note| note.note_graph),
        ) {
            if !programs.contains_key(&graph) {
                let _previous = programs.insert(
                    graph,
                    self.prepare_transform_program(
                        graph,
                        limits,
                        controls.and_then(|cache| cache.get(&graph)),
                        capability,
                    )?,
                )?;
            }
        }
        Ok(programs)
    }

    fn prepare_transform_program<'a>(
        &'a self,
        graph: GraphId,
        limits: NoteGridAnalysisLimits,
        controls: Option<&ControlGraph<'a>>,
        capability: ProgramCapabilities<'a>,
    ) -> Result<Program<'a>, NoteTransformError> {
        let analysis = self.analyze_note_graph(graph, limits)?;
        let graph_data = self
            .data()
            .note_graphs
            .iter()
            .find(|g| g.id == graph)
            .ok_or(NoteGridAnalysisError::NotNoteGraph(graph))?;
        let mut stages = reserve_metadata(graph_data.nodes.len(), "program stages")?;
        let mut generator = None;
        for node in analysis.stream_spine() {
            let config = graph_config(graph_data, *node)?;
            if matches!(config, NoteGridConfig::Euclidean { .. }) && capability.generation {
                generator = Some((*node, config));
                continue;
            }
            let fan_out = match config {
                NoteGridConfig::Arpeggiator(arp) if capability.arpeggiation => Some((
                    if arp.mode == crate::note_grid::ArpMode::Custom {
                        arp.custom.len()
                    } else {
                        0
                    },
                    16,
                )),
                NoteGridConfig::Script { .. }
                    if capability
                        .scripts
                        .is_some_and(|cache| cache.programs.contains_key(node)) =>
                {
                    None
                }
                NoteGridConfig::ScaleQuantize { .. } | NoteGridConfig::Delay { .. } => None,
                NoteGridConfig::Humanize { .. } if capability.seeded => None,
                NoteGridConfig::ProbabilityGate { .. }
                    if capability.seeded
                        && (controls.is_some_and(|controls| controls.contains_key(node))
                            || !graph_data.edges.iter().any(|edge| {
                                edge.to == *node
                                    && matches!(
                                        &edge.input,
                                        crate::note_grid::NoteInput::Control(_)
                                    )
                            })) =>
                {
                    None
                }
                NoteGridConfig::Chord {
                    intervals,
                    selection,
                    ..
                } => Some((selection.active_intervals(intervals).len(), 8)),
                NoteGridConfig::Ratchet { count, .. } => Some((
                    usize::try_from(count.get())
                        .map_err(|_| NoteTransformError::Arithmetic { node: *node })?,
                    16,
                )),
                _ => return Err(NoteTransformError::Unsupported { graph, node: *node }),
            };
            if let Some((required, capacity)) = fan_out
                && required > capacity
            {
                return Err(NoteTransformError::FanOut {
                    node: *node,
                    required: NoteMaterialCount::new(required),
                    capacity: NoteMaterialCount::new(capacity),
                });
            }
            push_metadata(&mut stages, (*node, config), "program stages")?;
        }
        Ok(Program {
            stages,
            controls: controls
                .map(ControlGraph::try_copy)
                .transpose()?
                .unwrap_or_else(ControlGraph::empty),
            generator,
            requires_seeded: analysis.seeded_input() == NoteGridSeedInput::Required,
            scripts: capability.scripts,
        })
    }

    fn run_transforms(
        &self,
        program: &Program<'_>,
        host: NoteHost,
        mut notes: Vec<NoteSourceRecord>,
        ledger: &mut Ledger<'_>,
        raw_onsets: &[LocalNoteTick],
    ) -> Result<Vec<NoteSourceRecord>, ExecutionError> {
        ledger.filter_stream(&mut notes, NoteStreamBoundary::Input)?;
        if let Some((node, config)) = program.generator {
            if !notes.is_empty() {
                return Err(NoteTransformError::Arithmetic { node }.into());
            }
            notes = self.generate_euclidean(node, config, host, ledger)?;
        }
        for (node, config) in &program.stages {
            let node = *node;
            ledger.filter_stream(&mut notes, NoteStreamBoundary::BeforeStage(node))?;
            if let NoteGridConfig::Arpeggiator(arp) = config {
                let arpeggiation = ledger
                    .arpeggiation
                    .ok_or(NoteTransformError::Arithmetic { node })?;
                let context = ledger
                    .generation
                    .ok_or(NoteTransformError::Arithmetic { node })?;
                let random = ledger
                    .random
                    .ok_or(NoteTransformError::Arithmetic { node })?;
                notes = ArpProcessor {
                    document: self,
                    host,
                    node,
                    binding: arpeggiation.binding,
                    clock: arpeggiation.clock,
                    random,
                }
                .render(arp, &notes, context.window, ledger)?;
                continue;
            }
            let mut out = MaterialBuffer::prepare(ledger.limits.material)?;
            for source in notes {
                ledger.charge(Some(node))?;
                match config {
                    NoteGridConfig::Script { .. } => {
                        let script = program
                            .scripts
                            .and_then(|cache| cache.programs.get(&node))
                            .ok_or(NoteTransformError::Arithmetic { node })?;
                        ledger.charge_work(script.work, Some(node))?;
                        ledger.charge_work(script.control_work(), Some(node))?;
                        let random = ledger
                            .random
                            .ok_or(NoteTransformError::Arithmetic { node })?;
                        let seed = random
                            .node_draw(
                                NodeRandomDomain::ScriptEvent,
                                source.occurrence(),
                                host,
                                node,
                                crate::note_grid::NoteRandomSeed::new(0),
                            )
                            .vm_seed();
                        match script.apply(source, raw_onsets, seed).map_err(|cause| {
                            ExecutionError::Script {
                                graph: script.graph,
                                node,
                                cause,
                            }
                        })? {
                            Some(note) => ledger.emit(&mut out, note, Some(node))?,
                            None => {
                                let count = ledger
                                    .script_rejections
                                    .get()
                                    .checked_add(1)
                                    .ok_or(NoteTransformError::Arithmetic { node })?;
                                ledger.script_rejections = NoteMaterialCount::new(count);
                            }
                        }
                    }
                    NoteGridConfig::ScaleQuantize { root, mask } => {
                        let mut note = source;
                        note.pitch = quantize(note.pitch, *root, *mask).ok_or(
                            NoteTransformError::Pitch {
                                node,
                                origin: note.occurrence().origin(),
                            },
                        )?;
                        ledger.emit(&mut out, note, Some(node))?;
                    }
                    NoteGridConfig::ProbabilityGate { probability, seed } => {
                        let probability = if let Some(control) = program.controls.get(&node) {
                            ledger.charge(Some(control.node))?;
                            control.sample(source.onset(), raw_onsets).map_err(|_| {
                                NoteTransformError::Arithmetic { node: control.node }
                            })?
                        } else {
                            *probability
                        };
                        let random = ledger
                            .random
                            .ok_or(NoteTransformError::Arithmetic { node })?;
                        let draw = random.node_draw(
                            NodeRandomDomain::GraphProbability,
                            source.occurrence(),
                            host,
                            node,
                            *seed,
                        );
                        if draw.keeps(probability) {
                            ledger.emit(&mut out, source, Some(node))?;
                        } else {
                            ledger.reject(1, Some(node))?;
                        }
                    }
                    NoteGridConfig::Humanize {
                        velocity,
                        gate,
                        seed,
                    } => {
                        let random = ledger
                            .random
                            .ok_or(NoteTransformError::Arithmetic { node })?;
                        let mut note = source;
                        if *velocity != UnitValue::MIN {
                            let factor = 1.0
                                + random
                                    .node_draw(
                                        NodeRandomDomain::HumanizeVelocity,
                                        note.occurrence(),
                                        host,
                                        node,
                                        *seed,
                                    )
                                    .bipolar()
                                    * velocity.as_normalized().as_f32();
                            let value = (note.velocity().as_unit().as_normalized().as_f32()
                                * factor)
                                .clamp(0.0, 1.0);
                            note.velocity = NoteVelocity::new(
                                UnitValue::try_from(value)
                                    .map_err(|_| NoteTransformError::Arithmetic { node })?,
                            );
                        }
                        if *gate != UnitValue::MIN
                            && let Some(duration) = note.duration()
                        {
                            let factor = 1.0
                                + random
                                    .node_draw(
                                        NodeRandomDomain::HumanizeDuration,
                                        note.occurrence(),
                                        host,
                                        node,
                                        *seed,
                                    )
                                    .bipolar()
                                    * gate.as_normalized().as_f32();
                            note.duration = Some(
                                humanized_duration(duration, factor)
                                    .ok_or(NoteTransformError::Arithmetic { node })?,
                            );
                        }
                        ledger.emit(&mut out, note, Some(node))?;
                    }
                    NoteGridConfig::Chord {
                        intervals,
                        selection,
                        strum,
                        direction,
                    } => {
                        let mut tones = [(0_usize, MidiNote::MIN); 8];
                        let active = selection.active_intervals(intervals);
                        for (ordinal, interval) in active.iter().enumerate() {
                            let midi =
                                i16::from(source.pitch().as_u8()) + i16::from(interval.get());
                            let pitch = checked_pitch(midi).ok_or(NoteTransformError::Pitch {
                                node,
                                origin: source.occurrence().origin(),
                            })?;
                            let slot = tones
                                .get_mut(ordinal)
                                .ok_or(NoteTransformError::StorageCapacity("chord tones"))?;
                            *slot = (ordinal, pitch);
                        }
                        let tones = tones
                            .get_mut(..active.len())
                            .ok_or(NoteTransformError::StorageCapacity("chord tones"))?;
                        if strum.as_u64() > 0 {
                            tones.sort_unstable_by(|a, b| {
                                (match direction {
                                    StrumDirection::Up => a.1.cmp(&b.1),
                                    StrumDirection::Down => b.1.cmp(&a.1),
                                })
                                .then(a.0.cmp(&b.0))
                            });
                        }
                        for (rank, &(ordinal, pitch)) in tones.iter().enumerate() {
                            let ordinal = u32::try_from(ordinal)
                                .map_err(|_| NoteTransformError::Arithmetic { node })?;
                            let offset = u64::try_from(rank)
                                .ok()
                                .and_then(|rank| rank.checked_mul(strum.as_u64()))
                                .ok_or(NoteTransformError::Arithmetic { node })?;
                            let mut note = self.branch(
                                &source,
                                host,
                                node,
                                EmissionRole::ChordTone(EmissionOrdinal::new(ordinal)),
                                offset,
                            )?;
                            note.pitch = pitch;
                            ledger.emit(&mut out, note, Some(node))?;
                        }
                    }
                    NoteGridConfig::Delay {
                        delay,
                        repeats,
                        feedback,
                        ..
                    } => {
                        ledger.emit(
                            &mut out,
                            source
                                .try_copy()
                                .map_err(|cause| NoteTransformError::Occurrence { node, cause })?,
                            Some(node),
                        )?;
                        let Some(delay) = delay.effective_spacing() else {
                            continue;
                        };
                        let mut factor = 1.0;
                        for ordinal in 1..=repeats.effective().get() {
                            factor *= feedback.as_normalized().as_f32();
                            let offset = delay
                                .get()
                                .checked_mul(u64::from(ordinal))
                                .ok_or(NoteTransformError::Arithmetic { node })?;
                            let mut note = self.branch(
                                &source,
                                host,
                                node,
                                EmissionRole::DelayEcho(EmissionOrdinal::new(ordinal)),
                                offset,
                            )?;
                            note.velocity = scaled_velocity(source.velocity(), factor)
                                .ok_or(NoteTransformError::Arithmetic { node })?;
                            ledger.emit(&mut out, note, Some(node))?;
                        }
                    }
                    NoteGridConfig::Ratchet {
                        step_length,
                        count,
                        decay,
                    } => {
                        let step = step_length.as_u64();
                        if step == 0 || count.get() <= 1 {
                            ledger.emit(&mut out, source, Some(node))?;
                            continue;
                        }
                        let mut factor = 1.0;
                        for ordinal in 0..count.get() {
                            let offset = step
                                .checked_mul(u64::from(ordinal))
                                .ok_or(NoteTransformError::Arithmetic { node })?;
                            let duration = if ordinal == 0 {
                                source.duration().map_or(step, |d| d.as_u64().min(step))
                            } else if let Some(duration) = source.duration() {
                                if offset >= duration.as_u64() {
                                    break;
                                }
                                (duration.as_u64() - offset).min(step)
                            } else {
                                step
                            };
                            let mut note = self.branch(
                                &source,
                                host,
                                node,
                                EmissionRole::RatchetHit(EmissionOrdinal::new(ordinal)),
                                offset,
                            )?;
                            note.duration = Some(TickSpan::new(duration));
                            note.velocity = scaled_velocity(source.velocity(), factor)
                                .ok_or(NoteTransformError::Arithmetic { node })?;
                            ledger.emit(&mut out, note, Some(node))?;
                            factor *= decay.as_normalized().as_f32();
                        }
                    }
                    _ => return Err(NoteTransformError::Arithmetic { node }.into()),
                }
            }
            notes = out.finish()?;
        }
        ledger.filter_stream(&mut notes, NoteStreamBoundary::Output)?;
        Ok(notes)
    }

    fn generate_euclidean(
        &self,
        node: NodeId,
        config: &NoteGridConfig,
        host: NoteHost,
        ledger: &mut Ledger<'_>,
    ) -> Result<Vec<NoteSourceRecord>, NoteTransformError> {
        let NoteGridConfig::Euclidean {
            steps,
            pulses,
            rotation,
            step_length,
            pitch,
            velocity,
        } = config
        else {
            return Err(NoteTransformError::Arithmetic { node });
        };
        let context = ledger
            .generation
            .ok_or(NoteTransformError::Arithmetic { node })?;
        let steps = u64::from(steps.get());
        let pulses = u64::from(pulses.get()).min(steps);
        let mut notes = MaterialBuffer::prepare(ledger.limits.material)?;
        if steps == 0 || pulses == 0 || step_length.as_u64() == 0 {
            return notes.finish();
        }
        let Some(mut tick) = context.window.first_boundary(*step_length) else {
            return notes.finish();
        };
        while tick < context.window.end() {
            ledger.charge(Some(node))?;
            let step = tick
                .get()
                .div_euclid(i128::from(step_length.as_u64()))
                .rem_euclid(i128::from(steps));
            let step = u64::try_from(step).map_err(|_| NoteTransformError::Arithmetic { node })?;
            let rotated = (step + u64::from(rotation.get()) % steps) % steps;
            // Both operands are at most u32::MAX; their product fits u64.
            if (rotated * pulses) % steps < pulses {
                let occurrence = match context.target {
                    NotePipelineTarget::Placement(placement) => self.generated_occurrence(
                        placement,
                        host,
                        node,
                        tick,
                        context.placement_pass,
                        context.transport_pass,
                    ),
                    NotePipelineTarget::Pattern { pattern, .. } => self
                        .pattern_generated_occurrence(
                            pattern,
                            host,
                            node,
                            tick,
                            context.placement_pass,
                            context.transport_pass,
                        ),
                }
                .map_err(|cause| NoteTransformError::Occurrence { node, cause })?;
                let note =
                    NoteSourceRecord::generated(occurrence, tick, *step_length, *pitch, *velocity);
                ledger.emit(&mut notes, note, Some(node))?;
            }
            let Some(next) = tick.get().checked_add(i128::from(step_length.as_u64())) else {
                break;
            };
            tick = LocalNoteTick::new(next);
        }
        notes.finish()
    }

    fn branch(
        &self,
        source: &NoteSourceRecord,
        host: NoteHost,
        node: NodeId,
        role: EmissionRole,
        offset: u64,
    ) -> Result<NoteSourceRecord, NoteTransformError> {
        let occurrence = self
            .append_note_emission(source.occurrence(), EmissionStep::Node { host, node, role })
            .map_err(|cause| NoteTransformError::Occurrence { node, cause })?;
        let mut note = source.copy_with_occurrence(occurrence);
        note.onset = LocalNoteTick::new(
            source
                .onset()
                .get()
                .checked_add(i128::from(offset))
                .ok_or(NoteTransformError::Arithmetic { node })?,
        );
        Ok(note)
    }
}

fn checked_pitch(midi: i16) -> Option<MidiNote> {
    let midi = u8::try_from(midi).ok()?;
    MidiNote::new(midi).ok()
}

fn quantize(pitch: MidiNote, root: PitchClass, mask: ScaleMask) -> Option<MidiNote> {
    let contains = |pitch: MidiNote| {
        let interval = (u16::from(pitch.as_u8()) + 12 - u16::from(root.get())) % 12;
        mask.get() & (1_u16 << interval) != 0
    };
    if mask.get() == 0 || contains(pitch) {
        return Some(pitch);
    }
    for distance in 1..=11_i16 {
        for midi in [
            i16::from(pitch.as_u8()) + distance,
            i16::from(pitch.as_u8()) - distance,
        ] {
            if let Some(candidate) = checked_pitch(midi)
                && contains(candidate)
            {
                return Some(candidate);
            }
        }
    }
    None
}

fn scaled_velocity(source: NoteVelocity, factor: f32) -> Option<NoteVelocity> {
    UnitValue::try_from(source.as_unit().as_normalized().as_f32() * factor)
        .ok()
        .map(NoteVelocity::new)
}

/// Exact nearest integer product of u64 duration and a binary32 factor in
/// [0,2], ties upward. Positive gates retain the declared one-tick minimum;
/// explicit zero remains zero. Products fit u128, and u64 overflow refuses.
fn humanized_duration(duration: TickSpan, factor: f32) -> Option<TickSpan> {
    if !factor.is_finite() || !(0.0..=2.0).contains(&factor) {
        return None;
    }
    if duration.as_u64() == 0 {
        return Some(duration);
    }
    let bits = factor.to_bits();
    let exponent = (bits >> 23) & 255;
    let fraction = bits & 0x7f_ffff;
    let (mantissa, shift) = if exponent == 0 {
        (fraction, 149)
    } else {
        (fraction | 0x80_0000, 150 - exponent)
    };
    let product = u128::from(duration.as_u64()) * u128::from(mantissa);
    let rounded = if shift >= 128 {
        0
    } else {
        let denominator = 1_u128 << shift;
        (product + denominator / 2) / denominator
    };
    u64::try_from(rounded.max(1)).ok().map(TickSpan::new)
}

#[cfg(test)]
mod random_duration_tests {
    use super::*;
    #[test]
    fn humanize_duration_uses_exact_products_and_checked_overflow() {
        for (duration, factor, expected) in [
            (0, 2.0, Some(0)),
            (1, 0.0, Some(1)),
            (5, 0.5, Some(3)),
            (u64::MAX, 1.0, Some(u64::MAX)),
            (u64::MAX, 0.5, Some(1_u64 << 63)),
            (u64::MAX, 0.75, Some((3_u64 << 62) - 1)),
            (u64::MAX, 2.0, None),
        ] {
            assert_eq!(
                humanized_duration(TickSpan::new(duration), factor),
                expected.map(TickSpan::new)
            );
        }
    }
}

fn graph_config(
    graph: &crate::note_grid::NoteGrid,
    node: NodeId,
) -> Result<&NoteGridConfig, NoteTransformError> {
    let index = graph
        .nodes
        .binary_search_by_key(&node, |candidate| candidate.id)
        .map_err(|_| NoteGridAnalysisError::MissingNode(node))?;
    graph
        .nodes
        .get(index)
        .map(|node| &node.config)
        .ok_or_else(|| NoteGridAnalysisError::MissingNode(node).into())
}

#[cfg(test)]
#[path = "note_preparation_original.rs"]
mod original;
#[cfg(test)]
#[path = "note_preparation_tests.rs"]
mod preparation_tests;

fn prepare_raw_onsets(
    sources: &PreparedNoteSources,
    enabled: bool,
) -> Result<Vec<LocalNoteTick>, NoteTransformError> {
    let mut onsets = reserve_metadata(if enabled { sources.raw().len() } else { 0 }, "raw onsets")?;
    if enabled {
        for source in sources.raw() {
            push_metadata(&mut onsets, source.onset(), "raw onsets")?;
        }
    }
    onsets.sort_unstable();
    Ok(onsets)
}

#[cfg(test)]
#[path = "note_partition_original.rs"]
mod partition_original;
#[cfg(test)]
#[path = "note_partition_tests.rs"]
mod partition_tests;

#[cfg(test)]
#[path = "note_material_original.rs"]
mod material_original;
#[cfg(test)]
#[path = "note_material_tests.rs"]
mod material_tests;

pub(crate) fn reserve_held<'a>() -> Result<Vec<&'a NoteSourceRecord>, NoteTransformError> {
    reserve_metadata(16, "arpeggiator held view")
}

#[cfg(test)]
#[path = "note_script_cache_original.rs"]
mod script_cache_original;
#[cfg(test)]
#[path = "note_script_cache_tests.rs"]
mod script_cache_tests;
