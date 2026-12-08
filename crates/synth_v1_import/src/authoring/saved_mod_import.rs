//! One private Mod Grid source reservation and finalization inside project import.
use super::{
    copy::legacy_modules::{
        LegacyModuleAddress, LegacyModuleIdentityPlan, LegacyModuleInstance,
        library::instruments::{
            LegacyInstrumentGraphContext, LegacyInstrumentImportReport,
            mixer::{LegacyMixerImportReport, song::timeline::note_pool::LegacyNotePoolJoinError},
        },
    },
    copy::legacy_sampler::{
        LegacySamplerBindingCount, LegacySamplerBindingPlan, LegacySamplerMapBinding,
    },
    saved_legacy_project::LegacyProjectSourceError,
    saved_mod_pool::*,
    saved_parameters::{
        SavedNativeParameters, SavedParameterBytes, SavedParameterCount, SavedParameterLimits,
        prepare_saved_mod_grid_parameters,
    },
};
use std::{collections::BTreeMap, sync::Arc};
use synth_core::{
    ModuleDescriptor, PortDirection,
    params::{ModuleType, Param},
};
use synth_project_v2::{
    authoring::{AllocationAuthority, revision::ProjectSnapshot},
    automation::{AbsoluteTarget, TargetOwner},
    document::{AudioTap, AudioTapOwner, ProjectCandidate, TapPosition},
    editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout, NodeLayout},
    graph::GraphEndpoint,
    identity::{EdgeId, EditorLayoutId, GraphId, NodeId, ScriptStateId},
    mod_grid::*,
    parameter_reference::ParameterSelector,
    timeline::{MixParameter, RelativeTarget},
    values::{ParameterKey, PortKey},
};
type Result<T> = std::result::Result<T, LegacyProjectSourceError>;
fn bad(reason: impl Into<String>) -> LegacyProjectSourceError {
    LegacyProjectSourceError::Field {
        field: "mod_graphs".to_owned(),
        reason: reason.into(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyScopedModNodeKey {
    pub graph: LegacyModGraphKey,
    pub node: LegacyModNodeKey,
}
#[derive(Debug, Clone)]
pub struct LegacyModModuleContext {
    pub source: LegacyScopedModNodeKey,
    pub kind: ModuleType,
    pub constructor: Vec<Param>,
    pub descriptor: ModuleDescriptor,
    pub effective: Vec<Param>,
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct LegacyModGraphBinding {
    source: LegacyModGraphKey,
    graph: GraphId,
    layout: EditorLayoutId,
}
impl LegacyModGraphBinding {
    pub const fn source(&self) -> LegacyModGraphKey {
        self.source
    }
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub const fn layout(&self) -> EditorLayoutId {
        self.layout
    }
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct LegacyModNodeBinding {
    source: LegacyScopedModNodeKey,
    node: NodeId,
}
impl LegacyModNodeBinding {
    pub const fn source(&self) -> LegacyScopedModNodeKey {
        self.source
    }
    pub const fn node(&self) -> NodeId {
        self.node
    }
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct LegacyModEdgeBinding {
    graph: LegacyModGraphKey,
    source: LegacyModSourceIndex,
    edge: EdgeId,
}
impl LegacyModEdgeBinding {
    pub const fn graph(&self) -> LegacyModGraphKey {
        self.graph
    }
    pub const fn source(&self) -> LegacyModSourceIndex {
        self.source
    }
    pub const fn edge(&self) -> EdgeId {
        self.edge
    }
}
#[derive(Debug)]
#[must_use]
/// ```compile_fail,E0599
/// use synth_v1_import::authoring::saved_mod_import::LegacyModImportReport;
/// fn bypass(report: &LegacyModImportReport) { let _ = report.prepare(); }
/// ```
pub struct LegacyModImportReport {
    graphs: Vec<LegacyModGraphBinding>,
    nodes: Vec<LegacyModNodeBinding>,
    edges: Vec<LegacyModEdgeBinding>,
}
impl LegacyModImportReport {
    pub fn graphs(&self) -> &[LegacyModGraphBinding] {
        &self.graphs
    }
    pub fn nodes(&self) -> &[LegacyModNodeBinding] {
        &self.nodes
    }
    pub fn edges(&self) -> &[LegacyModEdgeBinding] {
        &self.edges
    }
}
/// Plain conversion evidence, without any owner, draft or preparation method.
#[derive(Debug)]
#[must_use]
pub struct LegacyModModuleReport {
    source: LegacyScopedModNodeKey,
    node: NodeId,
    parameters: Vec<super::saved_parameters::SavedParameterResolution>,
    defaulted_fields: Vec<String>,
    sampler: Option<LegacyModSamplerReport>,
    host_address: Option<LegacyModuleAddress>,
    ignored_parameters: Vec<LegacyModIgnoredParameter>,
}
impl LegacyModModuleReport {
    pub const fn source(&self) -> LegacyScopedModNodeKey {
        self.source
    }
    pub const fn node(&self) -> NodeId {
        self.node
    }
    pub fn parameters(&self) -> &[super::saved_parameters::SavedParameterResolution] {
        &self.parameters
    }
    pub fn defaulted_fields(&self) -> &[String] {
        &self.defaulted_fields
    }
    pub const fn sampler(&self) -> Option<&LegacyModSamplerReport> {
        self.sampler.as_ref()
    }
    /// Temporary V1 host address, never a native identity or execution order.
    pub const fn host_address(&self) -> Option<LegacyModuleAddress> {
        self.host_address
    }
    pub fn ignored_parameters(&self) -> &[LegacyModIgnoredParameter] {
        &self.ignored_parameters
    }
}
/// Ignored by the fresh V1 host; retained as an inactive native Script value.
#[derive(Debug)]
#[must_use]
pub struct LegacyModIgnoredParameter {
    key: String,
    raw: String,
    parameter: synth_project_v2::scripts::ScriptParameterId,
}
impl LegacyModIgnoredParameter {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn parameter(&self) -> synth_project_v2::scripts::ScriptParameterId {
        self.parameter
    }
}
struct InactiveScriptParameters {
    state: synth_project_v2::script_parameters::ScriptParameterState,
    reports: Vec<LegacyModIgnoredParameter>,
}
impl InactiveScriptParameters {
    fn capture(module: &LegacyModModule) -> Result<Self> {
        use synth_project_v2::{
            script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
            scripts::ScriptParameterHistory,
        };
        let names = module
            .parameters()
            .keys()
            .map(|key| {
                ParameterKey::try_from(key.clone())
                    .map_err(|_| bad("inactive Script parameter name is invalid"))
            })
            .collect::<Result<Vec<_>>>()?;
        let history = ScriptParameterHistory::empty()
            .reserve(names.iter().cloned())
            .map_err(|e| bad(e.to_string()))?;
        let mut values = Vec::new();
        let mut reports = Vec::new();
        for (name, (key, value)) in names.iter().zip(module.parameters()) {
            let parameter = history
                .get(name)
                .ok_or_else(|| bad("missing inactive Script reservation"))?;
            values.push(ScriptStoredValue {
                id: parameter,
                value: ScriptKnobValue::try_from(value.value().as_f32())
                    .map_err(|e| bad(e.to_string()))?,
            });
            reports.push(LegacyModIgnoredParameter {
                key: key.clone(),
                raw: value.raw().to_owned(),
                parameter,
            });
        }
        Ok(Self {
            state: ScriptParameterState::new(history, values).map_err(|e| bad(e.to_string()))?,
            reports,
        })
    }
}
/// Authored sample ownership and numeric selection; no runtime hydration claim.
#[derive(Debug)]
#[must_use]
pub struct LegacyModSamplerReport {
    binding: LegacySamplerMapBinding,
    references: Vec<super::saved_parameters::sampler::SavedSamplerReferenceUpdate>,
}
impl LegacyModSamplerReport {
    pub const fn binding(&self) -> LegacySamplerMapBinding {
        self.binding
    }
    pub fn references(&self) -> &[super::saved_parameters::sampler::SavedSamplerReferenceUpdate] {
        &self.references
    }
    pub fn selection_was_defaulted(&self) -> bool {
        self.references.is_empty()
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyModPortDisposition {
    Exact,
    IgnoredCheapSourceLabel,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyModPortReport {
    edge: EdgeId,
    raw: String,
    projected: PortKey,
    disposition: LegacyModPortDisposition,
}
impl LegacyModPortReport {
    pub const fn edge(&self) -> EdgeId {
        self.edge
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub fn projected(&self) -> &PortKey {
        &self.projected
    }
    pub const fn disposition(&self) -> LegacyModPortDisposition {
        self.disposition
    }
}
#[derive(Debug, Default)]
pub(crate) struct ModFinalizationEvidence {
    modules: Vec<LegacyModModuleReport>,
    ports: Vec<LegacyModPortReport>,
}
pub(crate) struct ModImportEnvironment<'a> {
    pub(crate) instruments: &'a LegacyInstrumentImportReport,
    pub(crate) mixer: &'a LegacyMixerImportReport,
    pub(crate) destination: ProjectSnapshot,
    pub(crate) sampler_bindings: &'a [LegacySamplerMapBinding],
}
/// Checked project-data conversion only; this is not runtime hosting/fidelity proof.
#[derive(Debug)]
#[must_use]
/// ```compile_fail,E0599
/// use synth_project_v2::authoring::revision::DocumentRevisionOwner;
/// use synth_v1_import::authoring::saved_mod_import::LegacyModPreparationReport;
/// fn bypass(report: &LegacyModPreparationReport, owner: &DocumentRevisionOwner) {
///     let _ = report.check_destination(owner);
/// }
/// ```
pub struct LegacyModPreparationReport {
    bindings: Arc<LegacyModImportReport>,
    source: Arc<SavedLegacyModPool>,
    modules: Vec<LegacyModModuleReport>,
    ports: Vec<LegacyModPortReport>,
}
impl LegacyModPreparationReport {
    pub fn ports(&self) -> &[LegacyModPortReport] {
        &self.ports
    }
    pub fn bindings(&self) -> &LegacyModImportReport {
        &self.bindings
    }
    pub fn source(&self) -> &SavedLegacyModPool {
        &self.source
    }
    pub fn modules(&self) -> &[LegacyModModuleReport] {
        &self.modules
    }
}
#[derive(Debug)]
pub(crate) struct ModImportPlan {
    source: Arc<SavedLegacyModPool>,
    report: Arc<LegacyModImportReport>,
    script_states: BTreeMap<LegacyScopedModNodeKey, ScriptStateId>,
}
struct ModGridModuleBindings {
    matrix: Arc<super::saved_parameters::matrix::MatrixBindings>,
    addresses: BTreeMap<LegacyScopedModNodeKey, LegacyModuleAddress>,
}
impl ModImportPlan {
    pub(crate) fn reserve(
        candidate: &mut ProjectCandidate,
        source: SavedLegacyModPool,
    ) -> std::result::Result<Self, LegacyNotePoolJoinError> {
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        let mut report = LegacyModImportReport {
            graphs: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
        };
        let mut script_states = BTreeMap::new();
        for graph in source.graphs() {
            report.graphs.push(LegacyModGraphBinding {
                source: graph.key(),
                graph: batch.allocate()?,
                layout: batch.allocate()?,
            });
            for (&node, config) in graph.nodes() {
                report.nodes.push(LegacyModNodeBinding {
                    source: LegacyScopedModNodeKey {
                        graph: graph.key(),
                        node,
                    },
                    node: batch.allocate()?,
                });
                if matches!(config.config(), LegacyModConfig::Module(module) if module.kind() == ModuleType::Script)
                {
                    script_states.insert(
                        LegacyScopedModNodeKey {
                            graph: graph.key(),
                            node,
                        },
                        batch.allocate()?,
                    );
                }
            }
            for edge in graph.connections() {
                report.edges.push(LegacyModEdgeBinding {
                    graph: graph.key(),
                    source: edge.source_index(),
                    edge: batch.allocate()?,
                });
            }
        }
        candidate.allocation = batch.candidate_snapshot(&authority)?;
        Ok(Self {
            source: Arc::new(source),
            report: Arc::new(report),
            script_states,
        })
    }
    pub(crate) fn source(&self) -> &SavedLegacyModPool {
        &self.source
    }
    pub(crate) fn report(&self) -> &Arc<LegacyModImportReport> {
        &self.report
    }
    pub(crate) fn prepared_report(
        &self,
        records: ModFinalizationEvidence,
    ) -> Arc<LegacyModPreparationReport> {
        Arc::new(LegacyModPreparationReport {
            bindings: Arc::clone(&self.report),
            source: Arc::clone(&self.source),
            modules: records.modules,
            ports: records.ports,
        })
    }
    fn node(&self, source: LegacyScopedModNodeKey) -> Result<NodeId> {
        self.report
            .nodes
            .iter()
            .find(|row| row.source == source)
            .map(|row| row.node)
            .ok_or_else(|| bad("missing private node reservation"))
    }
    fn module_bindings(
        &self,
        graph: &LegacyPooledModGraph,
        contexts: &BTreeMap<LegacyScopedModNodeKey, LegacyModModuleContext>,
    ) -> Result<ModGridModuleBindings> {
        let mut counters = BTreeMap::new();
        let mut entries = Vec::new();
        let mut addresses = BTreeMap::new();
        for (&key, node) in graph.nodes() {
            let LegacyModConfig::Module(module) = node.config() else {
                continue;
            };
            // Every currently admitted family is factory-hosted. Other kinds
            // refuse before publication and cannot qualify a Matrix endpoint.
            if !matches!(
                module.kind(),
                ModuleType::Amplifier
                    | ModuleType::AudioInput
                    | ModuleType::Envelope
                    | ModuleType::Filter
                    | ModuleType::Lfo
                    | ModuleType::Mixer
                    | ModuleType::Mseg
                    | ModuleType::Noise
                    | ModuleType::Oscillator
                    | ModuleType::StereoOutput
                    | ModuleType::BeatDetector
                    | ModuleType::ChaoticOsc
                    | ModuleType::Euclidean
                    | ModuleType::Fof
                    | ModuleType::Fooglers
                    | ModuleType::FractalOsc
                    | ModuleType::GranularOsc
                    | ModuleType::KeyboardPanner
                    | ModuleType::KineticModulator
                    | ModuleType::LaSynth
                    | ModuleType::MathOscillator
                    | ModuleType::PadSynth
                    | ModuleType::PitchTracker
                    | ModuleType::RandomGates
                    | ModuleType::SidOscillator
                    | ModuleType::SpatialPanner
                    | ModuleType::TuringMachine
                    | ModuleType::VectorMixer
                    | ModuleType::VocalTract
                    | ModuleType::VoiceSynth
                    | ModuleType::SubOscillator
                    | ModuleType::AdditiveOsc
                    | ModuleType::AmFormant
                    | ModuleType::MechanicalNoise
                    | ModuleType::RingMod
                    | ModuleType::LadderFilter
                    | ModuleType::FormantFilter
                    | ModuleType::BodyResonance
                    | ModuleType::EnvelopeFollower
                    | ModuleType::DriftGenerator
                    | ModuleType::WavetableOsc
                    | ModuleType::Sampler
                    | ModuleType::Script
                    | ModuleType::ModMatrix
            ) {
                continue;
            }
            let source = LegacyScopedModNodeKey {
                graph: graph.key(),
                node: key,
            };
            let context = contexts
                .get(&source)
                .ok_or_else(|| bad("missing module context for host binding"))?;
            if context.kind != module.kind() {
                return Err(bad("module context kind differs from source"));
            }
            let counter = counters
                .entry(module.kind())
                .or_insert(LegacyModuleInstance::new(0));
            *counter = LegacyModuleInstance::new(
                counter
                    .as_u16()
                    .checked_add(1)
                    .ok_or_else(|| bad("V1 host module instance space exhausted"))?,
            );
            let address: LegacyModuleAddress =
                format!("{}-{}", module.kind().prefix(), counter.as_u16())
                    .parse()
                    .map_err(|_| bad("invalid captured V1 host address"))?;
            addresses.insert(source, address);
            entries.push((address, self.node(source)?, context.descriptor.clone()));
        }
        Ok(ModGridModuleBindings {
            matrix: super::saved_parameters::matrix::MatrixBindings::from_module_addresses(entries)
                .map_err(|e| bad(e.to_string()))?,
            addresses,
        })
    }
    pub(crate) fn finalize(
        &self,
        candidate: &mut ProjectCandidate,
        contexts: Vec<LegacyModModuleContext>,
        targets: TargetCatalog,
        environment: ModImportEnvironment<'_>,
        records: &mut ModFinalizationEvidence,
    ) -> Result<()> {
        let ModImportEnvironment {
            instruments,
            mixer,
            destination,
            sampler_bindings,
        } = environment;
        let mut modules = BTreeMap::new();
        for context in contexts {
            let source = context.source;
            if modules.insert(source, context).is_some() {
                return Err(bad("duplicate Mod Grid module context"));
            }
        }
        for graph in self.source.graphs() {
            let module_bindings = self.module_bindings(graph, &modules)?;
            let binding = self
                .report
                .graphs
                .iter()
                .find(|row| row.source == graph.key())
                .ok_or_else(|| bad("missing private graph reservation"))?;
            let mut nodes = Vec::new();
            let mut positions = Vec::new();
            let mut descriptors = BTreeMap::new();
            for (&key, node) in graph.nodes() {
                let source = LegacyScopedModNodeKey {
                    graph: graph.key(),
                    node: key,
                };
                let id = self.node(source)?;
                let config = match node.config() {
                    LegacyModConfig::Module(module) => {
                        let context = modules
                            .remove(&source)
                            .ok_or_else(|| bad(format!("missing module context {source:?}")))?;
                        if context.kind != module.kind() {
                            return Err(bad("module context kind differs from source"));
                        }
                        let host_address = *module_bindings
                            .addresses
                            .get(&source)
                            .ok_or_else(|| bad("module has no qualified V1 host binding"))?;
                        let saved = SavedNativeParameters::parse(
                            id,
                            module.parameters_raw(),
                            SavedParameterLimits {
                                bytes: SavedParameterBytes::new(module.parameters_raw().len()),
                                entries: SavedParameterCount::new(module.parameters().len()),
                            },
                        )
                        .map_err(|e| bad(e.to_string()))?;
                        let definition = if module.kind() == ModuleType::Script {
                            if !context.constructor.is_empty()
                                || !context.effective.is_empty()
                                || !context.descriptor.parameters.is_empty()
                            {
                                return Err(bad(
                                    "Mod Grid Script requires the actual fresh unbound V1 module",
                                ));
                            }
                            let state = *self
                                .script_states
                                .get(&source)
                                .ok_or_else(|| bad("missing private Script state reservation"))?;
                            let inactive = InactiveScriptParameters::capture(module)?;
                            let mut defaulted_fields =
                                vec!["/script/source".to_owned(), "/script/bindings".to_owned()];
                            if module.parameters().is_empty() {
                                defaulted_fields.push("/script/parameter_state".to_owned());
                            }
                            records.modules.push(LegacyModModuleReport {
                                source,
                                node: id,
                                parameters: Vec::new(),
                                defaulted_fields,
                                sampler: None,
                                host_address: Some(host_address),
                                ignored_parameters: inactive.reports,
                            });
                            synth_project_v2::graph::NodeDefinition::Script(
                                synth_project_v2::scripts::ScriptDefinition::new(
                                    synth_project_v2::scripts::ScriptDomain::Control,
                                    String::new().into(),
                                    state,
                                    inactive.state,
                                    synth_project_v2::script_bindings::ScriptBindingTable::empty(),
                                ),
                            )
                        } else if module.kind() == ModuleType::ModMatrix {
                            let admitted = super::saved_parameters::matrix::prepare_mod_grid(
                                id,
                                &context.constructor,
                                &context.descriptor,
                                &saved,
                                Arc::clone(&module_bindings.matrix),
                            )
                            .and_then(|draft| draft.admit(&context.effective))
                            .map_err(|e| bad(e.to_string()))?;
                            records.modules.push(LegacyModModuleReport {
                                source,
                                node: id,
                                parameters: admitted.resolutions().to_vec(),
                                defaulted_fields: admitted.defaulted_fields().to_vec(),
                                sampler: None,
                                host_address: Some(host_address),
                                ignored_parameters: Vec::new(),
                            });
                            admitted.into_definition()
                        } else if module.kind() == ModuleType::Sampler {
                            let binding = LegacySamplerBindingPlan::capture_sampling(
                                destination.clone(),
                                saved,
                                sampler_bindings,
                                LegacySamplerBindingCount::new(sampler_bindings.len()),
                                &candidate.sampling,
                            )
                            .map_err(|e| bad(e.to_string()))?;
                            let draft = binding
                                .prepare_mod_grid_sampler_parameters(
                                    id,
                                    &context.constructor,
                                    &context.descriptor,
                                )
                                .map_err(|e| bad(e.to_string()))?;
                            let admitted = draft
                                .admit(&context.effective)
                                .map_err(|e| bad(e.to_string()))?;
                            records.modules.push(LegacyModModuleReport {
                                source,
                                node: id,
                                parameters: draft.resolutions().to_vec(),
                                defaulted_fields: draft.defaulted_fields().to_vec(),
                                sampler: Some(LegacyModSamplerReport {
                                    binding: draft.binding(),
                                    references: draft.reference_updates().to_vec(),
                                }),
                                host_address: Some(host_address),
                                ignored_parameters: Vec::new(),
                            });
                            admitted.into_definition()
                        } else {
                            let draft = prepare_saved_mod_grid_parameters(
                                id,
                                module.kind(),
                                &context.constructor,
                                &context.descriptor,
                                &saved,
                            )
                            .map_err(|e| bad(e.to_string()))?;
                            let admitted = draft
                                .admit(&context.effective)
                                .map_err(|e| bad(e.to_string()))?;
                            records.modules.push(LegacyModModuleReport {
                                source,
                                node: id,
                                parameters: admitted.resolutions().to_vec(),
                                defaulted_fields: admitted.defaulted_fields().to_vec(),
                                sampler: None,
                                host_address: Some(host_address),
                                ignored_parameters: Vec::new(),
                            });
                            admitted.into_definition()
                        };
                        let _old = descriptors.insert(key, context.descriptor);
                        ModGridConfig::Module {
                            definition: Box::new(definition),
                            seed: module.seed(),
                        }
                    }
                    LegacyModConfig::Macro { name, value } => ModGridConfig::Macro {
                        name: name.clone(),
                        value: *value,
                    },
                    LegacyModConfig::Transport { source } => {
                        ModGridConfig::Transport { source: *source }
                    }
                    LegacyModConfig::MidiCc { cc, channel } => ModGridConfig::MidiCc {
                        version: ModMidiCcVersion,
                        cc: synth_core_v2::MidiCcNumber::new(cc.as_u8())
                            .map_err(|e| bad(e.to_string()))?,
                        channel: *channel,
                    },
                    LegacyModConfig::AudioTap { source } => ModGridConfig::AudioTap {
                        source: match source {
                            LegacyModAudioTap::Master => ModGridAudioTap::Point(AudioTap {
                                owner: AudioTapOwner::Bus(candidate.master.id),
                                position: TapPosition::PreFader,
                            }),
                            LegacyModAudioTap::Track(id) => ModGridAudioTap::TrackSourceChannel {
                                track: mixer
                                    .tracks()
                                    .iter()
                                    .find(|row| row.source == *id)
                                    .map(|row| row.track)
                                    .ok_or_else(|| bad("tap references missing source track"))?,
                                position: TapPosition::PreFader,
                            },
                        },
                    },
                    LegacyModConfig::Target {
                        target,
                        amount,
                        combine,
                    } => ModGridConfig::Target {
                        target: targets.resolve(target, instruments, mixer, candidate.master.id)?,
                        amount: *amount,
                        combine: *combine,
                    },
                };
                if let Some(position) = node.position() {
                    positions.push(NodeLayout { node: id, position });
                }
                nodes.push(ModGridNode {
                    id,
                    description: node.description().to_owned(),
                    config,
                });
            }
            let edges = self.edges(graph, &descriptors, records)?;
            let assigned_tracks = graph
                .assigned_tracks()
                .iter()
                .map(|id| {
                    mixer
                        .tracks()
                        .iter()
                        .find(|row| row.source == *id)
                        .map(|row| row.track)
                        .ok_or_else(|| bad("assignment references missing source track"))
                })
                .collect::<Result<Vec<_>>>()?;
            let definition = ModGridDefinition::try_from(ModGridCandidate {
                version: synth_project_v2::mod_grid::ModGridVersion,
                id: binding.graph,
                name: graph.name().to_owned(),
                description: graph.description().to_owned(),
                color: graph.color(),
                scope: graph.scope(),
                assigned_tracks,
                nodes,
                edges,
            })
            .map_err(|e| bad(e.to_string()))?;
            candidate.mod_grids.push(definition);
            candidate.editor.layouts.push(GraphLayout {
                version: EditorLayoutVersion,
                id: binding.layout,
                scope: EditorLayoutScope::Graph {
                    graph: binding.graph,
                },
                nodes: positions,
                groups: Vec::new(),
                viewport: None,
            });
        }
        if !modules.is_empty() {
            return Err(bad("extra or foreign Mod Grid module context"));
        }
        Ok(())
    }
    fn edges(
        &self,
        graph: &LegacyPooledModGraph,
        descriptors: &BTreeMap<LegacyModNodeKey, ModuleDescriptor>,
        records: &mut ModFinalizationEvidence,
    ) -> Result<Vec<ModGridEdge>> {
        let mut result = Vec::new();
        for edge in graph.connections() {
            let from = graph
                .nodes()
                .get(&edge.from())
                .ok_or_else(|| bad("missing source endpoint"))?;
            let to = graph
                .nodes()
                .get(&edge.to())
                .ok_or_else(|| bad("missing target endpoint"))?;
            let from_port = port(
                from.config(),
                edge.from(),
                edge.from_port(),
                PortDirection::Output,
                descriptors,
            )?;
            let to_port = port(
                to.config(),
                edge.to(),
                edge.to_port(),
                PortDirection::Input,
                descriptors,
            )?;
            let id = self
                .report
                .edges
                .iter()
                .find(|row| row.graph == graph.key() && row.source == edge.source_index())
                .map(|row| row.edge)
                .ok_or_else(|| bad("missing private edge reservation"))?;
            records.ports.push(LegacyModPortReport {
                edge: id,
                raw: edge.from_port().to_owned(),
                projected: from_port.clone(),
                disposition: if matches!(from.config(), LegacyModConfig::Module(_)) {
                    LegacyModPortDisposition::Exact
                } else {
                    LegacyModPortDisposition::IgnoredCheapSourceLabel
                },
            });
            result.push(ModGridEdge {
                id,
                from: GraphEndpoint {
                    node: self.node(LegacyScopedModNodeKey {
                        graph: graph.key(),
                        node: edge.from(),
                    })?,
                    port: from_port,
                },
                to: GraphEndpoint {
                    node: self.node(LegacyScopedModNodeKey {
                        graph: graph.key(),
                        node: edge.to(),
                    })?,
                    port: to_port,
                },
            });
        }
        Ok(result)
    }
}
fn port(
    config: &LegacyModConfig,
    key: LegacyModNodeKey,
    name: &str,
    direction: PortDirection,
    descriptors: &BTreeMap<LegacyModNodeKey, ModuleDescriptor>,
) -> Result<PortKey> {
    let resolved = match (config, direction) {
        (LegacyModConfig::Module(_), direction) => {
            let descriptor = descriptors
                .get(&key)
                .ok_or_else(|| bad("missing admitted module descriptor"))?;
            if !descriptor
                .ports
                .iter()
                .any(|port| port.name.as_str() == name && port.direction == direction)
            {
                return Err(bad(format!(
                    "unknown or wrong-direction module port {name:?}"
                )));
            }
            name
        }
        (LegacyModConfig::Target { .. }, PortDirection::Input) if name == "in" => "in",
        (
            LegacyModConfig::Macro { .. }
            | LegacyModConfig::Transport { .. }
            | LegacyModConfig::MidiCc { .. }
            | LegacyModConfig::AudioTap { .. },
            PortDirection::Output,
        ) => "out",
        _ => return Err(bad("source edge uses an unavailable port")),
    };
    PortKey::try_from(resolved.to_owned()).map_err(|e| bad(e.to_string()))
}
#[derive(Debug, Default)]
pub(crate) struct TargetCatalog {
    nodes: Vec<(
        synth_core::InstrumentId,
        ModuleType,
        super::copy::legacy_modules::LegacyModuleInstance,
        NodeId,
        ModuleDescriptor,
    )>,
}
impl TargetCatalog {
    pub(crate) fn capture<'a>(
        graphs: impl Iterator<Item = &'a LegacyModuleIdentityPlan>,
        instruments: &LegacyInstrumentImportReport,
        contexts: &[LegacyInstrumentGraphContext],
    ) -> Result<Self> {
        let plans: Vec<_> = graphs.collect();
        let mut nodes = Vec::new();
        for instrument in instruments.instruments() {
            let binding = instrument.binding();
            let graph = plans
                .iter()
                .find(|graph| graph.graph() == binding.voice())
                .ok_or_else(|| bad("missing captured instrument voice graph"))?;
            for module in graph.bindings() {
                let context = contexts
                    .iter()
                    .find(|context| context.graph == binding.voice())
                    .and_then(|context| {
                        context
                            .contexts
                            .iter()
                            .find(|context| context.node == module.node())
                    })
                    .ok_or_else(|| bad("missing target descriptor context"))?;
                nodes.push((
                    binding.source(),
                    module.address().kind(),
                    module.address().instance(),
                    module.node(),
                    context.descriptor.clone(),
                ));
            }
        }
        Ok(Self { nodes })
    }
    fn resolve(
        &self,
        target: &LegacyModTarget,
        instruments: &LegacyInstrumentImportReport,
        mixer: &LegacyMixerImportReport,
        master: synth_project_v2::identity::BusId,
    ) -> Result<ModGridTarget> {
        use LegacyModInstrumentParameter as I;
        use LegacyModTrackParameter as T;
        let absolute = |owner, key: &str| -> Result<_> {
            Ok(ModGridTarget::Absolute(AbsoluteTarget {
                owner,
                parameter: ParameterSelector::Native(
                    ParameterKey::try_from(key.to_owned()).map_err(|e| bad(e.to_string()))?,
                ),
            }))
        };
        match target {
            LegacyModTarget::Global(LegacyModGlobalParameter::MasterVolume) => {
                absolute(TargetOwner::Bus(master), "volume")
            }
            LegacyModTarget::Track { track, param } => {
                let key = match param {
                    T::Volume => "volume",
                    T::Pan => "pan",
                    T::Mute => "mute",
                    T::Pitch => "pitch",
                };
                if let Some(source) = track {
                    let track = mixer
                        .tracks()
                        .iter()
                        .find(|row| row.source == *source)
                        .map(|row| row.track)
                        .ok_or_else(|| bad("target references missing source track"))?;
                    absolute(TargetOwner::Track(track), key)
                } else {
                    Ok(ModGridTarget::Relative(match param {
                        T::Volume => RelativeTarget::ThisTrackPerformanceMix(MixParameter::Volume),
                        T::Pan => RelativeTarget::ThisTrackPerformanceMix(MixParameter::Pan),
                        T::Mute => RelativeTarget::ThisTrackPerformanceMix(MixParameter::Mute),
                        T::Pitch => RelativeTarget::ThisTrackPitch,
                    }))
                }
            }
            LegacyModTarget::Instrument { instrument, param } => {
                let binding = instruments
                    .instruments()
                    .iter()
                    .find(|row| row.binding().source() == *instrument)
                    .map(|row| row.binding())
                    .ok_or_else(|| bad("target references missing source instrument"))?;
                match param {
                    I::Volume => absolute(TargetOwner::Channel(binding.channel()), "volume"),
                    I::Pan => absolute(TargetOwner::Channel(binding.channel()), "pan"),
                    _ => {
                        let (kind, key) = match param {
                            I::FilterCutoff => (ModuleType::Filter, "cutoff"),
                            I::FilterResonance => (ModuleType::Filter, "resonance"),
                            I::Attack => (ModuleType::Envelope, "attack"),
                            I::Decay => (ModuleType::Envelope, "decay"),
                            I::Sustain => (ModuleType::Envelope, "sustain"),
                            I::Release => (ModuleType::Envelope, "release"),
                            I::Volume | I::Pan => {
                                return Err(bad("invalid module-backed instrument target"));
                            }
                        };
                        self.module_target(
                            *instrument,
                            kind,
                            super::copy::legacy_modules::LegacyModuleInstance::new(1),
                            key,
                        )
                    }
                }
            }
            LegacyModTarget::Module {
                instrument,
                module_type,
                instance,
                param_id,
            } => self.module_target(*instrument, *module_type, *instance, param_id),
        }
    }
    fn module_target(
        &self,
        instrument: synth_core::InstrumentId,
        kind: ModuleType,
        instance: super::copy::legacy_modules::LegacyModuleInstance,
        key: &str,
    ) -> Result<ModGridTarget> {
        let matches: Vec<_> = self
            .nodes
            .iter()
            .filter(|row| row.0 == instrument && row.1 == kind && row.2 == instance)
            .collect();
        let [row] = matches.as_slice() else {
            return Err(bad("module target lacks one exact captured binding"));
        };
        let descriptor = row
            .4
            .parameters
            .iter()
            .find(|parameter| parameter.type_id == key)
            .ok_or_else(|| bad("target parameter has no exact descriptor declaration"))?;
        Ok(ModGridTarget::Absolute(AbsoluteTarget {
            owner: TargetOwner::Node(row.3),
            parameter: ParameterSelector::Native(
                ParameterKey::try_from(descriptor.type_id.clone())
                    .map_err(|e| bad(e.to_string()))?,
            ),
        }))
    }
}
