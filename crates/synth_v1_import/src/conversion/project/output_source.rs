//! V1 source graph facts before native filtering. These are temporary source
//! addresses and selectors, never native identities or publication authority.
mod metadata;
mod qualification;
use super::{ProjectRecordKind, graph_field_path, graph_record_fields};
use crate::{
    authoring::copy::legacy_modules::LegacyModuleAddress,
    conversion::{
        graph_parts::{GraphConversionError, GraphSourceLimits, bounded_rows},
        source::{JsonPointer, SourceDocument},
    },
};
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    sync::Arc,
};
use synth_core::{ModuleType, PortDirection, PortName, PortType};
use synth_project_v2::format::LegacyProjectVersion;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SourceVoicePort {
    name: PortName,
    direction: PortDirection,
    signal: PortType,
}
impl SourceVoicePort {
    pub const fn name(self) -> PortName {
        self.name
    }
    pub const fn direction(self) -> PortDirection {
        self.direction
    }
    pub const fn signal(self) -> PortType {
        self.signal
    }
}
#[derive(Debug)]
#[must_use]
pub struct SourceVoiceDescriptor {
    kind: ModuleType,
    output_category: bool,
    ports: Vec<SourceVoicePort>,
}
impl SourceVoiceDescriptor {
    pub const fn kind(&self) -> ModuleType {
        self.kind
    }
    pub const fn output_category(&self) -> bool {
        self.output_category
    }
    pub fn ports(&self) -> &[SourceVoicePort] {
        &self.ports
    }
    fn port(&self, name: &str) -> Option<SourceVoicePort> {
        self.ports
            .iter()
            .find(|port| port.name.as_str() == name)
            .copied()
    }
    fn output(&self, names: &[PortName]) -> Option<PortName> {
        names.iter().copied().find(|name| {
            self.ports
                .iter()
                .any(|port| port.name == *name && port.direction == PortDirection::Output)
        })
    }
}
/// Pinned to the two admitted source versions. This cold constructor interns
/// source port names; it must never be called from an audio callback.
pub fn source_voice_descriptor(
    version: LegacyProjectVersion,
    kind: ModuleType,
) -> Option<SourceVoiceDescriptor> {
    match version {
        LegacyProjectVersion::V1_0 | LegacyProjectVersion::V1_1 => metadata::descriptor(kind),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SourceOutputEndpoint {
    module: LegacyModuleAddress,
    port: PortName,
}
impl SourceOutputEndpoint {
    pub const fn module(self) -> LegacyModuleAddress {
        self.module
    }
    pub const fn port(self) -> PortName {
        self.port
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SourceOutputConnection {
    from: SourceOutputEndpoint,
    to: SourceOutputEndpoint,
}
impl SourceOutputConnection {
    pub const fn from(self) -> SourceOutputEndpoint {
        self.from
    }
    pub const fn to(self) -> SourceOutputEndpoint {
        self.to
    }
}
#[derive(Debug, thiserror::Error)]
pub enum SourceOutputError {
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error("source patch has no complete module/connection pools")]
    Location,
    #[error("accepted source graph has inconsistent topology")]
    Topology,
}
/// Qualification covers ModuleState/ConnectionState wire rows only. Neither
/// variant witnesses admission of the enclosing V1 ProjectFile or DSP parity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SourceOutputKnowledge {
    DecodedGraphRows,
    RepairedGraphRows,
}
#[derive(Debug)]
#[must_use]
pub struct SourceVoiceOutputs {
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    mono: Option<SourceOutputEndpoint>,
    terminal: Option<LegacyModuleAddress>,
    left: Option<SourceOutputEndpoint>,
    right: Option<SourceOutputEndpoint>,
    order: Vec<LegacyModuleAddress>,
    edges: Vec<SourceOutputConnection>,
    repaired_rows: Vec<JsonPointer>,
}
impl SourceVoiceOutputs {
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn scope(&self) -> &JsonPointer {
        &self.scope
    }
    pub const fn mono(&self) -> Option<SourceOutputEndpoint> {
        self.mono
    }
    pub const fn terminal(&self) -> Option<LegacyModuleAddress> {
        self.terminal
    }
    pub const fn left(&self) -> Option<SourceOutputEndpoint> {
        self.left
    }
    pub const fn right(&self) -> Option<SourceOutputEndpoint> {
        self.right
    }
    pub fn processing_order(&self) -> &[LegacyModuleAddress] {
        &self.order
    }
    pub fn connections(&self) -> &[SourceOutputConnection] {
        &self.edges
    }
    pub fn knowledge(&self) -> SourceOutputKnowledge {
        if self.repaired_rows.is_empty() {
            SourceOutputKnowledge::DecodedGraphRows
        } else {
            SourceOutputKnowledge::RepairedGraphRows
        }
    }
    /// Rows rejected by V1's wire decoder but interpreted or skipped by this
    /// best-effort replay. Their result must never be called witnessed silence.
    pub fn repaired_rows(&self) -> &[JsonPointer] {
        &self.repaired_rows
    }
}
/// Replays source-only topology before any native support/identity filtering.
/// Duplicate admitted IDs replace earlier descriptors; skipped declarations do
/// not erase an earlier voice node. Cable acceptance follows source row order.
pub fn analyze_source_voice_outputs(
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    limits: GraphSourceLimits,
) -> Result<SourceVoiceOutputs, SourceOutputError> {
    let modules_path = graph_field_path(&source, &scope, ProjectRecordKind::Patch, "modules");
    let connections_path =
        graph_field_path(&source, &scope, ProjectRecordKind::Patch, "connections");
    let pool = |path: &JsonPointer, limit| {
        source
            .value(path)
            .filter(|raw| raw.starts_with('['))
            .map(|raw| bounded_rows(raw, limit))
            .transpose()
    };
    let modules = pool(&modules_path, limits.modules.get())?;
    let connections = pool(&connections_path, limits.connections.get())?;
    let (modules, connections) = modules
        .zip(connections)
        .ok_or(SourceOutputError::Location)?;
    let mut nodes = BTreeMap::new();
    let mut repaired_rows = Vec::new();
    for (index, row) in modules.into_iter().enumerate() {
        if !qualification::module(row.get()) {
            repaired_rows.push(modules_path.member(&index.to_string()));
        }
        let Some(fields) = graph_record_fields(row.get(), ProjectRecordKind::Module) else {
            continue;
        };
        let address = fields
            .get("id")
            .and_then(|raw| serde_json::from_str::<String>(raw.get()).ok())
            .and_then(|id| id.parse::<LegacyModuleAddress>().ok());
        let kind = fields
            .get("type")
            .and_then(|raw| serde_json::from_str::<ModuleType>(raw.get()).ok());
        let Some((address, descriptor)) =
            address.zip(kind.and_then(|kind| source_voice_descriptor(source.version(), kind)))
        else {
            continue;
        };
        nodes.insert(address, descriptor);
    }
    let mut edges = BTreeSet::new();
    for (index, row) in connections.into_iter().enumerate() {
        if !qualification::connection(row.get()) {
            repaired_rows.push(connections_path.member(&index.to_string()));
        }
        let Some(fields) = graph_record_fields(row.get(), ProjectRecordKind::Connection) else {
            continue;
        };
        let endpoint = |field: &str, direction| -> Option<(SourceOutputEndpoint, PortType)> {
            let (id, port) = fields
                .get(field)
                .and_then(|raw| serde_json::from_str::<(String, String)>(raw.get()).ok())?;
            let module = id.parse::<LegacyModuleAddress>().ok()?;
            let port = match (direction, module.kind(), port.as_str()) {
                (
                    PortDirection::Output,
                    ModuleType::Amplifier | ModuleType::StereoOutput,
                    "left",
                ) => PortName::OUT_L.as_str(),
                (
                    PortDirection::Output,
                    ModuleType::Amplifier | ModuleType::StereoOutput,
                    "right",
                ) => PortName::OUT_R.as_str(),
                _ => port.as_str(),
            };
            let descriptor = nodes.get(&module)?.port(port)?;
            (descriptor.direction == direction).then_some((
                SourceOutputEndpoint {
                    module,
                    port: descriptor.name,
                },
                descriptor.signal,
            ))
        };
        let Some(((from, from_type), (to, to_type))) =
            endpoint("from", PortDirection::Output).zip(endpoint("to", PortDirection::Input))
        else {
            continue;
        };
        if from_type.can_drive(to_type) && !reaches(&edges, to.module, from.module) {
            edges.insert(SourceOutputConnection { from, to });
        }
    }
    let order = processing_order(&nodes, &edges)?;
    let out = |module| SourceOutputEndpoint {
        module,
        port: PortName::OUT,
    };
    let has_out = |module: &LegacyModuleAddress| {
        nodes
            .get(module)
            .is_some_and(|node| node.output(&[PortName::OUT]).is_some())
    };
    let sink = |module: &LegacyModuleAddress| !edges.iter().any(|edge| edge.from.module == *module);
    // V1 checks only the first Output-category descriptor before sink fallback.
    let mono = nodes
        .iter()
        .find(|(_, node)| node.output_category)
        .map(|(id, _)| *id)
        .filter(has_out)
        .or_else(|| {
            order.iter().rev().copied().find(|id| {
                sink(id) && has_out(id) && edges.iter().any(|edge| edge.to.module == *id)
            })
        })
        .or_else(|| {
            (!edges.is_empty())
                .then(|| {
                    order
                        .iter()
                        .rev()
                        .copied()
                        .find(|id| sink(id) && has_out(id))
                })
                .flatten()
        })
        .map(out);
    let terminal = [
        ModuleType::StereoOutput,
        ModuleType::Amplifier,
        ModuleType::Mixer,
    ]
    .into_iter()
    .find_map(|kind| nodes.keys().find(|id| id.kind() == kind).copied());
    let channel = |ports: &[PortName]| {
        terminal
            .and_then(|id| {
                nodes
                    .get(&id)
                    .and_then(|node| node.output(ports))
                    .map(|port| SourceOutputEndpoint { module: id, port })
            })
            .or(mono)
    };
    Ok(SourceVoiceOutputs {
        source,
        scope,
        mono,
        terminal,
        left: channel(&[PortName::OUT_L, PortName::LEFT, PortName::OUT]),
        right: channel(&[PortName::OUT_R, PortName::RIGHT, PortName::OUT]),
        order,
        edges: edges.into_iter().collect(),
        repaired_rows,
    })
}
fn reaches(
    edges: &BTreeSet<SourceOutputConnection>,
    start: LegacyModuleAddress,
    goal: LegacyModuleAddress,
) -> bool {
    let mut pending = vec![start];
    let mut visited = BTreeSet::new();
    while let Some(node) = pending.pop() {
        if node == goal {
            return true;
        }
        if visited.insert(node) {
            pending.extend(
                edges
                    .iter()
                    .filter(|edge| edge.from.module == node)
                    .map(|edge| edge.to.module),
            );
        }
    }
    false
}
fn processing_order(
    nodes: &BTreeMap<LegacyModuleAddress, SourceVoiceDescriptor>,
    edges: &BTreeSet<SourceOutputConnection>,
) -> Result<Vec<LegacyModuleAddress>, SourceOutputError> {
    let mut degree: BTreeMap<_, usize> = nodes.keys().map(|id| (*id, 0)).collect();
    let mut successors = BTreeMap::<_, Vec<_>>::new();
    for edge in edges {
        let value = degree
            .get_mut(&edge.to.module)
            .ok_or(SourceOutputError::Topology)?;
        *value = value.checked_add(1).ok_or(SourceOutputError::Topology)?;
        successors
            .entry(edge.from.module)
            .or_default()
            .push(edge.to.module);
    }
    for values in successors.values_mut() {
        values.sort_unstable();
    }
    let mut pending: VecDeque<_> = degree
        .iter()
        .filter_map(|(id, degree)| (*degree == 0).then_some(*id))
        .collect();
    let mut order = Vec::new();
    while let Some(id) = pending.pop_front() {
        order.push(id);
        if let Some(values) = successors.get(&id) {
            for next in values {
                let count = degree.get_mut(next).ok_or(SourceOutputError::Topology)?;
                *count = count.checked_sub(1).ok_or(SourceOutputError::Topology)?;
                if *count == 0 {
                    pending.push_back(*next);
                }
            }
        }
    }
    if order.len() != nodes.len() {
        return Err(SourceOutputError::Topology);
    }
    Ok(order)
}
