//! Full matrix owner/role identity beside actual immutable Core modulation records.
use super::*;
use synth_engine_v2::ir::{IrModulation, ModulationDepth, ModulationUnit, ParameterId, parameters};
use synth_engine_v2::script::ParameterRead;
use synth_project_v2::choices::MacroSource;
use synth_project_v2::mod_matrix::{ModMatrixPosition, ModulationParameterLayer, ModulationSource};
use synth_project_v2::parameter_reference::ParameterSelector;
use synth_project_v2::scripts::{ScriptDefinition, ScriptDomain};

/// Modulation depth scales (at unity control amount) for the native
/// owned-patch modulation matrix targets.
pub const CUTOFF_MOD_SEMITONES: f32 = 48.0;
pub(crate) const PITCH_MOD_SEMITONES: f32 = 1.0;
pub(crate) const DETUNE_MOD_SEMITONES: f32 = 1.0;
pub(crate) const FREQUENCY_MOD_SEMITONES: f32 = 12.0;
pub(crate) const LFO_RATE_MOD_SEMITONES: f32 = 48.0;
pub(crate) const AMP_LEVEL_MOD_DECIBELS: f32 = 24.0;
pub(crate) const SAMPLER_LEVEL_MOD_DECIBELS: f32 = 24.0;
pub(crate) const SAMPLER_PITCH_MOD_SEMITONES: f32 = 12.0;

