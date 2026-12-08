//! Full matrix owner/role identity beside actual immutable Core modulation records.
use super::*;
use synth_engine_v2::ir::{IrModulation, ModulationDepth, ModulationUnit, ParameterId, parameters};
use synth_project_v2::mod_matrix::{ModMatrixPosition, ModulationSource};

/// Modulation depth scales (in semitones at unity control amount) for the native
/// owned-patch modulation matrix targets.
pub const CUTOFF_MOD_SEMITONES: f32 = 48.0;
pub(crate) const PITCH_MOD_SEMITONES: f32 = 1.0;
pub(crate) const DETUNE_MOD_SEMITONES: f32 = 1.0;
pub(crate) const FREQUENCY_MOD_SEMITONES: f32 = 12.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct NativeModulationIdentity {
    owner: LogicalNodeIdentity,
    position: ModMatrixPosition,
}
impl NativeModulationIdentity {
    pub const fn new(owner: LogicalNodeIdentity, position: ModMatrixPosition) -> Self {
        Self { owner, position }
    }
    pub const fn owner(self) -> LogicalNodeIdentity {
        self.owner
    }
    pub const fn position(self) -> ModMatrixPosition {
        self.position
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
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Route {
    pub identity: NativeModulationIdentity,
    pub matrix: NodeId,
    pub source: NodeId,
    pub target: NodeId,
    pub parameter: ParameterId,
    pub depth: ModulationDepth,
}
fn native_key(
    owner: NodeId,
    value: &synth_project_v2::parameter_reference::ParameterSelector,
) -> Result<&str> {
    match value {
        synth_project_v2::parameter_reference::ParameterSelector::Native(key) => Ok(key.as_str()),
        synth_project_v2::parameter_reference::ParameterSelector::Script(_) => {
            Err(unsupported(owner, "modulation parameter selector"))
        }
    }
}
pub(super) fn routes(
    graph: &GraphDefinition,
    active: &mut NativeSet<NodeId>,
    ns: CoreNamespace,
    limits: &NativeLimits,
    extra_edges: EdgeCount,
) -> Result<Vec<Route>> {
    let quote = RouteStorageQuote::for_graph(graph, active.storage_entries())?;
    let audible = active.try_copy()?;
    let mut routes = source_storage::reserve(quote.entries, "modulation routes")?;
    let mut scratch = source_storage::reserve(quote.entries, "modulation sort scratch")?;
    for matrix in &graph.nodes {
        let NodeDefinition::ModMatrix(definition) = &matrix.definition else {
            continue;
        };
        for slot in definition.slots() {
            if !slot.enabled || slot.destination.is_none() {
                continue;
            }
            if slot.script.is_some() {
                return Err(unsupported(matrix.id, "modulation script"));
            }
            let (Some(source), Some(destination)) = (&slot.source, &slot.destination) else {
                continue;
            };
            if !audible.contains(&destination.node) {
                return Err(unsupported(
                    matrix.id,
                    "modulation target outside audible component",
                ));
            }
            let ModulationSource::Signal { node, port } = source else {
                return Err(unsupported(matrix.id, "modulation source kind"));
            };
            if port.as_str() != "out" {
                return Err(unsupported(matrix.id, "modulation source port"));
            }
            let source = graph
                .nodes
                .iter()
                .find(|n| n.id == *node)
                .ok_or_else(|| unsupported(matrix.id, "modulation source binding"))?;
            if !matches!(source.definition, NodeDefinition::Lfo(_)) {
                return Err(unsupported(matrix.id, "modulation source kind"));
            }
            if graph
                .edges
                .iter()
                .any(|edge| edge.from.node == source.id || edge.to.node == source.id)
            {
                return Err(unsupported(source.id, "direct LFO cable"));
            }
            let target = graph
                .nodes
                .iter()
                .find(|n| n.id == destination.node)
                .ok_or_else(|| unsupported(matrix.id, "modulation target binding"))?;
            let key = native_key(matrix.id, &destination.parameter)
                .map_err(|_| unsupported(matrix.id, "modulation parameter selector"))?;
            let (parameter, scale) = match (&target.definition, key) {
                (NodeDefinition::Filter(_), "cutoff") => {
                    (parameters::FILTER_CUTOFF, CUTOFF_MOD_SEMITONES)
                }
                (NodeDefinition::Oscillator(_), "pitch") => {
                    (parameters::SINE_FREQUENCY, PITCH_MOD_SEMITONES)
                }
                (NodeDefinition::Oscillator(_), "detune") => {
                    (parameters::SINE_FREQUENCY, DETUNE_MOD_SEMITONES)
                }
                (NodeDefinition::Oscillator(_), "frequency") => {
                    (parameters::SINE_FREQUENCY, FREQUENCY_MOD_SEMITONES)
                }
                _ => return Err(unsupported(matrix.id, "modulation target law")),
            };
            source_storage::push(
                &mut routes,
                Route {
                    identity: NativeModulationIdentity::new(
                        checked(LogicalNodeIdentity::new(ns, matrix.id.as_u64()))?,
                        slot.position,
                    ),
                    matrix: matrix.id,
                    source: source.id,
                    target: target.id,
                    parameter,
                    depth: checked(ModulationDepth::new(
                        ModulationUnit::Semitones,
                        slot.amount.as_bipolar().as_f32() * scale,
                    ))?,
                },
                "modulation routes",
            )?;
            active.insert(source.id)?;
        }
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
#[path = "owned_patch_modulation_original.rs"]
pub(super) mod original;
#[cfg(test)]
#[path = "owned_patch_route_storage_tests.rs"]
mod storage_tests;
