//! Compile captured native graphs and report unsupported fields before execution.
use super::sampler_core_bridge::{self, SamplerResourceBank};
use synth_engine_v2::{
    compile::{RenderConfig, compile as compile_core},
    controller::BipolarValue,
    diagnostics::CompileError,
    ir::{
        ChannelTag, ExecutionScope, GraphIr, IrNode, IrNodeKind, NodeId as CoreNode,
        NoteProducerDeclaration, PlanDeclarations, PortId, SignalDomain, StealingPolicy,
    },
    logical::{
        DerivedNodeIdentity, DerivedNodeRole, LogicalBusIdentity, LogicalChannelIdentity,
        LogicalGraphIdentity, LogicalInstrumentIdentity, LogicalNodeIdentity, LogicalPatchIdentity,
        LogicalTrackIdentity, ProjectNamespace as CoreNamespace,
    },
    plan::{CompiledPlan, NoteSlot},
    profile::HostProfile,
    quantities::{
        Amplitude, ChannelLayout, EdgeCount, EventCount, HeldNoteCount, NodeCount, NormalizedValue,
        PreparedBytes, SamplerSelectionWork, SamplerZoneCount, Seconds, VoiceCount,
    },
    report::{ResourceAmount, ResourceField},
    sample::selection::SelectionRequirements,
    schedule::exact::notes::{AdmittedProjectedNotes, ExactNoteBuildLimits},
    tempo::projection::ProjectionLimits,
};
use synth_project_v2::{
    authoring::revision::ProjectSnapshot,
    document::{
        AllocationMode, InstrumentInstance, InstrumentTrack, Oversampling, StealingStrategy, Track,
    },
    graph::{GraphDefinition, NodeDefinition},
    identity::{GraphId, InstrumentId, NodeId, NoteId, PersistentId, ProjectNamespace},
    identity_table::EntityIdentity,
    note_clock::NoteClockSegmentCount,
    note_sources::NoteSourceCount,
    note_transforms::{NoteMaterialCount, NoteTransformLimits, NoteTransformWork},
    placement_source::{PlacementSourceContext, PlacementSourceRequest},
    timeline::{PatternPlacement, Placement},
    tuning::TuningSelection,
};
use thiserror::Error;
#[path = "owned_patch_automation.rs"]
mod automation;
#[path = "owned_patch_bindings.rs"]
mod bindings;
use bindings::NativeSet;
pub use bindings::{BindingEntries, NativeBindings};
#[path = "owned_patch_effects.rs"]
mod effects;
#[path = "owned_patch_mod_grids.rs"]
mod mod_grids;
#[path = "owned_patch_modulation.rs"]
mod modulation;
#[path = "owned_patch_project_graph.rs"]
pub(super) mod project_graph;
#[path = "owned_patch_sources.rs"]
mod sources;
#[path = "owned_patch_timing_sites.rs"]
mod timing_sites;
pub use modulation::{
    CUTOFF_MOD_SEMITONES, LoweredModulation, ModGridTargetIdentity, NativeModulationIdentity,
};
pub use sources::{NativeIntent, VoiceFilter};
pub use timing_sites::TimingSiteStorageQuote;
#[path = "owned_patch_source_storage.rs"]
mod source_storage;
pub use source_storage::{SourceAssemblyStorageQuote, SourceStorageEntries};
#[path = "owned_patch_graph_storage.rs"]
mod graph_storage;
pub use graph_storage::GraphAuxiliaryStorageQuote;
#[path = "owned_patch_ir_storage.rs"]
mod ir_storage;
pub use ir_storage::NativeGraphArrayStorageQuote;
#[path = "owned_patch_core_storage.rs"]
mod core_storage;
pub use core_storage::NativeCoreStorageQuote;
#[path = "owned_patch_program_storage.rs"]
mod program_storage;
pub use program_storage::{ManagedNativeProgram, NativeProgramStorageQuote, ProgramStorageError};
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_core_original.rs"]
mod core_original;
#[cfg(all(test, feature = "mixed-source-rehearsal"))]
#[path = "../../synth_project_v2/tests/support/owned_patch_pcm.rs"]
pub(crate) mod pcm;

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_graph_aux_original.rs"]
mod graph_aux_original;
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_ir_original.rs"]
mod ir_original;
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_sampler_original.rs"]
mod sampler_original;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MixPolicy {
    FloatHeadroom,
    V1Saturation,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourcePassCount(usize);
impl SourcePassCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct NativeLimits {
    pub passes: SourcePassCount,
    pub graph_nodes: NodeCount,
    pub graph_edges: EdgeCount,
    pub source: NoteTransformLimits,
    pub clock: NoteClockSegmentCount,
    pub projection: ProjectionLimits,
    pub notes: ExactNoteBuildLimits,
    pub pcm: PreparedBytes,
    pub pcm_profile: synth_project_v2::assets::PcmPreparationProfile,
}

fn check_pcm_profile(host: HostProfile, limits: &NativeLimits) -> Result<()> {
    if sampler_core_bridge::preparation_profile(host)? != limits.pcm_profile {
        return Err(
            sampler_core_bridge::BridgeError::Unsupported("compiler PCM profile mismatch").into(),
        );
    }
    Ok(())
}
#[derive(Debug, Error)]
pub enum Fault {
    #[error("Script {script:?} compilation failed: {diagnostics:?}")]
    ScriptCompilation {
        script: NodeId,
        diagnostics: Vec<synth_script_v2::diag::Diagnostic>,
    },
    #[error("native project IR assembly failed: {0}")]
    ProjectGraph(&'static str),
    #[error(transparent)]
    SnapshotStorage(#[from] synth_project_v2::snapshot_storage::SnapshotStorageError),
    #[error("project prepared PCM payload upper bound requires {required:?}, limit {limit:?}")]
    ProjectPcmUpperBound {
        required: PreparedBytes,
        limit: PreparedBytes,
    },
    #[error("project decoded PCM requires {required:?}, limit {limit:?}")]
    ProjectPcmLimit {
        required: PreparedBytes,
        limit: PreparedBytes,
    },
    #[error(transparent)]
    Quantity(#[from] synth_engine_v2::quantities::QuantityError),
    #[error(transparent)]
    Unit(#[from] synth_engine_v2::quantities::UnitError),
    #[error(transparent)]
    Articulation(#[from] synth_engine_v2::articulation::ArticulationError),
    #[error(transparent)]
    EnvelopeTimeScale(#[from] synth_engine_v2::voice::EnvelopeTimeScaleError),
    #[error(transparent)]
    Identity(#[from] synth_engine_v2::logical::LogicalIdentityError),
    #[error(transparent)]
    OwnerIdentity(#[from] synth_engine_v2::logical::LogicalOwnerIdentityError),
    #[error(transparent)]
    DerivedIdentity(#[from] synth_engine_v2::logical::DerivedIdentityError),
    #[error(transparent)]
    Selector(#[from] synth_engine_v2::sample::selection::SelectionError),
    #[error(transparent)]
    SampleStorage(#[from] synth_engine_v2::sample::SampleStorageError),
    #[error(transparent)]
    Ir(#[from] synth_engine_v2::ir::IrError),
    #[error(transparent)]
    VoiceGroup(#[from] synth_engine_v2::ir::VoiceGroupError),
    #[error(transparent)]
    Tempo(#[from] synth_engine_v2::tempo::TempoError),
    #[error(transparent)]
    PlacementClock(#[from] synth_project_v2::note_placement_clock::PlacementNoteClockError),
    #[error(transparent)]
    Environment(#[from] synth_script_v2::PortableNoteEvaluationError),
    #[error(transparent)]
    ProjectionInterval(#[from] synth_engine_v2::tempo::projection::InvalidProjectionInterval),
    #[error(transparent)]
    NoteGraph(#[from] synth_project_v2::note_grid::NoteGridAnalysisError),
    #[cfg(test)]
    #[error(transparent)]
    LegacyJson(#[from] serde_json::Error),
    #[error(transparent)]
    Tuning(#[from] sampler_core_bridge::BridgeError),
    #[error(transparent)]
    CoreStorage(#[from] synth_engine_v2::compile::storage::CompilationStorageError),
    #[error(transparent)]
    PlanViewBacking(#[from] synth_engine_v2::compile::storage::PreparationStorageError),
    #[error(transparent)]
    InputViewBacking(#[from] synth_engine_v2::schedule::ScheduleStorageError),
    #[error("native plan view requires {required:?}, reserved {reserved:?}")]
    PlanViewUnderquoted {
        required: synth_project_v2::authoring::recording::RuntimeBytes,
        reserved: synth_project_v2::authoring::recording::RuntimeBytes,
    },
    #[error("native exact input view requires {required:?}, reserved {reserved:?}")]
    InputViewUnderquoted {
        required: synth_project_v2::authoring::recording::RuntimeBytes,
        reserved: synth_project_v2::authoring::recording::RuntimeBytes,
    },
    #[error(transparent)]
    IrStorage(#[from] synth_engine_v2::ir::IrStorageError),
    #[error(transparent)]
    SourceStorage(#[from] source_storage::SourceStorageError),
    #[error("native binding table layout overflow")]
    BindingLayout,
    #[error("{name} binding table allocation refused: {source}")]
    BindingAllocation {
        name: &'static str,
        source: std::collections::TryReserveError,
    },
    #[error("{name} binding table requested {requested:?} entries but got {granted:?}")]
    BindingGranted {
        name: &'static str,
        requested: BindingEntries,
        granted: BindingEntries,
    },
    #[error("{name} binding table exceeds {limit:?}")]
    BindingCapacity {
        name: &'static str,
        limit: BindingEntries,
    },
    #[error("{owner:?}.{field} is not qualified by this development compiler")]
    Unsupported {
        owner: EntityIdentity,
        field: &'static str,
    },
    #[error("project {namespace:?}.{field} is not qualified by this development compiler")]
    Project {
        namespace: ProjectNamespace,
        field: &'static str,
    },
    #[error("source requests need {required:?}, capacity {limit:?}")]
    Passes {
        required: SourcePassCount,
        limit: SourcePassCount,
    },
    #[error("authored graph needs {required:?}, capacity {limit:?}")]
    Graph {
        required: NodeCount,
        limit: NodeCount,
    },
    #[error("authored graph edges need {required:?}, capacity {limit:?}")]
    GraphEdges {
        required: EdgeCount,
        limit: EdgeCount,
    },
    #[error("raw plus ornamented sources need {required:?}, capacity {limit:?}")]
    Sources {
        required: NoteSourceCount,
        limit: NoteSourceCount,
    },
    #[error("source material needs {required:?}, capacity {limit:?}")]
    Material {
        required: NoteMaterialCount,
        limit: NoteMaterialCount,
    },
    #[error("source work needs {required:?}, capacity {limit:?}")]
    Work {
        required: NoteTransformWork,
        limit: NoteTransformWork,
    },
    #[error("checked {0} preflight is unrepresentable")]
    Overflow(&'static str),
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    #[error("invalid host voice split {compiled:?}/{live:?}")]
    InvalidMixedVoiceSplit {
        compiled: HeldNoteCount,
        live: HeldNoteCount,
    },
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    #[error("host split total {total:?} differs from authored voices {authored:?}")]
    MixedVoiceTotal {
        total: HeldNoteCount,
        authored: VoiceCount,
    },
    #[error("{field}: needs {required}, capacity {available}")]
    Preflight {
        field: ResourceField,
        required: ResourceAmount,
        available: ResourceAmount,
    },
    #[error("node {node}: {source}")]
    Sampler {
        node: NodeId,
        #[source]
        source: sampler_core_bridge::BridgeError,
    },
    #[error("tempo needs {} segments, capacity {limit:?}", .required.get())]
    ClockSegments {
        required: NoteClockSegmentCount,
        limit: NoteClockSegmentCount,
    },
    #[error("placement {placement}: {source}")]
    Source {
        placement: synth_project_v2::identity::PlacementId,
        #[source]
        source: synth_project_v2::placement_source::PlacementSourceError,
    },
    #[error("time projection: {0}")]
    Projection(#[from] synth_engine_v2::tempo::projection::IntervalProjectionError),
    #[error("exact note admission: {0}")]
    Notes(#[from] synth_engine_v2::schedule::exact::notes::ExactNoteBuildError),
    #[error("Core admission: {0}")]
    Core(#[from] CompileError),
}
impl Fault {
    // Called by synth_v1_import's v1_owned_patch_bridge parameter_domains suite.
    #[allow(dead_code)]
    pub(crate) fn is_named_parameter_refusal(&self) -> bool {
        match self {
            Self::Unsupported { field, .. } => !field.is_empty(),
            Self::Core(CompileError::NodeNotPreparable { .. }) => true,
            _ => false,
        }
    }
}
type Result<T> = std::result::Result<T, Fault>;
fn unsupported<I: PersistentId>(owner: I, field: &'static str) -> Fault {
    Fault::Unsupported {
        owner: EntityIdentity::of(owner),
        field,
    }
}
fn checked<T, E: Into<Fault>>(result: std::result::Result<T, E>) -> Result<T> {
    result.map_err(Into::into)
}
fn amplitude(value: f32) -> Result<Amplitude> {
    checked(Amplitude::new(value))
}
fn unit(value: f32) -> Result<NormalizedValue> {
    checked(NormalizedValue::new(value))
}
fn pan(value: f32) -> Result<BipolarValue> {
    checked(BipolarValue::new(value))
}
fn hz(value: synth_core_v2::Hertz) -> Result<synth_engine_v2::quantities::Hertz> {
    Ok(value)
}
fn ms(value: synth_core_v2::Milliseconds) -> Result<synth_engine_v2::quantities::Milliseconds> {
    Ok(value)
}
fn sec(value: synth_core_v2::Seconds) -> Result<synth_engine_v2::quantities::Seconds> {
    Ok(value)
}
fn db(value: synth_core_v2::Decibels) -> Result<synth_engine_v2::quantities::Decibels> {
    Ok(value)
}
fn ratio(value: synth_core_v2::Ratio) -> Result<synth_engine_v2::quantities::Ratio> {
    Ok(value)
}
fn semi(value: synth_core_v2::Semitones) -> Result<synth_engine_v2::quantities::Semitones> {
    Ok(value)
}
fn cents(value: synth_core_v2::Cents) -> Result<synth_engine_v2::quantities::PitchCents> {
    Ok(value)
}
fn gain(value: synth_core_v2::Gain) -> Result<synth_engine_v2::quantities::Gain> {
    Ok(value)
}
fn norm(value: synth_core_v2::NormalizedValue) -> Result<NormalizedValue> {
    Ok(value)
}
fn bipolar(value: synth_core_v2::BipolarValue) -> Result<BipolarValue> {
    Ok(value)
}
fn midi_note(value: u8) -> Result<synth_engine_v2::quantities::MidiNote> {
    checked(synth_engine_v2::quantities::MidiNote::new(value))
}
fn namespace(snapshot: &ProjectSnapshot) -> CoreNamespace {
    CoreNamespace::from_bytes(*snapshot.document().data().allocation.namespace().as_bytes())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Disposition {
    /// This program deliberately makes no complete V1 performance claim.
    UnqualifiedWholePerformance,
    /// Compiler policy, not a claim that an inert node emitted: full configured
    /// native timing/history; no V1 gain/product/depth/tick-buffer truncation.
    /// Explicit source and exact-note capacities refuse the whole program.
    NativeConfiguredNoteResources,
    /// This native selection resolves to the oldest eligible voice.
    OldestEligibleStealing {
        instrument: InstrumentId,
        authored: StealingStrategy,
    },
    /// Admitted native full-window timing; V1 single-note timing is dry-only.
    NativeNoteScopeTiming {
        note: NoteId,
        graph: GraphId,
        node: NodeId,
    },
    InertNode(NodeId),
    ModulationContainer(NodeId),
    /// V1-derived static destination law under either output policy. A newly
    /// captured program is required to change its base fader or Macro value.
    StaticMasterModGrid {
        graph: GraphId,
        target: NodeId,
    },
    DormantEffectField {
        node: NodeId,
        field: &'static str,
    },
    V1InertPlacementGain(synth_project_v2::identity::PlacementId),
}
/// Readonly retained binding-table layout for the selected actual instrument.
/// This is neither the complete NativeProgram quote nor a storage reservation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct BindingTableQuote {
    authored: BindingEntries,
    derived: BindingEntries,
}
impl BindingTableQuote {
    fn for_binding<'a>(
        snapshot: &ProjectSnapshot,
        route: impl Into<GraphRoute<'a>>,
        limits: &NativeLimits,
        policy: MixPolicy,
    ) -> Result<Self> {
        let route = route.into();
        let instance = route.instance();
        let _validated_edges = effects::source_budget(snapshot, instance, limits)?;
        let stage8 = scripts::counts(&instance.patch.graph)?;
        let authored = instance
            .patch
            .graph
            .nodes
            .len()
            .checked_add(stage8.hosted_scripts)
            .and_then(|n| n.checked_add(instance.channel.inserts.nodes.len()))
            .and_then(|n| n.checked_add(snapshot.document().data().master.effects.nodes.len()))
            .ok_or(Fault::BindingLayout)?;
        let derived = route
            .stages(policy)
            .count()
            .checked_add(stage8.macro_nodes)
            .ok_or(Fault::BindingLayout)?;
        let quote = Self {
            authored: BindingEntries::new(authored),
            derived: BindingEntries::new(derived),
        };
        let _validated_bytes = quote.heap_bytes()?;
        Ok(quote)
    }
    pub const fn authored_entries(self) -> BindingEntries {
        self.authored
    }
    pub const fn derived_entries(self) -> BindingEntries {
        self.derived
    }
    pub fn heap_bytes(self) -> Result<synth_project_v2::authoring::recording::RuntimeBytes> {
        let authored = NativeBindings::<NodeId, CoreNode>::required_heap(self.authored)?.as_u64();
        let derived =
            NativeBindings::<DerivedNodeIdentity, CoreNode>::required_heap(self.derived)?.as_u64();
        Ok(synth_project_v2::authoring::recording::RuntimeBytes::new(
            authored.checked_add(derived).ok_or(Fault::BindingLayout)?,
        ))
    }
}
#[derive(Debug, Clone, Copy)]
enum PerformanceStage {
    PatchTrim,
    Velocity,
    TrackMix,
    InstanceTrim,
    ChannelMix,
    ChannelLimiter,
    MasterFader,
    MasterLimiter,
    MasterMonitor,
    Output,
}
fn performance_stages(policy: MixPolicy) -> &'static [PerformanceStage] {
    use PerformanceStage::{
        ChannelLimiter, ChannelMix, InstanceTrim, MasterFader, MasterLimiter, MasterMonitor,
        Output, PatchTrim, TrackMix, Velocity,
    };
    match policy {
        MixPolicy::FloatHeadroom => &[
            PatchTrim,
            Velocity,
            TrackMix,
            InstanceTrim,
            ChannelMix,
            MasterFader,
            MasterMonitor,
            Output,
        ],
        MixPolicy::V1Saturation => &[
            PatchTrim,
            Velocity,
            TrackMix,
            InstanceTrim,
            ChannelMix,
            ChannelLimiter,
            MasterFader,
            MasterLimiter,
            MasterMonitor,
            Output,
        ],
    }
}
#[derive(Debug)]
pub struct NativeProgram {
    snapshot: ProjectSnapshot,
    plan: std::sync::Arc<CompiledPlan>,
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    #[allow(dead_code)]
    target: Option<NoteSlot>,
    notes: AdmittedProjectedNotes<NativeIntent>,
    contexts: Vec<PlacementSourceContext>,
    authored: NativeBindings<NodeId, CoreNode>,
    derived: NativeBindings<DerivedNodeIdentity, CoreNode>,
    lowered_nodes: Vec<IrNode>,
    lowered_edges: Vec<synth_engine_v2::ir::IrEdge>,
    modulations: Vec<LoweredModulation>,
    dispositions: Vec<Disposition>,
}
impl NativeProgram {
    /// Core backing only, priced from the captured snapshot before constructing an IR.
    pub fn core_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        policy: MixPolicy,
    ) -> Result<NativeCoreStorageQuote> {
        match compiler_bindings(snapshot, requests, &limits)? {
            CompilerBindings::Single(binding) => {
                let graph = NativeGraphArrayStorageQuote::for_binding(
                    snapshot,
                    &binding,
                    policy,
                    VoiceOwnership::Exclusive,
                )?;
                NativeCoreStorageQuote::for_binding(
                    snapshot,
                    &binding,
                    graph,
                    VoiceOwnership::Exclusive,
                )
            }
            CompilerBindings::Project(input) => Ok(NativeCoreStorageQuote::from_project(
                project_graph::ProjectGraphQuote::for_compiler(
                    input,
                    &limits,
                    policy,
                    VoiceOwnership::Exclusive,
                )?
                .core,
            )),
        }
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub fn mixed_core_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        policy: MixPolicy,
        split: MixedVoiceSplit,
    ) -> Result<NativeCoreStorageQuote> {
        let binding = binding(snapshot, requests, &limits)?;
        let graph = NativeGraphArrayStorageQuote::for_binding(
            snapshot,
            &binding,
            policy,
            VoiceOwnership::Mixed(split),
        )?;
        NativeCoreStorageQuote::for_binding(snapshot, &binding, graph, VoiceOwnership::Mixed(split))
    }
    pub fn binding_table_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        policy: MixPolicy,
    ) -> Result<BindingTableQuote> {
        match compiler_bindings(snapshot, requests, &limits)? {
            CompilerBindings::Single(binding) => {
                BindingTableQuote::for_binding(snapshot, &binding, &limits, policy)
            }
            CompilerBindings::Project(input) => {
                let quote = project_graph::ProjectGraphQuote::for_compiler(
                    input,
                    &limits,
                    policy,
                    VoiceOwnership::Exclusive,
                )?;
                Ok(BindingTableQuote {
                    authored: quote.authored,
                    derived: quote.derived,
                })
            }
        }
    }
    #[allow(dead_code)]
    pub fn timing_site_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
    ) -> Result<TimingSiteStorageQuote> {
        let _bindings = compiler_bindings(snapshot, requests, &limits)?;
        TimingSiteStorageQuote::for_requests(snapshot, requests, &limits)
    }
    /// Single-instrument component arrays; use NativeProgramStorageQuote for a whole compiler input.
    pub fn graph_array_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        policy: MixPolicy,
    ) -> Result<NativeGraphArrayStorageQuote> {
        let binding = binding(snapshot, requests, &limits)?;
        NativeGraphArrayStorageQuote::for_binding(
            snapshot,
            &binding,
            policy,
            VoiceOwnership::Exclusive,
        )
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub fn mixed_graph_array_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        policy: MixPolicy,
        split: MixedVoiceSplit,
    ) -> Result<NativeGraphArrayStorageQuote> {
        let binding = binding(snapshot, requests, &limits)?;
        NativeGraphArrayStorageQuote::for_binding(
            snapshot,
            &binding,
            policy,
            VoiceOwnership::Mixed(split),
        )
    }
    /// Single-instrument auxiliary component; the managed program quote covers all instruments.
    pub fn graph_auxiliary_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
    ) -> Result<GraphAuxiliaryStorageQuote> {
        let binding = binding(snapshot, requests, &limits)?;
        GraphAuxiliaryStorageQuote::for_binding(snapshot, &binding)
    }
    pub fn source_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
    ) -> Result<SourceAssemblyStorageQuote> {
        let bindings = compiler_bindings(snapshot, requests, &limits)?;
        let timing = TimingSiteStorageQuote::for_requests(snapshot, requests, &limits)?;
        match bindings {
            CompilerBindings::Single(binding) => SourceAssemblyStorageQuote::for_binding(
                snapshot,
                &binding,
                requests,
                &limits,
                timing,
                VoiceOwnership::Exclusive,
            ),
            CompilerBindings::Project(input) => {
                // Graph dispositions are independent of the output limiting policy.
                let graph = project_graph::ProjectGraphQuote::for_compiler(
                    input,
                    &limits,
                    MixPolicy::FloatHeadroom,
                    VoiceOwnership::Exclusive,
                )?;
                SourceAssemblyStorageQuote::for_project(snapshot, requests, &limits, timing, graph)
            }
        }
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    pub fn mixed_source_storage_quote(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: NativeLimits,
        split: MixedVoiceSplit,
    ) -> Result<SourceAssemblyStorageQuote> {
        let binding = binding(snapshot, requests, &limits)?;
        let timing = TimingSiteStorageQuote::for_requests(snapshot, requests, &limits)?;
        SourceAssemblyStorageQuote::for_binding(
            snapshot,
            &binding,
            requests,
            &limits,
            timing,
            VoiceOwnership::Mixed(split),
        )
    }
    /// Only the assembly arrays and bounded downstream owners, excluding nested source and graph state.
    pub fn source_retained_backing_bytes(
        &self,
    ) -> Result<synth_project_v2::authoring::recording::RuntimeBytes> {
        let entries = SourceStorageEntries::new;
        let mut bytes = source_storage::add(
            source_storage::bytes::<PlacementSourceContext>(
                entries(self.contexts.capacity()),
                "contexts",
            )?,
            source_storage::bytes::<Disposition>(
                entries(self.dispositions.capacity()),
                "dispositions",
            )?,
        )?;
        for backing in [
            self.notes
                .projection()
                .tempo_map()
                .storage_backing_bytes()
                .map_err(source_storage::SourceStorageError::from)?
                .get(),
            self.notes
                .projection()
                .disposition_backing_bytes()
                .map_err(source_storage::SourceStorageError::from)?
                .get(),
            self.notes
                .additional_backing_bytes()
                .map_err(source_storage::SourceStorageError::from)?
                .get(),
        ] {
            bytes = source_storage::add(
                bytes,
                synth_project_v2::authoring::recording::RuntimeBytes::new(backing),
            )?;
        }
        Ok(bytes)
    }
    pub fn binding_heap_bytes(
        &self,
    ) -> Result<synth_project_v2::authoring::recording::RuntimeBytes> {
        Ok(synth_project_v2::authoring::recording::RuntimeBytes::new(
            self.authored
                .heap_bytes()?
                .as_u64()
                .checked_add(self.derived.heap_bytes()?.as_u64())
                .ok_or(Fault::BindingLayout)?,
        ))
    }
    pub const fn snapshot(&self) -> &ProjectSnapshot {
        &self.snapshot
    }
    pub fn lowered_edges(&self) -> &[synth_engine_v2::ir::IrEdge] {
        &self.lowered_edges
    }
    pub fn plan(&self) -> &CompiledPlan {
        &self.plan
    }
    pub(super) const fn shared_plan(&self) -> &std::sync::Arc<CompiledPlan> {
        &self.plan
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    /// A single-instrument note address only. A whole project deliberately has
    /// no implicit live instrument; this is not a live-source admission certificate.
    #[allow(dead_code)]
    pub const fn target(&self) -> Option<NoteSlot> {
        self.target
    }
    pub const fn notes(&self) -> &AdmittedProjectedNotes<NativeIntent> {
        &self.notes
    }
    pub fn contexts(&self) -> &[PlacementSourceContext] {
        &self.contexts
    }
    pub const fn authored(&self) -> &NativeBindings<NodeId, CoreNode> {
        &self.authored
    }
    pub const fn derived(&self) -> &NativeBindings<DerivedNodeIdentity, CoreNode> {
        &self.derived
    }
    pub fn dispositions(&self) -> &[Disposition] {
        &self.dispositions
    }
    pub fn modulations(&self) -> &[LoweredModulation] {
        &self.modulations
    }
    pub fn lowered_nodes(&self) -> &[IrNode] {
        &self.lowered_nodes
    }
}
/// A host resource partition; never canonical instrument data.
#[cfg(all(test, feature = "mixed-source-rehearsal"))]
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct MixedVoiceSplit {
    compiled: HeldNoteCount,
    live: HeldNoteCount,
}
#[cfg(all(test, feature = "mixed-source-rehearsal"))]
impl MixedVoiceSplit {
    pub fn new(compiled: HeldNoteCount, live: HeldNoteCount) -> Result<Self> {
        if compiled.get() == 0
            || live.get() == 0
            || compiled.get().checked_add(live.get()).is_none()
        {
            return Err(Fault::InvalidMixedVoiceSplit { compiled, live });
        }
        Ok(Self { compiled, live })
    }
}
#[derive(Clone, Copy)]
pub(crate) enum VoiceOwnership {
    Exclusive,
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    Mixed(MixedVoiceSplit),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ProducerShape {
    Exclusive([HeldNoteCount; 1]),
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    Mixed([HeldNoteCount; 2]),
}
impl ProducerShape {
    fn ranges(&self) -> &[HeldNoteCount] {
        match self {
            Self::Exclusive(ranges) => ranges,
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            Self::Mixed(ranges) => ranges,
        }
    }
    fn compiled(self) -> HeldNoteCount {
        match self {
            Self::Exclusive([compiled]) => compiled,
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            Self::Mixed([compiled, _]) => compiled,
        }
    }
}
impl VoiceOwnership {
    fn producer_shape(self, voices: VoiceCount) -> ProducerShape {
        match self {
            Self::Exclusive => ProducerShape::Exclusive([HeldNoteCount::measured(voices.get())]),
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            Self::Mixed(split) => ProducerShape::Mixed([split.compiled, split.live]),
        }
    }
    fn declarations(
        self,
        voices: VoiceCount,
        stealing: StealingPolicy,
    ) -> Result<PlanDeclarations> {
        let compiled = |count| NoteProducerDeclaration {
            compiled: true,
            simultaneous_notes: count,
            simultaneous_holds: EventCount::NONE,
        };
        let producers = match self.producer_shape(voices) {
            ProducerShape::Exclusive([capacity]) => {
                let mut producers =
                    source_storage::reserve(SourceStorageEntries::new(1), "note producers")?;
                source_storage::push(&mut producers, compiled(capacity), "note producers")?;
                producers
            }
            #[cfg(all(test, feature = "mixed-source-rehearsal"))]
            ProducerShape::Mixed([compiled_capacity, live_capacity]) => {
                let total = compiled_capacity
                    .get()
                    .checked_add(live_capacity.get())
                    .ok_or(Fault::InvalidMixedVoiceSplit {
                        compiled: compiled_capacity,
                        live: live_capacity,
                    })?;
                if total != voices.get() {
                    return Err(Fault::MixedVoiceTotal {
                        total: HeldNoteCount::measured(total),
                        authored: voices,
                    });
                }
                let mut producers =
                    source_storage::reserve(SourceStorageEntries::new(2), "note producers")?;
                source_storage::push(
                    &mut producers,
                    compiled(compiled_capacity),
                    "note producers",
                )?;
                source_storage::push(
                    &mut producers,
                    NoteProducerDeclaration {
                        compiled: false,
                        simultaneous_notes: live_capacity,
                        simultaneous_holds: EventCount::measured(live_capacity.get()),
                    },
                    "note producers",
                )?;
                producers
            }
        };
        Ok(PlanDeclarations {
            note_producers: producers,
            held_notes: HeldNoteCount::measured(voices.get()),
            voices_per_instrument: voices,
            stealing,
            ..PlanDeclarations::default()
        })
    }
}

struct Binding<'a> {
    instance: &'a InstrumentInstance,
    track: &'a InstrumentTrack,
    shared_tracks: bool,
}
/// The same route determines the storage quotes and the emitted signal path.
#[derive(Clone, Copy)]
enum GraphRoute<'a> {
    Arrangement(&'a Binding<'a>),
    Audition(&'a InstrumentInstance),
}
impl<'a> From<&'a Binding<'a>> for GraphRoute<'a> {
    fn from(binding: &'a Binding<'a>) -> Self {
        Self::Arrangement(binding)
    }
}
impl<'a> GraphRoute<'a> {
    fn instance(self) -> &'a InstrumentInstance {
        match self {
            Self::Arrangement(binding) => binding.instance,
            Self::Audition(instance) => instance,
        }
    }

    fn stages(self, policy: MixPolicy) -> impl Iterator<Item = &'static PerformanceStage> {
        performance_stages(policy).iter().filter(move |stage| {
            !(matches!(self, Self::Audition(_)) && matches!(stage, PerformanceStage::TrackMix))
        })
    }

    fn voices(self, ownership: VoiceOwnership) -> Result<VoiceCount> {
        let instance = self.instance();
        let authored = instance.performance.max_voices.as_u32();
        if matches!(self, Self::Arrangement(_)) {
            return Ok(VoiceCount::measured(authored));
        }
        if !matches!(ownership, VoiceOwnership::Exclusive) {
            return Err(unsupported(
                instance.id,
                "preview requires exclusive ownership",
            ));
        }
        Ok(VoiceCount::measured(authored))
    }
}

fn source_placement<'a>(
    snapshot: &'a ProjectSnapshot,
    request: &PlacementSourceRequest,
) -> Result<&'a PatternPlacement> {
    snapshot
        .document()
        .data()
        .placements
        .iter()
        .find_map(|placement| match placement {
            Placement::Pattern(placed) if placed.id == request.placement() => Some(placed),
            _ => None,
        })
        .ok_or_else(|| unsupported(request.placement(), "pattern placement"))
}
enum CompilerBindings<'a> {
    Single(Binding<'a>),
    Project(project_graph::ProjectBindings<'a>),
}
fn binding<'a>(
    snapshot: &'a ProjectSnapshot,
    requests: &'a [PlacementSourceRequest],
    limits: &NativeLimits,
) -> Result<Binding<'a>> {
    match compiler_bindings(snapshot, requests, limits)? {
        CompilerBindings::Single(binding) => Ok(binding),
        CompilerBindings::Project(_) => Err(Fault::Project {
            namespace: snapshot.document().data().allocation.namespace(),
            field: "single-instrument component quote for a whole project",
        }),
    }
}
fn compiler_bindings<'a>(
    snapshot: &'a ProjectSnapshot,
    requests: &'a [PlacementSourceRequest],
    limits: &NativeLimits,
) -> Result<CompilerBindings<'a>> {
    let data = snapshot.document().data();
    if requests.len() > limits.passes.get() {
        return Err(Fault::Passes {
            required: SourcePassCount::new(requests.len()),
            limit: limits.passes,
        });
    }
    if requests.is_empty() {
        return Ok(CompilerBindings::Project(
            project_graph::ProjectBindings::prepare(snapshot, requests, limits)?,
        ));
    }
    let first = requests.first().ok_or(Fault::Project {
        namespace: data.allocation.namespace(),
        field: "empty note source request",
    })?;
    let mut instance = None;
    let mut multiple = false;
    for request in requests {
        if request.stop() != first.stop() {
            return Err(unsupported(
                request.placement(),
                "program stop disagreement",
            ));
        }
        let placed = source_placement(snapshot, request)?;
        let track = data
            .tracks
            .iter()
            .find_map(|track| match track {
                Track::Instrument(track) if track.id == placed.track => Some(track),
                _ => None,
            })
            .ok_or_else(|| unsupported(placed.id, "instrument track binding"))?;
        let id = track
            .instrument
            .ok_or_else(|| unsupported(track.id, "unbound instrument"))?;
        if instance.is_some_and(|previous| previous != id) {
            multiple = true;
        }
        instance = Some(id);
        if placed.transpose.as_semitones().as_f32().abs() > 127.0 {
            return Err(unsupported(
                placed.id,
                "transpose outside supported keyboard-offset domain",
            ));
        }
        let _pattern = data
            .patterns
            .iter()
            .find(|pattern| pattern.id == placed.pattern)
            .ok_or_else(|| unsupported(placed.id, "pattern"))?;
    }
    let id = instance.ok_or(Fault::Project {
        namespace: data.allocation.namespace(),
        field: "missing instance",
    })?;
    if multiple || !data.returns.is_empty() || mod_grids::has_general_mod_grids(snapshot) {
        Ok(CompilerBindings::Project(
            project_graph::ProjectBindings::prepare(snapshot, requests, limits)?,
        ))
    } else {
        Ok(CompilerBindings::Single(bind_instance(snapshot, id)?))
    }
}
fn bind_instance(snapshot: &ProjectSnapshot, id: InstrumentId) -> Result<Binding<'_>> {
    let data = snapshot.document().data();
    let instance = data
        .instruments
        .iter()
        .find(|candidate| candidate.id == id)
        .ok_or_else(|| unsupported(id, "instance"))?;
    // Equal shared controls use an instance-owned stage. Choose its value
    // witness deterministically so request/declaration order cannot change errors.
    let track = data
        .tracks
        .iter()
        .filter_map(|track| match track {
            Track::Instrument(track) if track.instrument == Some(id) => Some(track),
            _ => None,
        })
        .min_by_key(|track| track.id)
        .ok_or_else(|| unsupported(id, "source track"))?;
    let mut track_count = 0_usize;
    for candidate in &data.tracks {
        if let Track::Instrument(candidate) = candidate
            && candidate.instrument == Some(id)
        {
            track_count += 1;
            if candidate.mix != track.mix || candidate.sends != track.sends {
                return Err(unsupported(
                    candidate.id,
                    "differing shared-instance controls/sends",
                ));
            }
        }
    }
    Ok(Binding {
        instance,
        track,
        shared_tracks: track_count > 1,
    })
}
#[cfg(test)]
fn require_no_stealing(instance: &InstrumentInstance) -> Result<()> {
    if instance.performance.stealing_strategy != StealingStrategy::None {
        return Err(unsupported(instance.id, "allocation/stealing policy"));
    }
    Ok(())
}
fn stealing_disposition(instance: &InstrumentInstance) -> Option<Disposition> {
    let authored = instance.performance.stealing_strategy;
    matches!(
        authored,
        StealingStrategy::Quietest | StealingStrategy::LowestPriority
    )
    .then_some(Disposition::OldestEligibleStealing {
        instrument: instance.id,
        authored,
    })
}
fn stealing_policy(
    instance: &InstrumentInstance,
    _ownership: VoiceOwnership,
) -> Result<StealingPolicy> {
    let fade = synth_engine_v2::time::FrameCount::new(128);
    Ok(match instance.performance.stealing_strategy {
        StealingStrategy::None => StealingPolicy::None,
        // ADR-0058: releasing indices are already free. Among held voices
        // these three strategies take the earliest admitted onset.
        StealingStrategy::Oldest
        | StealingStrategy::Quietest
        | StealingStrategy::LowestPriority => StealingPolicy::Oldest { fade },
        StealingStrategy::SameNote => StealingPolicy::SameNote { fade },
    })
}
fn validate_settings(
    _snapshot: &ProjectSnapshot,
    instance: &InstrumentInstance,
    host: HostProfile,
) -> Result<()> {
    if host.capabilities().channel_layout() != ChannelLayout::Stereo {
        return Err(unsupported(instance.id, "stereo program layout"));
    }
    Ok(())
}
/// Constant-fold only the closed static Macro-to-master shape for whole-project compilation
/// (leaving general Mod Grids for runtime emission).
fn master_gain(snapshot: &ProjectSnapshot) -> Result<(Amplitude, Option<Disposition>)> {
    master_gain_for_route(snapshot, true)
}

/// Constant-fold only the closed static Macro-to-master shape. When `allow_runtime_mod_grids`
/// is true (whole-project compilation), general Mod Grids are left for runtime emission; when
/// false (single-instrument audition), non-foldable Mod Grids are explicitly refused rather than
/// silently omitted.
fn master_gain_for_route(
    snapshot: &ProjectSnapshot,
    allow_runtime_mod_grids: bool,
) -> Result<(Amplitude, Option<Disposition>)> {
    use synth_project_v2::{
        automation::TargetOwner,
        mod_grid::{ModCombine, ModGridConfig, ModGridScope, ModGridTarget},
        parameter_reference::ParameterSelector,
    };
    let data = snapshot.document().data();
    let base = data.master.volume.as_gain().as_f32();
    if data.mod_grids.is_empty()
        || (allow_runtime_mod_grids && mod_grids::has_general_mod_grids(snapshot))
    {
        return Ok((amplitude(base)?, None));
    }
    let refuse = || Fault::Project {
        namespace: data.allocation.namespace(),
        field: "Mod Grid execution",
    };
    // V1 bounds its stored fader before composing the grid offset. Qualify
    // only bases already inside that domain; retain other native gain intent.
    if !(0.0..=2.0).contains(&base) {
        return Err(refuse());
    }
    let [grid] = data.mod_grids.as_slice() else {
        return Err(refuse());
    };
    let grid = grid.data();
    if grid.scope != ModGridScope::Global
        || !grid.assigned_tracks.is_empty()
        || grid.nodes.len() != 2
    {
        return Err(refuse());
    }
    let macro_node = grid.nodes.iter().find_map(|node| match &node.config {
        ModGridConfig::Macro { value, .. } => Some((node.id, *value)),
        _ => None,
    });
    let target_node = grid.nodes.iter().find_map(|node| match &node.config {
        ModGridConfig::Target {
            target: ModGridTarget::Absolute(target),
            amount,
            combine: ModCombine::Add,
        } if target.owner == TargetOwner::Bus(data.master.id)
            && matches!(&target.parameter, ParameterSelector::Native(key) if key.as_str() == "volume") =>
        {
            Some((node.id, *amount))
        }
        _ => None,
    });
    let (Some((source, value)), Some((target, amount))) = (macro_node, target_node) else {
        return Err(refuse());
    };
    let [edge] = grid.edges.as_slice() else {
        return Err(refuse());
    };
    if edge.from.node != source
        || edge.from.port.as_str() != "out"
        || edge.to.node != target
        || edge.to.port.as_str() != "in"
    {
        return Err(refuse());
    }
    let value = value.as_normalized().as_f32();
    let amount = amount.as_f32();
    if base.is_subnormal() || value.is_subnormal() || amount.is_subnormal() {
        return Err(refuse());
    }
    // Admission must not depend on the caller's flush-to-zero flags. Widen
    // only the cold underflow check; the admitted coefficient uses f32 steps.
    let tiny = |value: f64| value != 0.0 && value.abs() < f64::from(f32::MIN_POSITIVE);
    if tiny(f64::from(value) * f64::from(amount)) {
        return Err(refuse());
    }
    // Finite unit value, finite depth and bounded base cannot overflow here.
    let contribution = value * amount;
    // V1 starts each block at positive zero and skips zero contributions.
    let mut offset = 0.0_f32;
    if contribution != 0.0 {
        offset += contribution;
    }
    if tiny(f64::from(base) + f64::from(offset)) {
        return Err(refuse());
    }
    let effective = base + offset;
    Ok((
        amplitude(effective.clamp(0.0, 2.0))?,
        Some(Disposition::StaticMasterModGrid {
            graph: grid.id,
            target,
        }),
    ))
}
fn clock_tempo(
    transport: &synth_project_v2::transport::Transport,
    _node: NodeId,
) -> Result<synth_engine_v2::tempo::Bpm> {
    checked(synth_engine_v2::tempo::Bpm::try_from(
        transport.default_tempo.as_f64(),
    ))
}
fn authored_outlet(def: &NodeDefinition, name: &str) -> Option<PortId> {
    match (def, name) {
        (
            NodeDefinition::SpatialPanner(_)
            | NodeDefinition::KeyboardPanner(_)
            | NodeDefinition::FractalOsc(_),
            "out_l",
        ) => Some(PortId::FIRST),
        (
            NodeDefinition::SpatialPanner(_)
            | NodeDefinition::KeyboardPanner(_)
            | NodeDefinition::FractalOsc(_),
            "out_r",
        ) => Some(PortId::new(1)),
        (
            NodeDefinition::SpatialPanner(_)
            | NodeDefinition::KeyboardPanner(_)
            | NodeDefinition::FractalOsc(_),
            _,
        ) => None,
        (NodeDefinition::Euclidean(_) | NodeDefinition::RandomGates(_), "gate")
        | (NodeDefinition::TuringMachine(_), "pitch") => Some(PortId::FIRST),
        (NodeDefinition::Euclidean(_), "accent")
        | (NodeDefinition::RandomGates(_), "cv")
        | (NodeDefinition::TuringMachine(_), "gate") => Some(PortId::new(1)),
        (NodeDefinition::PitchTracker(_), "pitch_cv") => Some(PortId::FIRST),
        (NodeDefinition::PitchTracker(_) | NodeDefinition::BeatDetector(_), "gate")
        | (NodeDefinition::ChaoticOsc(_), "out_y") => Some(PortId::new(1)),
        (NodeDefinition::Fof(_), "out_l") => Some(PortId::new(1)),
        (NodeDefinition::Fof(_), "out_r") => Some(PortId::new(2)),
        (NodeDefinition::VoiceSynth(_), "out_l") => Some(PortId::new(1)),
        (NodeDefinition::VoiceSynth(_), "out_r") => Some(PortId::new(2)),
        (NodeDefinition::Oscillator(_) | NodeDefinition::GranularOsc(_), "out_l") => {
            Some(PortId::new(1))
        }
        (NodeDefinition::Oscillator(_) | NodeDefinition::GranularOsc(_), "out_r") => {
            Some(PortId::new(2))
        }
        (NodeDefinition::Oscillator(_), "phase") => Some(PortId::new(3)),
        (NodeDefinition::Amplifier(_), "out_l") => Some(PortId::new(1)),
        (NodeDefinition::Amplifier(_), "out_r") => Some(PortId::new(2)),
        (NodeDefinition::Sampler(_), "out_l") => Some(PortId::new(1)),
        (NodeDefinition::Sampler(_), "out_r") => Some(PortId::new(2)),
        (NodeDefinition::SidOscillator(_), "msb") => Some(PortId::new(1)),
        (
            NodeDefinition::Euclidean(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::PitchTracker(_),
            _,
        ) => None,
        (_, "out") => Some(PortId::FIRST),
        _ => None,
    }
}
fn control_mixer_input_port(
    target: &NodeDefinition,
    target_id: NodeId,
    port: &str,
    domain: SignalDomain,
    simple: &NativeBindings<NodeId, Option<IrNodeKind>>,
) -> Option<PortId> {
    if !matches!(target, NodeDefinition::Mixer(_))
        || domain != SignalDomain::Control
        || !matches!(
            simple.get(&target_id),
            Some(Some(IrNodeKind::ControlMixer { .. }))
        )
    {
        return None;
    }
    match port {
        "in1" => Some(PortId::new(0)),
        "in2" => Some(PortId::new(1)),
        "in3" => Some(PortId::new(2)),
        "in4" => Some(PortId::new(3)),
        "in5" => Some(PortId::new(4)),
        "in6" => Some(PortId::new(5)),
        "in7" => Some(PortId::new(6)),
        "in8" => Some(PortId::new(7)),
        _ => None,
    }
}
fn oscillator_audio_modulation_port(
    target: &NodeDefinition,
    port: &str,
    domain: SignalDomain,
) -> Option<PortId> {
    if !matches!(target, NodeDefinition::Oscillator(_)) || domain != SignalDomain::Audio {
        return None;
    }
    match port {
        "fm" => Some(PortId::new(5)),
        "pm" => Some(PortId::new(6)),
        "pwm" => Some(PortId::new(7)),
        "cross_mod" => Some(PortId::new(8)),
        _ => None,
    }
}
fn active_nodes(graph: &GraphDefinition, limits: &NativeLimits) -> Result<NativeSet<NodeId>> {
    let limit = limits.graph_nodes;
    let count = NodeCount::measured(
        u32::try_from(graph.nodes.len()).map_err(|_| Fault::Overflow("source graph nodes"))?,
    );
    if count > limit {
        return Err(Fault::Graph {
            required: count,
            limit,
        });
    }
    let edges = EdgeCount::measured(
        u32::try_from(graph.edges.len()).map_err(|_| Fault::Overflow("source graph edges"))?,
    );
    if edges > limits.graph_edges {
        return Err(Fault::GraphEdges {
            required: edges,
            limit: limits.graph_edges,
        });
    }
    let output = graph
        .output
        .as_ref()
        .ok_or_else(|| unsupported(graph.id, "missing graph output"))?;
    if graph
        .nodes
        .iter()
        .find(|n| n.id == output.node)
        .and_then(|n| authored_outlet(&n.definition, output.port.as_str()))
        .is_none()
    {
        return Err(unsupported(graph.id, "output port"));
    }
    // Note routing is an undirected voice-island property, including side branches.
    let mut active = NativeSet::prepare(BindingEntries::new(graph.nodes.len()), "active nodes")?;
    active.insert(output.node)?;
    loop {
        let before = active.len();
        for edge in &graph.edges {
            if active.contains(&edge.from.node) || active.contains(&edge.to.node) {
                active.insert(edge.from.node)?;
                active.insert(edge.to.node)?;
            }
        }
        if active.len() == before {
            break;
        }
    }
    Ok(active)
}
fn selector_preflight(
    snapshot: &ProjectSnapshot,
    graph: &GraphDefinition,
    active: &NativeSet<NodeId>,
    host: HostProfile,
) -> Result<()> {
    let mut zones = 0_u32;
    let mut work = 0_u64;
    let mut prepared = 0_u64;
    let mut scratch = 0_u64;
    for node in graph.nodes.iter().filter(|node| active.contains(&node.id)) {
        if let NodeDefinition::Sampler(sampler) = &node.definition {
            let map = snapshot
                .document()
                .data()
                .sampling
                .maps()
                .iter()
                .find(|map| map.id() == sampler.map)
                .ok_or_else(|| unsupported(node.id, "sample map"))?;
            if map.zones().is_empty() {
                return Err(unsupported(node.id, "empty runtime map"));
            }
            let count = SamplerZoneCount::measured(
                u32::try_from(map.zones().len())
                    .map_err(|_| Fault::Overflow("selector zone count"))?,
            );
            let required = checked(SelectionRequirements::for_zone_count(count))?;
            zones = zones
                .checked_add(count.get())
                .ok_or(Fault::Overflow("selector zones"))?;
            work = work
                .checked_add(required.work().get())
                .ok_or(Fault::Overflow("selector work"))?;
            prepared = prepared
                .checked_add(checked(required.prepared_map_bytes())?.get())
                .ok_or(Fault::Overflow("selector prepared layout"))?;
            scratch = scratch.max(required.scratch().get());
        }
    }
    let cap = host.limits().sampler_selection();
    let rows = [
        (
            ResourceField::SamplerSelectionZones,
            ResourceAmount::SamplerZones(SamplerZoneCount::measured(zones)),
            ResourceAmount::SamplerZones(cap.map_or(SamplerZoneCount::NONE, |cap| cap.zones())),
            zones > cap.map_or(0, |cap| cap.zones().get()),
        ),
        (
            ResourceField::SamplerSelectionWork,
            ResourceAmount::SamplerWork(SamplerSelectionWork::measured(work)),
            ResourceAmount::SamplerWork(
                cap.map_or(SamplerSelectionWork::measured(0), |cap| cap.work()),
            ),
            work > cap.map_or(0, |cap| cap.work().get()),
        ),
        (
            ResourceField::SamplerSelectionPreparedBytes,
            ResourceAmount::Bytes(PreparedBytes::measured(prepared)),
            ResourceAmount::Bytes(cap.map_or(PreparedBytes::NONE, |cap| cap.prepared())),
            prepared > cap.map_or(0, |cap| cap.prepared().get()),
        ),
        (
            ResourceField::SamplerSelectionScratchBytes,
            ResourceAmount::Bytes(PreparedBytes::measured(scratch)),
            ResourceAmount::Bytes(cap.map_or(PreparedBytes::NONE, |cap| cap.scratch())),
            scratch > cap.map_or(0, |cap| cap.scratch().get()),
        ),
    ];
    for (field, required, available, exceeds) in rows {
        if exceeds {
            return Err(Fault::Preflight {
                field,
                required,
                available,
            });
        }
    }
    Ok(())
}
#[path = "owned_patch_native_kinds.rs"]
mod native_kinds;
#[path = "owned_patch_scripts.rs"]
mod scripts;

#[cfg(test)]
fn simple_kind(node: &synth_project_v2::graph::GraphNode) -> Result<Option<IrNodeKind>> {
    simple_kind_with_transport(node, None)
}

fn simple_kind_with_transport(
    node: &synth_project_v2::graph::GraphNode,
    transport: Option<&synth_project_v2::transport::Transport>,
) -> Result<Option<IrNodeKind>> {
    Ok(Some(match &node.definition {
        NodeDefinition::Sampler(_) | NodeDefinition::Script(_) => return Ok(None),
        NodeDefinition::Envelope(env) => {
            let shaping = synth_engine_v2::voice::EnvelopeShaping {
                time_scale: checked(synth_engine_v2::voice::EnvelopeTimeScale::new(
                    env.time_scale.as_f32(),
                ))?,
                attack_curve: checked(BipolarValue::new(env.attack_curve.as_f32()))?,
                decay_curve: checked(BipolarValue::new(env.decay_curve.as_f32()))?,
                release_curve: checked(BipolarValue::new(env.release_curve.as_f32()))?,
            };
            IrNodeKind::Envelope {
                attack: checked(Seconds::new(env.attack.as_seconds().as_f32()))?,
                decay: checked(Seconds::new(env.decay.as_seconds().as_f32()))?,
                sustain: unit(env.sustain.as_normalized().as_f32())?,
                release: checked(Seconds::new(env.release.as_seconds().as_f32()))?,
                velocity_sensitivity: unit(env.velocity_sensitivity.as_normalized().as_f32())?,
                shaping,
            }
        }
        NodeDefinition::Amplifier(amp) => IrNodeKind::VoiceAmplifier {
            level: amplitude(amp.level.as_gain().as_f32())?,
            pan: pan(amp.pan.as_f32())?,
            cv_bipolar: amp.cv_bipolar,
        },
        _ => return native_kinds::kind(node, transport),
    }))
}
#[allow(dead_code)]
pub(crate) fn is_control_modulation_source_for_probe(def: &NodeDefinition) -> bool {
    modulation::is_control_modulation_source(def)
}

#[cfg(test)]
#[allow(dead_code)]
pub(super) fn refuses_unavailable_parameter_routes(
    node: &synth_project_v2::graph::GraphNode,
) -> bool {
    matches!(
        simple_kind(node),
        Err(Fault::Unsupported {
            field: "node kind",
            ..
        })
    ) && matches!(
        effects::kind(node),
        Err(Fault::Unsupported {
            field: "effect node kind",
            ..
        })
    )
}
struct GraphProduct<Target = NoteSlot> {
    plan: CompiledPlan,
    target: Target,
    authored: NativeBindings<NodeId, CoreNode>,
    derived: NativeBindings<DerivedNodeIdentity, CoreNode>,
    lowered_nodes: Vec<IrNode>,
    lowered_edges: Vec<synth_engine_v2::ir::IrEdge>,
    modulations: Vec<LoweredModulation>,
    dispositions: Vec<Disposition>,
}
impl<Target> GraphProduct<Target> {
    fn map_target<Next>(self, map: impl FnOnce(Target) -> Next) -> GraphProduct<Next> {
        GraphProduct {
            plan: self.plan,
            target: map(self.target),
            authored: self.authored,
            derived: self.derived,
            lowered_nodes: self.lowered_nodes,
            lowered_edges: self.lowered_edges,
            modulations: self.modulations,
            dispositions: self.dispositions,
        }
    }
}
fn voice_allocation(
    instance: &synth_project_v2::document::InstrumentInstance,
) -> synth_engine_v2::ir::VoiceAllocation {
    use synth_engine_v2::ir::{UnisonSettings, VoiceAllocation};
    match instance.performance.allocation_mode {
        AllocationMode::Mono => VoiceAllocation::Mono,
        AllocationMode::Legato => VoiceAllocation::Legato,
        AllocationMode::Unison => VoiceAllocation::Unison(UnisonSettings::new(
            instance.performance.unison_detune.as_cents(),
            instance.performance.unison_spread.as_normalized(),
        )),
        AllocationMode::Polyphonic => VoiceAllocation::Polyphonic,
    }
}
fn lower_graph(
    snapshot: &ProjectSnapshot,
    binding: &Binding<'_>,
    host: HostProfile,
    limits: &NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> Result<GraphProduct> {
    #[cfg(test)]
    if core_storage::hooks::parent() {
        return core_original::lower_graph_original(
            snapshot, binding, host, limits, policy, ownership,
        );
    }
    compile_route(snapshot, binding.into(), host, limits, policy, ownership)
}

fn compile_route(
    snapshot: &ProjectSnapshot,
    route: GraphRoute<'_>,
    host: HostProfile,
    limits: &NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> Result<GraphProduct> {
    let instance = route.instance();
    if let GraphRoute::Arrangement(binding) = &route
        && (!snapshot.document().data().returns.is_empty()
            || !binding.track.sends.is_empty()
            || mod_grids::has_general_mod_grids(snapshot))
    {
        return Err(unsupported(
            instance.id,
            "returns, sends, or general Mod Grids require whole-project compilation",
        ));
    }
    if let Some(tap) = &instance.performance.sidechain
        && effects::detector_edge_count(instance) != 0
        && tap.owner != synth_project_v2::document::AudioTapOwner::Channel(instance.channel.id)
    {
        return Err(unsupported(
            instance.id,
            "sidechain source outside the single instrument",
        ));
    }
    let ready = lower_graph_ir(snapshot, route, host, limits, policy, ownership)?;
    #[cfg(test)]
    core_storage::hooks::core_entry();
    let plan = compile_core(&ready.ir, &RenderConfig::new(host)).into_plan()?;
    let target = plan
        .resolve_note(ready.gate)
        .ok_or_else(|| unsupported(ready.gate_source, "compiled note address"))?;
    Ok(GraphProduct {
        plan,
        target,
        authored: ready.authored,
        derived: ready.derived,
        lowered_nodes: ready.lowered_nodes,
        lowered_edges: ready.lowered_edges,
        modulations: ready.modulations,
        dispositions: ready.dispositions,
    })
}

/// Canonical IR and metadata before any Core compiler or renderer is constructed.
struct GraphIrProduct {
    ir: GraphIr,
    gate: CoreNode,
    gate_source: NodeId,
    authored: NativeBindings<NodeId, CoreNode>,
    derived: NativeBindings<DerivedNodeIdentity, CoreNode>,
    lowered_nodes: Vec<IrNode>,
    lowered_edges: Vec<synth_engine_v2::ir::IrEdge>,
    modulations: Vec<LoweredModulation>,
    dispositions: Vec<Disposition>,
}
fn lower_graph_ir<'a>(
    snapshot: &ProjectSnapshot,
    route: impl Into<GraphRoute<'a>>,
    host: HostProfile,
    limits: &NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> Result<GraphIrProduct> {
    check_pcm_profile(host, limits)?;
    let route = route.into();
    let data = snapshot.document().data();
    let instance = route.instance();
    let graph = &instance.patch.graph;
    let binding_quote = BindingTableQuote::for_binding(snapshot, route, limits, policy)?;
    let auxiliary_quote = GraphAuxiliaryStorageQuote::for_binding(snapshot, route)?;
    let graph_quote =
        NativeGraphArrayStorageQuote::for_binding(snapshot, route, policy, ownership)?;
    let core_quote = NativeCoreStorageQuote::for_binding(snapshot, route, graph_quote, ownership)?;
    validate_settings(snapshot, instance, host)?;
    let allow_runtime_mod_grids = matches!(route, GraphRoute::Arrangement(_));
    let (master_gain, master_disposition) =
        master_gain_for_route(snapshot, allow_runtime_mod_grids)?;
    let extra_edges = effects::source_budget(snapshot, instance, limits)?;
    let channel_effects = effects::PreparedChain::prepare(
        &instance.channel.inserts,
        &instance.channel.insert_order,
        ExecutionScope::Channel(ChannelTag::new(0)),
        namespace(snapshot),
    )?;
    let master_effects = effects::PreparedChain::prepare(
        &data.master.effects,
        &data.master.effect_order,
        ExecutionScope::Global,
        namespace(snapshot),
    )?;
    let mut active = active_nodes(graph, limits)?;
    auxiliary_quote.validate_active(&active)?;
    let routes = modulation::routes(graph, &mut active, namespace(snapshot), limits, extra_edges)?;
    let mut nodes =
        source_storage::reserve(graph_quote.reference_entries(), "active node references")?;
    for node in &graph.nodes {
        if active.contains(&node.id) {
            source_storage::push(&mut nodes, node, "active node references")?;
        }
    }
    // Canonical ProjectSnapshot validation guarantees globally unique node IDs.
    nodes.sort_unstable_by_key(|node| node.id);
    // Primary Envelope (voice lifetime / note target) selection rule: prefer the lowest-NodeId
    // active Envelope wired to an active Amplifier's `cv` input; fall back to the lowest-NodeId
    // active Envelope when none feeds an Amplifier's `cv` input.
    let primary_envelope = nodes
        .iter()
        .find(|node| {
            matches!(node.definition, NodeDefinition::Envelope(_))
                && graph.edges.iter().any(|edge| {
                    edge.from.node == node.id
                        && edge.to.port.as_str() == "cv"
                        && active.contains(&edge.to.node)
                        && graph.nodes.iter().any(|dst| {
                            dst.id == edge.to.node
                                && matches!(dst.definition, NodeDefinition::Amplifier(_))
                        })
                })
        })
        .or_else(|| {
            nodes
                .iter()
                .find(|node| matches!(node.definition, NodeDefinition::Envelope(_)))
        })
        .map(|node| node.id);
    let mut simple =
        NativeBindings::prepare(BindingEntries::new(nodes.len()), "simple node kinds")?;
    let mut gate = None;
    for node in &nodes {
        let kind = simple_kind_with_transport(node, Some(&data.transport))?
            .map(|mut k| {
                if let IrNodeKind::MultimodeFilter { settings } = &mut k {
                    settings.velocity_sensitivity = instance
                        .performance
                        .velocity_filter_sensitivity
                        .as_normalized();
                }
                if let IrNodeKind::Euclidean { settings } = &mut k {
                    settings.tempo = clock_tempo(&data.transport, node.id)?;
                }
                if let IrNodeKind::RandomGates { settings } = &mut k {
                    settings.tempo = clock_tempo(&data.transport, node.id)?;
                }
                if let IrNodeKind::TuringMachine { settings } = &mut k {
                    settings.tempo = clock_tempo(&data.transport, node.id)?;
                }
                Ok::<_, Fault>(k)
            })
            .transpose()?;
        let kind = match kind {
            Some(IrNodeKind::Envelope {
                attack,
                decay,
                sustain,
                release,
                velocity_sensitivity,
                shaping,
            }) => {
                if primary_envelope == Some(node.id) {
                    gate = Some(node.id);
                    Some(IrNodeKind::Envelope {
                        attack,
                        decay,
                        sustain,
                        release,
                        velocity_sensitivity,
                        shaping,
                    })
                } else {
                    Some(IrNodeKind::AuxEnvelope {
                        attack,
                        decay,
                        sustain,
                        release,
                        velocity_sensitivity,
                        shaping,
                    })
                }
            }
            other => other,
        };
        if simple.insert(node.id, kind)?.is_some() {
            return Err(unsupported(node.id, "duplicate executable identity"));
        }
    }
    // Promote active `Mixer` nodes whose active inputs all come from control-domain sources
    // (including upstream control mixers) to `IrNodeKind::ControlMixer`. Polynomial fixed-point
    // pass (at most `nodes.len()` passes) with zero extra heap allocation; cycles are never promoted.
    for _ in 0..nodes.len() {
        let mut promoted = false;
        for node in &nodes {
            let Some(Some(IrNodeKind::Mixer { settings })) = simple.get(&node.id).copied() else {
                continue;
            };
            let mut saw_incoming = false;
            let mut all_control = true;
            for edge in graph
                .edges
                .iter()
                .filter(|edge| edge.to.node == node.id && active.contains(&edge.from.node))
            {
                saw_incoming = true;
                let Ok(src_idx) = nodes.binary_search_by_key(&edge.from.node, |n| n.id) else {
                    all_control = false;
                    break;
                };
                let src = nodes[src_idx];
                let src_is_control = modulation::is_control_modulation_source(&src.definition)
                    || matches!(
                        simple.get(&src.id),
                        Some(Some(IrNodeKind::ControlMixer { .. }))
                    );
                if !src_is_control {
                    all_control = false;
                    break;
                }
            }
            if saw_incoming && all_control {
                let _previous =
                    simple.insert(node.id, Some(IrNodeKind::ControlMixer { settings }))?;
                promoted = true;
            }
        }
        if !promoted {
            break;
        }
    }
    // Refuse mixing mono (`in`) and stereo (`in_l`/`in_r`) inputs on the same Amplifier so
    // an authored `in` cable is never silently dropped by stereo-input precedence.
    for node in &nodes {
        if !matches!(node.definition, NodeDefinition::Amplifier(_)) {
            continue;
        }
        let mut has_mono = false;
        let mut has_stereo = false;
        for edge in graph
            .edges
            .iter()
            .filter(|edge| edge.to.node == node.id && active.contains(&edge.from.node))
        {
            match edge.to.port.as_str() {
                "in" => has_mono = true,
                "in_l" | "in_r" => has_stereo = true,
                _ => {}
            }
        }
        if has_mono && has_stereo {
            return Err(unsupported(
                node.id,
                "mixed mono and stereo amplifier inputs",
            ));
        }
    }
    let gate = gate
        .or_else(|| {
            nodes.iter().find_map(|node| {
                matches!(node.definition, NodeDefinition::Sampler(_)).then_some(node.id)
            })
        })
        .ok_or_else(|| unsupported(graph.id, "missing authored playable target"))?;
    selector_preflight(snapshot, graph, &active, host)?;
    let tuning_id = match instance.performance.tuning {
        TuningSelection::ProjectDefault {} => data.default_tuning,
        TuningSelection::Definition { tuning } => tuning,
    };
    let tuning = data
        .tunings
        .iter()
        .find(|tuning| tuning.id() == tuning_id)
        .ok_or_else(|| unsupported(instance.id, "tuning binding"))?;
    let prepared_tuning = checked(sampler_core_bridge::prepare_tuning(tuning))?;
    let ns = namespace(snapshot);
    let mut builder = GraphIr::builder_with_storage(graph_quote.ir_quote().shape())?;
    let mut authored = NativeBindings::prepare(binding_quote.authored, "authored node bindings")?;
    let mut derived = NativeBindings::prepare(binding_quote.derived, "derived node bindings")?;
    let mut next = 1_u32;
    let mut bank = SamplerResourceBank::new(snapshot, limits.pcm);
    let mut map_index = 0_u32;
    let mut pending_scripts: Vec<(
        NodeId,
        CoreNode,
        &synth_project_v2::scripts::ScriptDefinition,
    )> = Vec::new();
    for node in &nodes {
        let id = CoreNode::new(next);
        next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("execution node address"))?;
        if authored.insert(node.id, id)?.is_some() {
            return Err(unsupported(node.id, "duplicate executable identity"));
        }
        if let NodeDefinition::Script(script_def) = &node.definition {
            pending_scripts.push((node.id, id, script_def));
            continue;
        }
        let mut kind = match &node.definition {
            NodeDefinition::Sampler(sampler) => {
                let content =
                    bank.prepare(sampler, tuning, host)
                        .map_err(|source| Fault::Sampler {
                            node: node.id,
                            source,
                        })?;
                let mut kind = content.kind;
                if let IrNodeKind::Sampler { map, .. } = &mut kind {
                    *map = synth_engine_v2::sample::SampleMapRef::new(map_index);
                }
                map_index = map_index
                    .checked_add(1)
                    .ok_or(Fault::Overflow("map table"))?;
                builder = builder.sample_map(content.map);
                kind
            }
            _ => simple
                .get(&node.id)
                .copied()
                .flatten()
                .ok_or_else(|| unsupported(node.id, "prepared kind"))?,
        };
        if node.id == gate
            && let IrNodeKind::Sampler {
                pitch_tracking,
                fine_tune,
                map,
                level,
                velocity_sensitivity,
                start_offset,
                play_mode,
                direction,
            } = kind
        {
            kind = IrNodeKind::NoteSampler {
                pitch_tracking,
                fine_tune,
                map,
                level,
                velocity_sensitivity,
                start_offset,
                play_mode,
                direction,
            };
        }
        let logical = checked(LogicalNodeIdentity::new(ns, node.id.as_u64()))?;
        builder = builder.logical_node(id, logical, kind, ExecutionScope::Voice);
    }
    for sample in bank.samples() {
        builder = builder.sample(sample.clone());
    }
    // Allocate CoreNode addresses for active hosted Mod Matrix Scripts in deterministic route order.
    for route in &routes {
        let modulation::RouteSource::HostedScript { script_node } = route.source else {
            continue;
        };
        if authored.contains_key(&script_node) {
            continue;
        }
        let script_def = graph
            .nodes
            .iter()
            .find_map(|candidate| match &candidate.definition {
                NodeDefinition::ModMatrix(matrix) => matrix.slots().iter().find_map(|slot| {
                    slot.script
                        .as_ref()
                        .filter(|child| child.id() == script_node)
                        .map(|child| child.definition())
                }),
                _ => None,
            })
            .ok_or_else(|| unsupported(route.matrix, "modulation script binding"))?;
        let id = CoreNode::new(next);
        next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("execution node address"))?;
        if authored.insert(script_node, id)?.is_some() {
            return Err(unsupported(script_node, "duplicate executable identity"));
        }
        pending_scripts.push((script_node, id, script_def));
    }
    // Prepare active script sources early so we know every MacroSource they reference.
    use synth_engine_v2::oversampling::InstrumentRate;
    let rate = match instance.performance.oversampling {
        Oversampling::One => InstrumentRate::Base,
        Oversampling::Two => InstrumentRate::Double,
        Oversampling::Four => InstrumentRate::Quadruple,
    };
    let sample_rate = host.capabilities().sample_rate();
    let mut prepared_scripts = Vec::new();
    let mut needed_macros = [false; 6];
    for route in &routes {
        if let modulation::RouteSource::Macro(macro_source) = route.source {
            needed_macros[scripts::macro_index(macro_source)] = true;
        }
    }
    for (script_id, core_id, def) in pending_scripts {
        let script_rate = match def.domain() {
            synth_project_v2::scripts::ScriptDomain::Control => sample_rate,
            _ => rate
                .effective(sample_rate)
                .ok_or_else(|| unsupported(script_id, "audio script effective sample rate"))?,
        };
        let prepared = scripts::prepare_source(script_id, def, script_rate)?;
        for input in prepared.inputs() {
            if let synth_script_v2::compile::SourceInput::Macro(m) = input {
                needed_macros[scripts::macro_index(scripts::map_script_macro(*m))] = true;
            }
        }
        prepared_scripts.push((script_id, core_id, def, prepared));
    }
    // Synthesize deduplicated derived NoteSource / Controller nodes in canonical order.
    let instance_owner = checked(LogicalInstrumentIdentity::new(ns, instance.id.as_u64()))?;
    let mut macro_nodes: [Option<CoreNode>; 6] = [None; 6];
    for macro_source in scripts::ALL_MACROS {
        let idx = scripts::macro_index(macro_source);
        if !needed_macros[idx] {
            continue;
        }
        let (role, kind, scope) = scripts::macro_role_kind_scope(instance_owner, macro_source);
        let id = CoreNode::new(next);
        next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("derived macro node address"))?;
        let identity = checked(DerivedNodeIdentity::new(role))?;
        builder = builder.derived_node(id, identity, kind, scope);
        if derived.insert(identity, id)?.is_some() {
            return Err(unsupported(instance.id, "duplicate derived identity"));
        }
        macro_nodes[idx] = Some(id);
    }
    let core = |id: NodeId| {
        authored
            .get(&id)
            .copied()
            .ok_or_else(|| unsupported(id, "execution address"))
    };
    let mut fan_in_sums: Vec<((CoreNode, PortId, SignalDomain), CoreNode)> = Vec::new();
    let mut script_input_sums: Vec<((NodeId, &str), CoreNode)> = Vec::new();
    for edge in graph
        .edges
        .iter()
        .filter(|edge| active.contains(&edge.from.node) && active.contains(&edge.to.node))
    {
        let source = graph
            .nodes
            .iter()
            .find(|node| node.id == edge.from.node)
            .ok_or_else(|| unsupported(edge.id, "source"))?;
        let outlet = authored_outlet(&source.definition, edge.from.port.as_str())
            .ok_or_else(|| unsupported(edge.id, "source port"))?;
        let target = graph
            .nodes
            .iter()
            .find(|node| node.id == edge.to.node)
            .ok_or_else(|| unsupported(edge.id, "target"))?;
        if matches!(source.definition, NodeDefinition::StereoOutput(_)) {
            return Err(unsupported(edge.id, "terminating output source"));
        }
        let domain = if modulation::is_control_modulation_source(&source.definition)
            || matches!(
                simple.get(&source.id),
                Some(Some(IrNodeKind::ControlMixer { .. }))
            ) {
            SignalDomain::Control
        } else {
            SignalDomain::Audio
        };
        if let NodeDefinition::Script(script_def) = &target.definition {
            if !scripts::validate_script_input_port(script_def, edge.to.port.as_str(), domain) {
                return Err(unsupported(edge.id, "target port/domain"));
            }
            let fan_in = graph
                .edges
                .iter()
                .filter(|candidate| {
                    active.contains(&candidate.from.node) && candidate.to == edge.to
                })
                .count()
                > 1;
            if fan_in {
                let key = (edge.to.node, edge.to.port.as_str());
                let sum_id = if let Some(&(_, existing)) =
                    script_input_sums.iter().find(|&&(k, _)| k == key)
                {
                    existing
                } else {
                    let sum_id = CoreNode::new(next);
                    next = next
                        .checked_add(1)
                        .ok_or(Fault::Overflow("fan-in sum node address"))?;
                    let sum_kind = match domain {
                        SignalDomain::Audio => IrNodeKind::MonoSum,
                        SignalDomain::Control => IrNodeKind::ControlSum,
                        _ => return Err(unsupported(edge.id, "fan-in signal domain")),
                    };
                    builder = builder.node(sum_id, sum_kind, ExecutionScope::Voice);
                    script_input_sums.push((key, sum_id));
                    sum_id
                };
                builder = builder.connect(
                    (core(edge.from.node)?, outlet),
                    (sum_id, PortId::FIRST),
                    domain,
                );
            }
            // Standalone Script single input cables (or fan-in sums) are bound inside `builder.script`.
            continue;
        }
        let port = match (&target.definition, edge.to.port.as_str(), domain) {
            (NodeDefinition::Amplifier(_), "cv", SignalDomain::Control) => {
                synth_engine_v2::node::AMPLIFIER_CONTROL
            }
            (NodeDefinition::Amplifier(_), "in_l", SignalDomain::Audio) => {
                synth_engine_v2::node::AMPLIFIER_IN_L
            }
            (NodeDefinition::Amplifier(_), "in_r", SignalDomain::Audio) => {
                synth_engine_v2::node::AMPLIFIER_IN_R
            }
            (
                NodeDefinition::PadSynth(_)
                | NodeDefinition::SubOscillator(_)
                | NodeDefinition::AmFormant(_),
                "pitch_cv",
                SignalDomain::Control,
            ) => PortId::new(0),
            (
                NodeDefinition::SubOscillator(_) | NodeDefinition::MechanicalNoise(_),
                "level_cv",
                SignalDomain::Control,
            ) => PortId::new(1),
            (NodeDefinition::WavetableOscillator(_), "fm", SignalDomain::Control) => PortId::FIRST,
            (NodeDefinition::WavetableOscillator(_), "pos_cv", SignalDomain::Control) => {
                PortId::new(1)
            }
            (NodeDefinition::Mseg(_), "gate", SignalDomain::Control) => PortId::FIRST,
            (NodeDefinition::Mseg(_), "trigger", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::Noise(_), "level_cv", SignalDomain::Control) => PortId::FIRST,
            (NodeDefinition::Mixer(_), "in1", SignalDomain::Audio) => PortId::new(0),
            (NodeDefinition::Mixer(_), "in2", SignalDomain::Audio) => PortId::new(1),
            (NodeDefinition::Mixer(_), "in3", SignalDomain::Audio) => PortId::new(2),
            (NodeDefinition::Mixer(_), "in4", SignalDomain::Audio) => PortId::new(3),
            (NodeDefinition::Mixer(_), "in5", SignalDomain::Audio) => PortId::new(4),
            (NodeDefinition::Mixer(_), "in6", SignalDomain::Audio) => PortId::new(5),
            (NodeDefinition::Mixer(_), "in7", SignalDomain::Audio) => PortId::new(6),
            (NodeDefinition::Mixer(_), "in8", SignalDomain::Audio) => PortId::new(7),
            (NodeDefinition::AdditiveOsc(_), "freq_cv", SignalDomain::Control) => PortId::new(0),
            (
                NodeDefinition::AmFormant(_) | NodeDefinition::FormantFilter(_),
                "vowel_cv",
                SignalDomain::Control,
            ) => PortId::new(1),
            (NodeDefinition::MechanicalNoise(_), "trigger", SignalDomain::Control) => {
                PortId::new(0)
            }
            (
                NodeDefinition::RingMod(_)
                | NodeDefinition::LadderFilter(_)
                | NodeDefinition::FormantFilter(_)
                | NodeDefinition::BodyResonance(_)
                | NodeDefinition::EnvelopeFollower(_)
                | NodeDefinition::Filter(_)
                | NodeDefinition::Amplifier(_)
                | NodeDefinition::StereoOutput(_),
                "in",
                SignalDomain::Audio,
            ) => PortId::new(0),
            (NodeDefinition::StereoOutput(_), "in_l", SignalDomain::Audio) => PortId::new(1),
            (NodeDefinition::StereoOutput(_), "in_r", SignalDomain::Audio) => PortId::new(2),
            (NodeDefinition::RingMod(_), "freq_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::VectorMixer(_), "in_a", SignalDomain::Audio) => PortId::new(0),
            (NodeDefinition::VectorMixer(_), "in_b", SignalDomain::Audio) => PortId::new(1),
            (NodeDefinition::VectorMixer(_), "in_c", SignalDomain::Audio) => PortId::new(2),
            (NodeDefinition::VectorMixer(_), "in_d", SignalDomain::Audio) => PortId::new(3),
            (NodeDefinition::VectorMixer(_), "x_cv", SignalDomain::Control) => PortId::new(4),
            (NodeDefinition::VectorMixer(_), "y_cv", SignalDomain::Control) => PortId::new(5),
            (
                NodeDefinition::LadderFilter(_) | NodeDefinition::Filter(_),
                "cutoff_cv",
                SignalDomain::Control,
            ) => PortId::new(1),
            (NodeDefinition::Filter(_), "res_cv", SignalDomain::Control) => PortId::new(2),
            (
                NodeDefinition::Fooglers(_) | NodeDefinition::LaSynth(_),
                "in",
                SignalDomain::Audio,
            ) => PortId::FIRST,
            (NodeDefinition::KineticModulator(_), "trigger", SignalDomain::Control) => {
                PortId::FIRST
            }
            (NodeDefinition::KineticModulator(_), "duration_cv", SignalDomain::Control) => {
                PortId::new(1)
            }
            (NodeDefinition::ChaoticOsc(_), "reset", SignalDomain::Control) => PortId::FIRST,
            (NodeDefinition::ChaoticOsc(_), "rate_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::MathOscillator(_), "fm", SignalDomain::Control) => PortId::FIRST,
            (NodeDefinition::MathOscillator(_), "param_a", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::MathOscillator(_), "param_b", SignalDomain::Control) => PortId::new(2),
            (
                NodeDefinition::BeatDetector(_) | NodeDefinition::PitchTracker(_),
                "in",
                SignalDomain::Audio,
            ) => PortId::FIRST,
            (NodeDefinition::KeyboardPanner(_), "in", SignalDomain::Audio) => PortId::FIRST,
            (NodeDefinition::FractalOsc(_), "freq_cv", SignalDomain::Control) => PortId::FIRST,
            (
                NodeDefinition::Euclidean(_)
                | NodeDefinition::RandomGates(_)
                | NodeDefinition::TuringMachine(_),
                "clock",
                SignalDomain::Control,
            ) => PortId::FIRST,
            (NodeDefinition::GranularOsc(_), "pitch_cv", SignalDomain::Control) => PortId::FIRST,
            (NodeDefinition::GranularOsc(_), "pos_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::GranularOsc(_), "density_cv", SignalDomain::Control) => PortId::new(2),
            (NodeDefinition::VocalTract(_), "tongue_cv", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::VocalTract(_), "lips_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::VocalTract(_), "nasality_cv", SignalDomain::Control) => PortId::new(2),
            (NodeDefinition::SpatialPanner(_), "in", SignalDomain::Audio) => PortId::new(0),
            (NodeDefinition::SpatialPanner(_), "x_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::SpatialPanner(_), "y_cv", SignalDomain::Control) => PortId::new(2),
            (NodeDefinition::SpatialPanner(_), "z_cv", SignalDomain::Control) => PortId::new(3),
            (NodeDefinition::SpatialPanner(_), "distance_cv", SignalDomain::Control) => {
                PortId::new(4)
            }
            (NodeDefinition::Fof(_), "pitch_cv", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::Fof(_), "vowel_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::Fof(_), "breath_cv", SignalDomain::Control) => PortId::new(2),
            (NodeDefinition::VoiceSynth(_), "pitch_cv", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::VoiceSynth(_), "vowel_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::VoiceSynth(_), "breath_cv", SignalDomain::Control) => PortId::new(2),
            (NodeDefinition::SidOscillator(_), "fm", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::SidOscillator(_), "pwm", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::SidOscillator(_), "sync", SignalDomain::Audio) => PortId::new(2),
            (NodeDefinition::SidOscillator(_), "ring", SignalDomain::Audio) => PortId::new(3),
            (NodeDefinition::SidOscillator(_), "test", SignalDomain::Control) => PortId::new(4),
            (NodeDefinition::Oscillator(_), "fm", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::Oscillator(_), "pm", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::Oscillator(_), "pwm", SignalDomain::Control) => PortId::new(2),
            (NodeDefinition::Oscillator(_), "cross_mod", SignalDomain::Control) => PortId::new(3),
            (NodeDefinition::Oscillator(_), "sync", SignalDomain::Audio) => PortId::new(4),
            (NodeDefinition::DriftGenerator(_), "rate_cv", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::Lfo(_), "retrigger", SignalDomain::Control) => PortId::new(0),
            (NodeDefinition::Lfo(_), "rate_cv", SignalDomain::Control) => PortId::new(1),
            (NodeDefinition::SignalMonitor(_), "in", SignalDomain::Audio) => PortId::FIRST,
            _ => {
                oscillator_audio_modulation_port(&target.definition, edge.to.port.as_str(), domain)
                    .or_else(|| {
                        control_mixer_input_port(
                            &target.definition,
                            target.id,
                            edge.to.port.as_str(),
                            domain,
                            &simple,
                        )
                    })
                    .ok_or_else(|| unsupported(edge.id, "target port/domain"))?
            }
        };
        let target_core = core(edge.to.node)?;
        let fan_in = graph
            .edges
            .iter()
            .filter(|candidate| active.contains(&candidate.from.node) && candidate.to == edge.to)
            .count()
            > 1;
        if fan_in {
            let key = (target_core, port, domain);
            let sum_id = if let Some(&(_, existing)) = fan_in_sums.iter().find(|&&(k, _)| k == key)
            {
                existing
            } else {
                let sum_id = CoreNode::new(next);
                next = next
                    .checked_add(1)
                    .ok_or(Fault::Overflow("fan-in sum node address"))?;
                let sum_kind = match domain {
                    SignalDomain::Audio => IrNodeKind::MonoSum,
                    SignalDomain::Control => IrNodeKind::ControlSum,
                    _ => return Err(unsupported(edge.id, "fan-in signal domain")),
                };
                builder = builder
                    .node(sum_id, sum_kind, ExecutionScope::Voice)
                    .connect((sum_id, PortId::FIRST), (target_core, port), domain);
                fan_in_sums.push((key, sum_id));
                sum_id
            };
            builder = builder.connect(
                (core(edge.from.node)?, outlet),
                (sum_id, PortId::FIRST),
                domain,
            );
        } else {
            builder = builder.connect((core(edge.from.node)?, outlet), (target_core, port), domain);
        }
    }
    // Compile and install every active standalone and hosted Script after fan-in sum synthesis.
    let mut script_prepass_safe: Vec<(NodeId, bool)> = Vec::new();
    for (script_id, core_id, def, prepared) in prepared_scripts {
        let (program, prepass_safe) = scripts::compile_script(
            scripts::ScriptGraph {
                snapshot,
                graph,
                active: &active,
                authored: &authored,
                macros: &macro_nodes,
                script_input_sums: &script_input_sums,
            },
            script_id,
            core_id,
            def,
            prepared,
        )?;
        script_prepass_safe.push((script_id, prepass_safe));
        builder = builder.script(program, ExecutionScope::Voice);
    }
    // Track already-emitted `CurrentQuantum` routes on the stack (zero heap allocation)
    // so cyclic modulator routes automatically fall back to `PreviousQuantum`.
    const MAX_TRACKED_ROUTES: usize = 256;
    if routes.len() > MAX_TRACKED_ROUTES {
        return Err(Fault::Overflow("modulation cycle tracking routes"));
    }
    let mut current_quantum = [false; MAX_TRACKED_ROUTES];
    let creates_current_cycle = |routes: &[modulation::Route],
                                 is_current: &[bool],
                                 src: NodeId,
                                 dst: NodeId|
     -> Result<bool> {
        if src == dst {
            return Ok(true);
        }
        let mut frontier = [dst; MAX_TRACKED_ROUTES];
        let mut len = 1_usize;
        let mut cursor = 0_usize;
        while cursor < len {
            let cur = frontier[cursor];
            cursor += 1;
            for (prev, &emitted) in routes.iter().zip(is_current.iter()) {
                if !emitted {
                    continue;
                }
                let Some(from) = prev.signal_source_node() else {
                    continue;
                };
                if from == cur {
                    let to = prev.target;
                    if to == src {
                        return Ok(true);
                    }
                    if !frontier[..len].contains(&to) {
                        if len >= frontier.len() {
                            return Err(Fault::Overflow("modulation cycle search frontier"));
                        }
                        frontier[len] = to;
                        len += 1;
                    }
                }
            }
        }
        Ok(false)
    };
    for (route_index, route) in routes.iter().enumerate() {
        match route.source {
            modulation::RouteSource::Signal { node, port } => {
                let prepass_source = scripts::is_prepass_signal_node(graph, node)
                    || script_prepass_safe
                        .iter()
                        .any(|&(id, safe)| id == node && safe);
                let timing = if prepass_source
                    && !creates_current_cycle(
                        &routes[..route_index],
                        &current_quantum[..route_index],
                        node,
                        route.target,
                    )? {
                    current_quantum[route_index] = true;
                    synth_engine_v2::ir::ModulationTiming::CurrentQuantum
                } else {
                    synth_engine_v2::ir::ModulationTiming::PreviousQuantum
                };
                builder = builder.modulate_with_timing(
                    (core(node)?, port),
                    (core(route.target)?, route.parameter),
                    route.depth,
                    timing,
                );
            }
            modulation::RouteSource::Macro(macro_source) => {
                let macro_core = macro_nodes[scripts::macro_index(macro_source)]
                    .ok_or_else(|| unsupported(route.matrix, "modulation macro binding"))?;
                builder = builder.modulate_with_timing(
                    (macro_core, PortId::FIRST),
                    (core(route.target)?, route.parameter),
                    route.depth,
                    synth_engine_v2::ir::ModulationTiming::CurrentQuantum,
                );
            }
            modulation::RouteSource::Parameter {
                node,
                parameter,
                read,
            } => {
                builder = builder.modulate_from_parameter(
                    (core(node)?, parameter),
                    read,
                    (core(route.target)?, route.parameter),
                    route.depth,
                );
            }
            modulation::RouteSource::HostedScript { script_node } => {
                let prepass_source = script_prepass_safe
                    .iter()
                    .any(|&(id, safe)| id == script_node && safe);
                let timing = if prepass_source
                    && !creates_current_cycle(
                        &routes[..route_index],
                        &current_quantum[..route_index],
                        script_node,
                        route.target,
                    )? {
                    current_quantum[route_index] = true;
                    synth_engine_v2::ir::ModulationTiming::CurrentQuantum
                } else {
                    synth_engine_v2::ir::ModulationTiming::PreviousQuantum
                };
                builder = builder.modulate_with_timing(
                    (core(script_node)?, PortId::FIRST),
                    (core(route.target)?, route.parameter),
                    route.depth,
                    timing,
                );
            }
        }
    }
    let endpoint = graph
        .output
        .as_ref()
        .ok_or_else(|| unsupported(graph.id, "output"))?;
    let endpoint_is_control = graph
        .nodes
        .iter()
        .find(|node| node.id == endpoint.node)
        .is_some_and(|node| modulation::is_control_modulation_source(&node.definition))
        || matches!(
            simple.get(&endpoint.node),
            Some(Some(IrNodeKind::ControlMixer { .. }))
        );
    if endpoint_is_control {
        return Err(unsupported(graph.id, "control output is not audio"));
    }
    let mut previous = core(endpoint.node)?;
    let mut previous_port = graph
        .nodes
        .iter()
        .find(|n| n.id == endpoint.node)
        .and_then(|n| authored_outlet(&n.definition, endpoint.port.as_str()))
        .ok_or_else(|| unsupported(graph.id, "output port"))?;
    let gate_address = core(gate)?;
    let patch_owner = checked(LogicalPatchIdentity::new(ns, instance.patch.id.as_u64()))?;
    let channel_owner = checked(LogicalChannelIdentity::new(
        ns,
        instance.channel.id.as_u64(),
    ))?;
    let master_owner = checked(LogicalBusIdentity::new(ns, data.master.id.as_u64()))?;
    for stage in route.stages(policy) {
        let (role, kind, scope) = match stage {
            PerformanceStage::PatchTrim => (
                DerivedNodeRole::PatchOutputTrim { owner: patch_owner },
                IrNodeKind::Trim {
                    level: amplitude(instance.patch.output_trim.as_gain().as_f32())?,
                },
                ExecutionScope::Voice,
            ),
            PerformanceStage::Velocity => (
                DerivedNodeRole::InstrumentVelocity {
                    owner: instance_owner,
                },
                IrNodeKind::StereoVelocityScaler {
                    sensitivity: unit(
                        instance
                            .performance
                            .velocity_amp_sensitivity
                            .as_normalized()
                            .as_f32(),
                    )?,
                },
                ExecutionScope::Voice,
            ),
            PerformanceStage::TrackMix => {
                let GraphRoute::Arrangement(binding) = route else {
                    return Err(unsupported(instance.id, "audition track mix"));
                };
                let track_owner =
                    checked(LogicalTrackIdentity::new(ns, binding.track.id.as_u64()))?;
                (
                    if binding.shared_tracks {
                        DerivedNodeRole::SharedInstanceTrackMix {
                            owner: instance_owner,
                        }
                    } else {
                        DerivedNodeRole::TrackPerformanceMix { owner: track_owner }
                    },
                    IrNodeKind::Balance {
                        level: amplitude(binding.track.mix.volume.as_normalized().as_f32())?,
                        pan: pan(binding.track.mix.pan.as_f32())?,
                        muted: binding.track.mix.mute,
                    },
                    ExecutionScope::Voice,
                )
            }
            PerformanceStage::InstanceTrim => (
                DerivedNodeRole::InstanceTrim {
                    owner: instance_owner,
                },
                IrNodeKind::Trim {
                    level: amplitude(instance.trim.as_gain().as_f32())?,
                },
                ExecutionScope::InstrumentInstance,
            ),
            PerformanceStage::ChannelMix => (
                DerivedNodeRole::ChannelMix {
                    owner: channel_owner,
                },
                IrNodeKind::Channel {
                    fader: amplitude(instance.channel.mix.volume.as_normalized().as_f32())?,
                    pan: pan(instance.channel.mix.pan.as_f32())?,
                    muted: instance.channel.mix.mute,
                },
                ExecutionScope::Channel(ChannelTag::new(0)),
            ),
            PerformanceStage::ChannelLimiter => (
                DerivedNodeRole::ChannelLimiter {
                    owner: channel_owner,
                },
                IrNodeKind::SoftClip,
                ExecutionScope::Channel(ChannelTag::new(0)),
            ),
            PerformanceStage::MasterFader => (
                DerivedNodeRole::MasterFader {
                    owner: master_owner,
                },
                if allow_runtime_mod_grids && mod_grids::targets_master_volume_runtime(snapshot) {
                    IrNodeKind::MasterGain { level: master_gain }
                } else {
                    IrNodeKind::Trim { level: master_gain }
                },
                ExecutionScope::Global,
            ),
            PerformanceStage::MasterLimiter => (
                DerivedNodeRole::MasterLimiter {
                    owner: master_owner,
                },
                IrNodeKind::HardClamp,
                ExecutionScope::Global,
            ),
            PerformanceStage::MasterMonitor => (
                DerivedNodeRole::MasterMonitor {
                    owner: master_owner,
                },
                IrNodeKind::StereoMonitor,
                ExecutionScope::Global,
            ),
            PerformanceStage::Output => (
                DerivedNodeRole::GraphOutput {
                    owner: checked(LogicalGraphIdentity::new(
                        ns,
                        data.master.effects.id.as_u64(),
                    ))?,
                },
                IrNodeKind::Output,
                ExecutionScope::Global,
            ),
        };
        if matches!(role, DerivedNodeRole::ChannelMix { .. }) {
            (builder, previous) =
                channel_effects.emit(builder, previous, &mut next, &mut authored)?;
        }
        if matches!(role, DerivedNodeRole::MasterFader { .. }) {
            (builder, previous) =
                master_effects.emit(builder, previous, &mut next, &mut authored)?;
        }
        let id = CoreNode::new(next);
        next = next
            .checked_add(1)
            .ok_or(Fault::Overflow("derived node address"))?;
        let identity = checked(DerivedNodeIdentity::new(role))?;
        builder = builder.derived_node(id, identity, kind, scope).connect(
            (previous, previous_port),
            (id, PortId::FIRST),
            SignalDomain::Audio,
        );
        if derived.insert(identity, id)?.is_some() {
            return Err(unsupported(instance.id, "duplicate derived identity"));
        }
        previous = id;
        previous_port = PortId::FIRST;
    }
    if instance.performance.sidechain.as_ref().is_some_and(|tap| {
        tap.owner == synth_project_v2::document::AudioTapOwner::Channel(instance.channel.id)
    }) {
        builder = effects::connect_detectors(builder, snapshot, instance, &authored, &derived)?;
    }
    let voices = route.voices(ownership)?;
    let mut declarations = match route {
        GraphRoute::Arrangement(_) => {
            ownership.declarations(voices, stealing_policy(instance, ownership)?)?
        }
        GraphRoute::Audition(_) => {
            let capacity = HeldNoteCount::measured(voices.get());
            let mut producers =
                source_storage::reserve(SourceStorageEntries::new(1), "audition producer")?;
            source_storage::push(
                &mut producers,
                NoteProducerDeclaration {
                    compiled: false,
                    simultaneous_notes: capacity,
                    simultaneous_holds: EventCount::measured(voices.get()),
                },
                "audition producer",
            )?;
            PlanDeclarations {
                note_producers: producers,
                held_notes: capacity,
                voices_per_instrument: voices,
                stealing: stealing_policy(instance, ownership)?,
                ..PlanDeclarations::default()
            }
        }
    };
    if builder.needs_delay_clock() {
        declarations.delay_clock = Some(std::sync::Arc::new(sources::tempo(
            snapshot,
            host,
            limits.clock,
        )?));
    }
    let instrument_glide = instance
        .performance
        .glide_override
        .unwrap_or(data.default_glide);
    let prepared_glide = checked(synth_engine_v2::quantities::Seconds::new(
        instrument_glide.as_seconds().as_f32(),
    ))?;
    let ir = ir_storage::checked_ir(
        builder
            .instrument_performance(
                ExecutionScope::Voice,
                prepared_tuning,
                prepared_glide,
                rate,
                voice_allocation(instance),
            )
            .declaring(declarations)
            .build(),
    )?;
    core_quote.check_graph(&ir)?;
    let mut lowered_nodes = source_storage::reserve(graph_quote.node_entries(), "lowered nodes")?;
    for node in ir.nodes() {
        source_storage::push(&mut lowered_nodes, *node, "lowered nodes")?;
    }
    let mut lowered_edges = source_storage::reserve(graph_quote.edge_entries(), "lowered edges")?;
    for edge in ir.edges() {
        source_storage::push(&mut lowered_edges, *edge, "lowered edges")?;
    }
    if routes.len() != ir.modulations().len() {
        return Err(unsupported(graph.id, "modulation record count"));
    }
    let mut modulations =
        source_storage::reserve(graph_quote.modulation_entries(), "lowered modulations")?;
    for (route, ir) in routes.iter().zip(ir.modulations()) {
        source_storage::push(
            &mut modulations,
            LoweredModulation::new(route.identity, *ir),
            "lowered modulations",
        )?;
    }
    let mut matrices = NativeSet::prepare(
        BindingEntries::new(graph.nodes.len()),
        "modulation matrices",
    )?;
    for route in &routes {
        matrices.insert(route.matrix)?;
    }
    let mut dispositions =
        source_storage::reserve(graph_quote.disposition_entries(), "graph dispositions")?;
    source_storage::push(
        &mut dispositions,
        Disposition::UnqualifiedWholePerformance,
        "graph dispositions",
    )?;
    if let Some(disposition) = stealing_disposition(instance) {
        source_storage::push(&mut dispositions, disposition, "graph dispositions")?;
    }
    if let Some(disposition) = master_disposition {
        source_storage::push(&mut dispositions, disposition, "graph dispositions")?;
    }
    for disposition in channel_effects
        .dispositions()
        .iter()
        .chain(master_effects.dispositions())
    {
        source_storage::push(&mut dispositions, disposition.clone(), "graph dispositions")?;
    }
    for node in matrices.iter().copied() {
        source_storage::push(
            &mut dispositions,
            Disposition::ModulationContainer(node),
            "graph dispositions",
        )?;
    }
    for node in graph
        .nodes
        .iter()
        .filter(|node| !active.contains(&node.id) && !matrices.contains(&node.id))
    {
        source_storage::push(
            &mut dispositions,
            Disposition::InertNode(node.id),
            "graph dispositions",
        )?;
    }
    Ok(GraphIrProduct {
        ir,
        gate: gate_address,
        gate_source: gate,
        authored,
        derived,
        lowered_nodes,
        lowered_edges,
        modulations,
        dispositions,
    })
}

pub fn compile(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    host: HostProfile,
    limits: NativeLimits,
    policy: MixPolicy,
) -> Result<NativeProgram> {
    sources::compile(
        snapshot,
        requests,
        host,
        limits,
        policy,
        VoiceOwnership::Exclusive,
    )
}

#[cfg(all(test, feature = "mixed-source-rehearsal"))]
pub fn compile_mixed(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    host: HostProfile,
    limits: NativeLimits,
    policy: MixPolicy,
    split: MixedVoiceSplit,
) -> Result<NativeProgram> {
    sources::compile(
        snapshot,
        requests,
        host,
        limits,
        policy,
        VoiceOwnership::Mixed(split),
    )
}

#[cfg(any(not(test), feature = "mixed-source-rehearsal"))]
#[path = "owned_patch_jobs.rs"]
pub mod jobs;

#[test]
fn audition_quotes_omit_exactly_the_track_stage() {
    use crate::owned_patch_cases::{capture, fixture, limits, profile};
    let (data, assets) = fixture();
    let snapshot = capture(data, assets);
    let instance = &snapshot.document().data().instruments[0];
    let track = bind_instance(&snapshot, instance.id).unwrap();
    let preview = GraphRoute::Audition(instance);
    let policy = MixPolicy::FloatHeadroom;
    let ownership = VoiceOwnership::Exclusive;
    let quote = |route| {
        NativeGraphArrayStorageQuote::for_binding(&snapshot, route, policy, ownership).unwrap()
    };
    let full = quote(GraphRoute::Arrangement(&track));
    let live = quote(preview);
    assert_eq!(live.node_entries().get() + 1, full.node_entries().get());
    assert_eq!(live.edge_entries().get() + 1, full.edge_entries().get());
    let graph =
        lower_graph_ir(&snapshot, preview, profile(), &limits(), policy, ownership).unwrap();
    assert_eq!(
        graph.ir.voice_instances(),
        preview.voices(ownership).unwrap()
    );
    #[cfg(feature = "mixed-source-rehearsal")]
    {
        let one = HeldNoteCount::measured(1);
        let mixed = VoiceOwnership::Mixed(MixedVoiceSplit::new(one, one).unwrap());
        let check_refusal = |error| {
            assert!(matches!(error, Some(Fault::Unsupported {
                owner, field: "preview requires exclusive ownership",
            }) if owner == EntityIdentity::of(instance.id)));
        };
        check_refusal(
            NativeGraphArrayStorageQuote::for_binding(&snapshot, preview, policy, mixed).err(),
        );
        check_refusal(
            lower_graph_ir(&snapshot, preview, profile(), &limits(), policy, mixed).err(),
        );
    }
    assert_eq!(graph.ir.nodes().len(), live.node_entries().get());
    assert_eq!(graph.ir.edges().len(), live.edge_entries().get());
}