/// Stable authored target identity for a lowered project Mod Grid route.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub enum ModGridTargetIdentity {
    Node(synth_project_v2::identity::NodeId),
    TrackMix(synth_project_v2::identity::TrackId),
    ChannelMix(synth_project_v2::identity::ChannelId),
    TrackSend {
        track: synth_project_v2::identity::TrackId,
        target: synth_project_v2::identity::BusId,
    },
    BusMix(synth_project_v2::identity::BusId),
    InstanceTrim(synth_project_v2::identity::InstrumentId),
    PatchTrim(synth_project_v2::identity::PatchId),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub enum NativeModulationIdentity {
    /// Route lowered from a patch-local modulation matrix node.
    Matrix {
        owner: LogicalNodeIdentity,
        position: ModMatrixPosition,
    },
    /// Route lowered from a project-level Mod Grid edge and concrete target.
    ModGrid {
        grid: synth_project_v2::identity::GraphId,
        edge: synth_project_v2::identity::EdgeId,
        assignment: Option<synth_project_v2::identity::TrackId>,
        target: ModGridTargetIdentity,
        parameter: ParameterId,
    },
}
impl NativeModulationIdentity {
    pub const fn new(owner: LogicalNodeIdentity, position: ModMatrixPosition) -> Self {
        Self::Matrix { owner, position }
    }
    pub const fn mod_grid(
        grid: synth_project_v2::identity::GraphId,
        edge: synth_project_v2::identity::EdgeId,
        assignment: Option<synth_project_v2::identity::TrackId>,
        target: ModGridTargetIdentity,
        parameter: ParameterId,
    ) -> Self {
        Self::ModGrid {
            grid,
            edge,
            assignment,
            target,
            parameter,
        }
    }
    pub const fn matrix_owner(self) -> Option<LogicalNodeIdentity> {
        match self {
            Self::Matrix { owner, .. } => Some(owner),
            Self::ModGrid { .. } => None,
        }
    }
    pub const fn matrix_position(self) -> Option<ModMatrixPosition> {
        match self {
            Self::Matrix { position, .. } => Some(position),
            Self::ModGrid { .. } => None,
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LoweredModulation {
    identity: NativeModulationIdentity,
    ir: IrModulation,
}
impl LoweredModulation {
    pub(super) const fn new(identity: NativeModulationIdentity, ir: IrModulation) -> Self {
        Self { identity, ir }
    }
    pub const fn identity(self) -> NativeModulationIdentity {
        self.identity
    }
    pub const fn ir(self) -> IrModulation {
        self.ir
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum RouteSource {
    Signal {
        node: NodeId,
        port: PortId,
    },
    Macro(MacroSource),
    Parameter {
        node: NodeId,
        parameter: ParameterId,
        read: ParameterRead,
    },
    HostedScript {
        script_node: NodeId,
    },
}
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Route {
    pub identity: NativeModulationIdentity,
    pub matrix: NodeId,
    pub source: RouteSource,
    pub target: NodeId,
    pub parameter: ParameterId,
    pub depth: ModulationDepth,
}
impl Route {
    #[allow(dead_code)]
    pub(super) const fn signal_source_node(self) -> Option<NodeId> {
        match self.source {
            RouteSource::Signal { node, .. } => Some(node),
            RouteSource::HostedScript { script_node } => Some(script_node),
            RouteSource::Macro(_) | RouteSource::Parameter { .. } => None,
        }
    }
}
pub(super) fn is_control_modulation_source(def: &NodeDefinition) -> bool {
    matches!(
        def,
        NodeDefinition::Lfo(_)
            | NodeDefinition::Envelope(_)
            | NodeDefinition::Mseg(_)
            | NodeDefinition::KineticModulator(_)
            | NodeDefinition::EnvelopeFollower(_)
            | NodeDefinition::DriftGenerator(_)
            | NodeDefinition::ChaoticOsc(_)
            | NodeDefinition::Euclidean(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::BeatDetector(_)
            | NodeDefinition::PitchTracker(_)
    ) || matches!(def, NodeDefinition::Script(script) if script.domain() == ScriptDomain::Control)
}
pub(super) fn map_parameter_layer(layer: ModulationParameterLayer) -> ParameterRead {
    match layer {
        ModulationParameterLayer::Base => ParameterRead::Base,
        ModulationParameterLayer::Automated => ParameterRead::Automated,
        ModulationParameterLayer::PreviousResolved => ParameterRead::PreviousResolved,
    }
}
fn native_key(owner: NodeId, value: &ParameterSelector) -> Result<&str> {
    match value {
        ParameterSelector::Native(key) => Ok(key.as_str()),
        ParameterSelector::Script(_) => Err(unsupported(owner, "modulation parameter selector")),
    }
}
fn find_hosted_script(graph: &GraphDefinition, node: NodeId) -> Option<&ScriptDefinition> {
    for candidate in &graph.nodes {
        if let NodeDefinition::ModMatrix(matrix) = &candidate.definition {
            for slot in matrix.slots() {
                if let Some(script) = &slot.script
                    && script.id() == node
                {
                    return Some(script.definition());
                }
            }
        }
    }
    None
}
fn script_parameter_target(
    owner: NodeId,
    script: &ScriptDefinition,
    selector: &ParameterSelector,
) -> Result<(ParameterId, ModulationUnit, f32)> {
    let ParameterSelector::Script(id) = selector else {
        return Err(unsupported(owner, "modulation parameter selector"));
    };
    if !script
        .parameters()
        .entries()
        .iter()
        .any(|entry| entry.id == *id)
    {
        return Err(unsupported(owner, "modulation target law"));
    }
    Ok((ParameterId::new(id.as_u16()), ModulationUnit::Physical, 1.0))
}
pub(super) fn resolve_parameter_target(
    graph: &GraphDefinition,
    target_node: NodeId,
    selector: &ParameterSelector,
    owner: NodeId,
) -> Result<(ParameterId, ModulationUnit, f32)> {
    if let Some(node) = graph.nodes.iter().find(|n| n.id == target_node) {
        if let NodeDefinition::Script(script) = &node.definition {
            return script_parameter_target(owner, script, selector);
        }
        let key = native_key(owner, selector)?;
        return match (&node.definition, key) {
            (NodeDefinition::Filter(_), "cutoff") => (
                parameters::FILTER_CUTOFF,
                ModulationUnit::Semitones,
                CUTOFF_MOD_SEMITONES,
            ),
            (NodeDefinition::Filter(_), "resonance") => (
                parameters::FILTER_RESONANCE,
                ModulationUnit::Normalized,
                1.0,
            ),
            (NodeDefinition::Oscillator(_), "pitch") => (
                parameters::SAMPLER_PITCH,
                ModulationUnit::Semitones,
                PITCH_MOD_SEMITONES,
            ),
            (NodeDefinition::Oscillator(_), "detune") => (
                parameters::SAMPLER_PITCH,
                ModulationUnit::Semitones,
                DETUNE_MOD_SEMITONES,
            ),
            (NodeDefinition::Oscillator(_), "frequency") => (
                parameters::SAMPLER_PITCH,
                ModulationUnit::Semitones,
                FREQUENCY_MOD_SEMITONES,
            ),
            (NodeDefinition::Oscillator(_), "level") => {
                (parameters::OSCILLATOR_LEVEL, ModulationUnit::Physical, 1.0)
            }
            (NodeDefinition::Amplifier(_), "level") => (
                parameters::VOICE_AMPLIFIER_LEVEL,
                ModulationUnit::Decibels,
                AMP_LEVEL_MOD_DECIBELS,
            ),
            (NodeDefinition::Amplifier(_), "pan") => (
                parameters::VOICE_AMPLIFIER_PAN,
                ModulationUnit::Bipolar,
                1.0,
            ),
            (NodeDefinition::Lfo(_), "rate") => (
                parameters::LFO_RATE,
                ModulationUnit::Semitones,
                LFO_RATE_MOD_SEMITONES,
            ),
            (NodeDefinition::Lfo(_), "depth") => {
                (parameters::LFO_DEPTH, ModulationUnit::Normalized, 1.0)
            }
            (NodeDefinition::Envelope(_), "attack") => {
                (parameters::ENVELOPE_ATTACK, ModulationUnit::Physical, 1.0)
            }
            (NodeDefinition::Envelope(_), "decay") => {
                (parameters::ENVELOPE_DECAY, ModulationUnit::Physical, 1.0)
            }
            (NodeDefinition::Envelope(_), "sustain") => (
                parameters::ENVELOPE_SUSTAIN,
                ModulationUnit::Normalized,
                1.0,
            ),
            (NodeDefinition::Envelope(_), "release") => {
                (parameters::ENVELOPE_RELEASE, ModulationUnit::Physical, 1.0)
            }
            (NodeDefinition::Envelope(_), "velocity_sensitivity") => (
                parameters::ENVELOPE_VELOCITY_SENSITIVITY,
                ModulationUnit::Normalized,
                1.0,
            ),
            (NodeDefinition::Sampler(_), "pitch") => (
                parameters::SAMPLER_PITCH,
                ModulationUnit::Semitones,
                SAMPLER_PITCH_MOD_SEMITONES,
            ),
            (NodeDefinition::Sampler(_), "level") => (
                parameters::SAMPLER_LEVEL,
                ModulationUnit::Decibels,
                SAMPLER_LEVEL_MOD_DECIBELS,
            ),
            (NodeDefinition::Sampler(_), "velocity_sensitivity") => (
                parameters::SAMPLER_VELOCITY_SENSITIVITY,
                ModulationUnit::Normalized,
                1.0,
            ),
            _ => return Err(unsupported(owner, "modulation target law")),
        }
        .pipe(Ok);
    }
    if let Some(script) = find_hosted_script(graph, target_node) {
        return script_parameter_target(owner, script, selector);
    }
    Err(unsupported(owner, "modulation target binding"))
}
trait Pipe: Sized {
    fn pipe<U>(self, f: impl FnOnce(Self) -> U) -> U {
        f(self)
    }
}
impl<T> Pipe for T {}

fn is_active_hosted_script(
    graph: &GraphDefinition,
    audible: &NativeSet<NodeId>,
    script_id: NodeId,
) -> bool {
    for candidate in &graph.nodes {
        let NodeDefinition::ModMatrix(matrix) = &candidate.definition else {
            continue;
        };
        for slot in matrix.slots() {
            if slot.enabled
                && let Some(dest) = &slot.destination
                && let Some(script) = &slot.script
                && script.id() == script_id
                && audible.contains(&dest.node)
            {
                return true;
            }
        }
    }
    false
}
pub(super) fn routes(
    graph: &GraphDefinition,
    active: &mut NativeSet<NodeId>,
    ns: CoreNamespace,
    limits: &NativeLimits,
    extra_edges: EdgeCount,
) -> Result<Vec<Route>> {
    let quote = RouteStorageQuote::for_graph(graph, active.storage_entries())?;
    let mut audible = active.try_copy()?;
    let mut routes = source_storage::reserve(quote.entries, "modulation routes")?;
    let mut scratch = source_storage::reserve(quote.entries, "modulation sort scratch")?;
    // Fixed-point expansion (in-place on `audible`, zero extra allocation): pull in
    // sources of active Mod Matrix routes, Script binding targets, and upstream cables
    // feeding any newly-activated modulator (e.g. LFO -> LFO.rate or Envelope -> LFO.rate_cv).
    loop {
        let before = audible.len();
        for matrix in &graph.nodes {
            let NodeDefinition::ModMatrix(definition) = &matrix.definition else {
                continue;
            };
            for slot in definition.slots() {
                if !slot.enabled {
                    continue;
                }
                let Some(destination) = &slot.destination else {
                    continue;
                };
                if !audible.contains(&destination.node)
                    && !is_active_hosted_script(graph, &audible, destination.node)
                {
                    continue;
                }
                if let Some(hosted) = &slot.script {
                    for target in hosted.definition().bindings().referenced_nodes() {
                        if graph.nodes.iter().any(|n| n.id == target) {
                            audible.insert(target)?;
                        }
                    }
                    continue;
                }
                match &slot.source {
                    Some(ModulationSource::Signal { node, .. }) => {
                        if let Some(src) = graph.nodes.iter().find(|n| n.id == *node)
                            && is_control_modulation_source(&src.definition)
                        {
                            audible.insert(src.id)?;
                        }
                    }
                    Some(ModulationSource::Parameter { address, .. }) => {
                        if graph.nodes.iter().any(|n| n.id == address.node) {
                            audible.insert(address.node)?;
                        }
                    }
                    Some(ModulationSource::Macro(_)) | None => {}
                }
            }
        }
        for node in &graph.nodes {
            if let NodeDefinition::Script(script) = &node.definition
                && audible.contains(&node.id)
            {
                for target in script.bindings().referenced_nodes() {
                    if graph.nodes.iter().any(|n| n.id == target) {
                        audible.insert(target)?;
                    }
                }
            }
        }
        for edge in &graph.edges {
            if audible.contains(&edge.to.node) {
                audible.insert(edge.from.node)?;
            }
        }
        if audible.len() == before {
            break;
        }
    }
    for matrix in &graph.nodes {
        let NodeDefinition::ModMatrix(definition) = &matrix.definition else {
            continue;
        };
        for slot in definition.slots() {
            if !slot.enabled || slot.destination.is_none() {
                continue;
            }
            let Some(destination) = &slot.destination else {
                continue;
            };
            let dest_active = audible.contains(&destination.node)
                || is_active_hosted_script(graph, &audible, destination.node);
            if !dest_active {
                if slot.script.is_none() && slot.source.is_none() {
                    continue;
                }
                return Err(unsupported(
                    matrix.id,
                    "modulation target outside audible component",
                ));
            }
            let (parameter, unit, scale) = resolve_parameter_target(
                graph,
                destination.node,
                &destination.parameter,
                matrix.id,
            )?;
            let (source, depth_amount) = if let Some(hosted) = &slot.script {
                (
                    RouteSource::HostedScript {
                        script_node: hosted.id(),
                    },
                    scale,
                )
            } else {
                let Some(src) = &slot.source else {
                    continue;
                };
                let resolved_source = match src {
                    ModulationSource::Signal { node, port } => {
                        let source_node =
                            graph.nodes.iter().find(|n| n.id == *node).ok_or_else(|| {
                                unsupported(matrix.id, "modulation source binding")
                            })?;
                        if !is_control_modulation_source(&source_node.definition) {
                            return Err(unsupported(matrix.id, "modulation source kind"));
                        }
                        let outlet = super::scripts::modulation_outlet(
                            &source_node.definition,
                            port.as_str(),
                        )
                        .ok_or_else(|| unsupported(matrix.id, "modulation source port"))?;
                        RouteSource::Signal {
                            node: source_node.id,
                            port: outlet,
                        }
                    }
                    ModulationSource::Macro(macro_source) => RouteSource::Macro(*macro_source),
                    ModulationSource::Parameter { address, layer } => {
                        let (src_param, _, _) = resolve_parameter_target(
                            graph,
                            address.node,
                            &address.parameter,
                            matrix.id,
                        )
                        .map_err(|_| unsupported(matrix.id, "modulation source parameter"))?;
                        RouteSource::Parameter {
                            node: address.node,
                            parameter: src_param,
                            read: map_parameter_layer(*layer),
                        }
                    }
                };
                (resolved_source, slot.amount.as_bipolar().as_f32() * scale)
            };
            source_storage::push(
                &mut routes,
                Route {
                    identity: NativeModulationIdentity::new(
                        checked(LogicalNodeIdentity::new(ns, matrix.id.as_u64()))?,
                        slot.position,
                    ),
                    matrix: matrix.id,
                    source,
                    target: destination.node,
                    parameter,
                    depth: checked(ModulationDepth::new(unit, depth_amount))?,
                },
                "modulation routes",
            )?;
        }
    }
    for id in audible.iter() {
        active.insert(*id)?;
    }
    for route in &routes {
        source_storage::push(&mut scratch, *route, "modulation sort scratch")?;
    }
    stable_sort_routes(&mut routes, &mut scratch)?;
    let combined = graph
        .edges
        .len()
        .checked_add(routes.len())
        .and_then(|count| count.checked_add(usize::try_from(extra_edges.get()).ok()?))
        .ok_or(Fault::Overflow("combined modulation edges"))?;
    let required = EdgeCount::measured(
        u32::try_from(combined).map_err(|_| Fault::Overflow("combined modulation edges"))?,
    );
    if required > limits.graph_edges {
        return Err(Fault::GraphEdges {
            required,
            limit: limits.graph_edges,
        });
    }
    Ok(routes)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(super) struct RouteStorageQuote {
    pub(super) entries: SourceStorageEntries,
    pub(super) construction: synth_project_v2::authoring::recording::RuntimeBytes,
    pub(super) prepared: synth_project_v2::authoring::recording::RuntimeBytes,
}
impl RouteStorageQuote {
    pub(super) fn for_graph(
        graph: &GraphDefinition,
        audible_entries: BindingEntries,
    ) -> Result<Self> {
        let count = graph.nodes.iter().try_fold(0usize, |sum, node| {
            let count = match &node.definition {
                NodeDefinition::ModMatrix(definition) => definition.slots().len(),
                _ => 0,
            };
            sum.checked_add(count)
                .ok_or(source_storage::SourceStorageError::Layout(
                    "modulation slots",
                ))
        })?;
        Self::for_entries(SourceStorageEntries::new(count), audible_entries)
    }
    pub(super) fn for_entries(
        entries: SourceStorageEntries,
        audible_entries: BindingEntries,
    ) -> Result<Self> {
        let prepared = source_storage::bytes::<Route>(entries, "modulation routes")?;
        let construction = source_storage::add(
            source_storage::add(prepared, prepared)?,
            NativeBindings::<NodeId, ()>::required_heap(audible_entries)?,
        )?;
        Ok(Self {
            entries,
            construction,
            prepared,
        })
    }
}
fn stable_sort_routes(routes: &mut [Route], scratch: &mut [Route]) -> Result<()> {
    if routes.len() != scratch.len() {
        return Err(source_storage::SourceStorageError::Capacity {
            name: "modulation sort scratch",
            limit: SourceStorageEntries::new(scratch.len()),
        }
        .into());
    }
    let n = routes.len();
    let mut width = 1usize;
    while width < n {
        let mut left = 0usize;
        while left < n {
            let mid = left.saturating_add(width).min(n);
            let end = mid.saturating_add(width).min(n);
            let (mut a, mut b) = (left, mid);
            for out in &mut scratch[left..end] {
                // Each output consumes a remaining record from [left, mid) or [mid, end).
                // If the left side is exhausted, the right side still has a record.
                if a < mid && (b >= end || routes[a].identity <= routes[b].identity) {
                    *out = routes[a];
                    a += 1;
                } else {
                    *out = routes[b];
                    b += 1;
                }
            }
            left = end;
        }
        routes.copy_from_slice(scratch);
        width = width.saturating_mul(2);
    }
    Ok(())
}
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_modulation_original.rs"]
pub(super) mod original;
#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_route_storage_tests.rs"]
mod storage_tests;
