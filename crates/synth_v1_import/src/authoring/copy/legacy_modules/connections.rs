//! Bounded source voice topology. This is not native DSP/whole-patch admission.
use super::{LegacyModuleAddress, LegacyModuleIdentityError, LegacyModuleIdentityPlan};
use crate::authoring::saved_modules::{SavedModuleSourceKey, SavedNativeModuleContext};
use serde::{
    Deserialize, Deserializer,
    de::{self, DeserializeSeed, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet, VecDeque},
    fmt,
    sync::Arc,
};
use synth_core::{ModuleCategory, PortDirection, params::ModuleType};
use synth_project_v2::{
    authoring::{
        AllocationAuthority,
        revision::{DocumentRevisionOwner, ProjectSnapshot},
    },
    graph::{GraphEdge, GraphEndpoint},
    identity::{AllocationError, AllocationState, EdgeId, GraphId, NodeId},
    values::{PortKey, ValueError},
};
use thiserror::Error;
macro_rules! quantity {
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
quantity!(LegacyConnectionBytes);
quantity!(LegacyConnectionCount);
#[derive(Debug, Clone, Copy)]
pub struct LegacyConnectionLimits {
    pub bytes: LegacyConnectionBytes,
    pub connections: LegacyConnectionCount,
}
#[derive(Debug, Error)]
pub enum LegacyConnectionError {
    #[error("graph {graph}: connection bytes {required:?} exceed {limit:?}")]
    Bytes {
        graph: GraphId,
        required: LegacyConnectionBytes,
        limit: LegacyConnectionBytes,
    },
    #[error("graph {graph}: connection count {required:?} exceeds {limit:?}")]
    Count {
        graph: GraphId,
        required: LegacyConnectionCount,
        limit: LegacyConnectionCount,
    },
    #[error("graph {graph}: connections at {field}: {source}")]
    Json {
        graph: GraphId,
        field: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("graph {graph}: {field}: {reason}")]
    Input {
        graph: GraphId,
        field: String,
        reason: &'static str,
    },
    #[error(transparent)]
    Identity(#[from] LegacyModuleIdentityError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
}
type Result<T> = std::result::Result<T, LegacyConnectionError>;
fn input(graph: GraphId, field: impl Into<String>, reason: &'static str) -> LegacyConnectionError {
    LegacyConnectionError::Input {
        graph,
        field: field.into(),
        reason,
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyConnections {
    graph: GraphId,
    rows: Vec<Box<RawValue>>,
}
impl SavedLegacyConnections {
    pub fn parse(graph: GraphId, text: &str, limits: LegacyConnectionLimits) -> Result<Self> {
        if text.len() > limits.bytes.get() {
            return Err(LegacyConnectionError::Bytes {
                graph,
                required: LegacyConnectionBytes::new(text.len()),
                limit: limits.bytes,
            });
        }
        let mut failure = None;
        let mut de = serde_json::Deserializer::from_str(text);
        let decoded = ArraySeed {
            graph,
            limit: limits.connections,
            failure: &mut failure,
        }
        .deserialize(&mut de);
        let rows = decoded.map_err(|source| {
            failure.unwrap_or(LegacyConnectionError::Json {
                graph,
                field: "connections".into(),
                source,
            })
        })?;
        de.end().map_err(|source| LegacyConnectionError::Json {
            graph,
            field: "connections".into(),
            source,
        })?;
        Ok(Self { graph, rows })
    }
}
struct ArraySeed<'a> {
    graph: GraphId,
    limit: LegacyConnectionCount,
    failure: &'a mut Option<LegacyConnectionError>,
}
impl<'de> DeserializeSeed<'de> for ArraySeed<'_> {
    type Value = Vec<Box<RawValue>>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for ArraySeed<'_> {
    type Value = Vec<Box<RawValue>>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("a legacy connection array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut rows = Vec::new();
        loop {
            let seed = RowSeed {
                graph: self.graph,
                limit: self.limit,
                count: rows.len(),
                failure: self.failure,
            };
            let Some(row) = access.next_element_seed(seed)? else {
                break;
            };
            rows.push(row);
        }
        Ok(rows)
    }
}
struct RowSeed<'a> {
    graph: GraphId,
    limit: LegacyConnectionCount,
    count: usize,
    failure: &'a mut Option<LegacyConnectionError>,
}
impl<'de> DeserializeSeed<'de> for RowSeed<'_> {
    type Value = Box<RawValue>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = LegacyConnectionCount::new(
            self.count
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("connection count overflow"))?,
        );
        if required > self.limit {
            *self.failure = Some(LegacyConnectionError::Count {
                graph: self.graph,
                required,
                limit: self.limit,
            });
            return Err(de::Error::custom("connection capacity exceeded"));
        }
        Box::<RawValue>::deserialize(de)
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ConnectionState {
    from: (String, String),
    to: (String, String),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyConnectionDisposition {
    Added,
    Duplicate,
}
#[derive(Debug, Clone)]
#[must_use]
pub struct LegacyConnectionResolution {
    from: (String, String),
    to: (String, String),
    edge: EdgeId,
    disposition: LegacyConnectionDisposition,
    from_migrated: bool,
}
impl LegacyConnectionResolution {
    pub fn from(&self) -> (&str, &str) {
        (&self.from.0, &self.from.1)
    }
    pub fn to(&self) -> (&str, &str) {
        (&self.to.0, &self.to.1)
    }
    pub const fn edge(&self) -> EdgeId {
        self.edge
    }
    pub const fn disposition(&self) -> LegacyConnectionDisposition {
        self.disposition
    }
    pub const fn source_port_migrated(&self) -> bool {
        self.from_migrated
    }
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Endpoint {
    module: LegacyModuleAddress,
    port: PortKey,
}
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Edge {
    from: Endpoint,
    to: Endpoint,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyVoiceOutputs {
    terminal: Option<NodeId>,
    left: Option<GraphEndpoint>,
    right: Option<GraphEndpoint>,
}
impl LegacyVoiceOutputs {
    pub const fn terminal(&self) -> Option<NodeId> {
        self.terminal
    }
    pub fn left(&self) -> Option<&GraphEndpoint> {
        self.left.as_ref()
    }
    pub fn right(&self) -> Option<&GraphEndpoint> {
        self.right.as_ref()
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyVoiceTopology {
    graph: GraphId,
    edges: Vec<GraphEdge>,
    output: Option<GraphEndpoint>,
    voice: LegacyVoiceOutputs,
    order: Vec<NodeId>,
    allocation: AllocationState,
    resolutions: Vec<LegacyConnectionResolution>,
    source_token: Arc<()>,
    destination: ProjectSnapshot,
}
impl PreparedLegacyVoiceTopology {
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub fn edges(&self) -> &[GraphEdge] {
        &self.edges
    }
    /// Low-level ModuleGraph mono projection, distinct from Voice extraction.
    pub fn output(&self) -> Option<&GraphEndpoint> {
        self.output.as_ref()
    }
    pub const fn voice_outputs(&self) -> &LegacyVoiceOutputs {
        &self.voice
    }
    pub fn processing_order(&self) -> &[NodeId] {
        &self.order
    }
    pub const fn candidate_allocation(&self) -> &AllocationState {
        &self.allocation
    }
    pub fn resolutions(&self) -> &[LegacyConnectionResolution] {
        &self.resolutions
    }
    pub fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        if !Arc::ptr_eq(&self.source_token, &plan.token) {
            return Err(LegacyModuleIdentityError::ForeignSourceToken.into());
        }
        Ok(())
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        if !owner.is_current(&self.destination) {
            return Err(LegacyModuleIdentityError::DestinationNotCurrent.into());
        }
        Ok(())
    }
}
impl LegacyModuleIdentityPlan {
    /// Source-topology projection only; module values, native execution and
    /// complete graph/project/publication admission remain separate.
    pub fn prepare_voice_connections(
        &self,
        saved: &SavedLegacyConnections,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<PreparedLegacyVoiceTopology> {
        let graph = self.graph();
        if saved.graph != graph {
            return Err(input(
                graph,
                "connections",
                "connection graph differs from identity plan",
            ));
        }
        let _values = self.prepare_modules(contexts)?;
        self.prepare_captured_voice_topology(saved, contexts)
    }
    pub(super) fn prepare_captured_voice_topology(
        &self,
        saved: &SavedLegacyConnections,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<PreparedLegacyVoiceTopology> {
        self.prepare_staged_voice_topology(saved, contexts, &self.allocation)
    }
    pub(super) fn prepare_staged_voice_topology(
        &self,
        saved: &SavedLegacyConnections,
        contexts: &[SavedNativeModuleContext],
        allocation: &AllocationState,
    ) -> Result<PreparedLegacyVoiceTopology> {
        let graph = self.graph();
        if saved.graph != graph {
            return Err(input(
                graph,
                "connections",
                "connection graph differs from identity plan",
            ));
        }
        let mut descriptors = BTreeMap::new();
        for context in contexts {
            if !context.kind.is_voice_module() {
                return Err(input(
                    graph,
                    context.source.as_str(),
                    "effects require separate chain conversion",
                ));
            }
            let address = context
                .source
                .as_str()
                .parse::<LegacyModuleAddress>()
                .map_err(|_| {
                    input(
                        graph,
                        context.source.as_str(),
                        "invalid legacy source address",
                    )
                })?;
            let mut names = BTreeSet::new();
            for port in &context.descriptor.ports {
                if !names.insert(port.name) {
                    return Err(input(
                        graph,
                        context.source.as_str(),
                        "actual descriptor port names must be unique",
                    ));
                }
            }
            descriptors.insert(address, &context.descriptor);
        }
        let endpoint = |module: &str, port: &str, direction: PortDirection| -> Result<Endpoint> {
            let key = SavedModuleSourceKey::try_from(module.to_owned())
                .map_err(LegacyModuleIdentityError::from)?;
            let token = self.qualify(&key)?;
            let _node = self.remap(&token)?;
            let address = token.address;
            let descriptor = descriptors
                .get(&address)
                .ok_or_else(|| input(graph, module, "missing descriptor context"))?;
            let port = descriptor
                .ports
                .iter()
                .find(|candidate| candidate.name.as_str() == port)
                .ok_or_else(|| {
                    input(
                        graph,
                        format!("{module}.{port}"),
                        "port is absent from actual descriptor",
                    )
                })?;
            if port.direction != direction {
                return Err(input(
                    graph,
                    format!("{module}.{}", port.name),
                    "port direction disagrees with endpoint",
                ));
            }
            Ok(Endpoint {
                module: address,
                port: PortKey::try_from(port.name.as_str().to_owned())?,
            })
        };
        let mut rows = Vec::new();
        let mut unique = BTreeSet::new();
        for (index, raw) in saved.rows.iter().enumerate() {
            if !raw.get().starts_with('{') {
                return Err(input(
                    graph,
                    format!("connections[{index}]"),
                    "ConnectionState must be a JSON object",
                ));
            }
            let mut de = serde_json::Deserializer::from_str(raw.get());
            let row: ConnectionState =
                serde_path_to_error::deserialize(&mut de).map_err(|error| {
                    LegacyConnectionError::Json {
                        graph,
                        field: format!("connections[{index}].{}", error.path()),
                        source: error.into_inner(),
                    }
                })?;
            let address = row.from.0.parse::<LegacyModuleAddress>().map_err(|_| {
                input(
                    graph,
                    format!("connections[{index}].from"),
                    "invalid legacy module address",
                )
            })?;
            let migrated = match (address.kind(), row.from.1.as_str()) {
                (ModuleType::Amplifier | ModuleType::StereoOutput, "left") => "out_l",
                (ModuleType::Amplifier | ModuleType::StereoOutput, "right") => "out_r",
                _ => row.from.1.as_str(),
            };
            let edge = Edge {
                from: endpoint(&row.from.0, migrated, PortDirection::Output)?,
                to: endpoint(&row.to.0, &row.to.1, PortDirection::Input)?,
            };
            let from = descriptors
                .get(&edge.from.module)
                .and_then(|d| {
                    d.ports
                        .iter()
                        .find(|p| p.name.as_str() == edge.from.port.as_str())
                })
                .ok_or_else(|| input(graph, "from", "missing resolved output port"))?;
            let to = descriptors
                .get(&edge.to.module)
                .and_then(|d| {
                    d.ports
                        .iter()
                        .find(|p| p.name.as_str() == edge.to.port.as_str())
                })
                .ok_or_else(|| input(graph, "to", "missing resolved input port"))?;
            if !from.port_type.can_drive(to.port_type) {
                return Err(input(
                    graph,
                    format!("connections[{index}]"),
                    "source signal type cannot drive destination",
                ));
            }
            let added = unique.insert(edge.clone());
            let migrated = migrated != row.from.1;
            rows.push((row, edge, added, migrated));
        }
        let order = processing_order(graph, descriptors.keys().copied(), &unique)?;
        let has_out = |address: &LegacyModuleAddress| {
            descriptors.get(address).is_some_and(|d| {
                d.ports
                    .iter()
                    .any(|p| p.direction == PortDirection::Output && p.name.as_str() == "out")
            })
        };
        let sink =
            |address: &LegacyModuleAddress| !unique.iter().any(|edge| edge.from.module == *address);
        let dedicated = descriptors
            .iter()
            .find(|(_, d)| d.category == ModuleCategory::Output)
            .map(|(a, _)| *a)
            .filter(has_out);
        let selected = dedicated
            .or_else(|| {
                order
                    .iter()
                    .rev()
                    .copied()
                    .find(|a| sink(a) && has_out(a) && unique.iter().any(|e| e.to.module == *a))
            })
            .or_else(|| {
                if unique.is_empty() {
                    None
                } else {
                    order.iter().rev().copied().find(|a| sink(a) && has_out(a))
                }
            });
        let canonical = |endpoint: &Endpoint| -> Result<GraphEndpoint> {
            let node = self
                .bindings
                .get(&endpoint.module)
                .ok_or_else(|| input(graph, "endpoint", "missing planned node"))?
                .node();
            Ok(GraphEndpoint {
                node,
                port: endpoint.port.clone(),
            })
        };
        let authority = AllocationAuthority::open(allocation.clone());
        let mut batch = authority.begin();
        let mut edge_ids = BTreeMap::new();
        let mut edges = Vec::new();
        for edge in unique {
            let id = batch.allocate::<EdgeId>()?;
            edges.push(GraphEdge {
                id,
                from: canonical(&edge.from)?,
                to: canonical(&edge.to)?,
            });
            edge_ids.insert(edge, id);
        }
        let mut resolutions = Vec::new();
        for (row, edge, added, from_migrated) in rows {
            let id = *edge_ids
                .get(&edge)
                .ok_or_else(|| input(graph, "connections", "missing allocated edge"))?;
            resolutions.push(LegacyConnectionResolution {
                from: row.from,
                to: row.to,
                edge: id,
                disposition: if added {
                    LegacyConnectionDisposition::Added
                } else {
                    LegacyConnectionDisposition::Duplicate
                },
                from_migrated,
            });
        }
        let output = selected
            .map(|module| {
                canonical(&Endpoint {
                    module,
                    port: PortKey::try_from("out".to_owned())?,
                })
            })
            .transpose()?;
        let terminal = [
            ModuleType::StereoOutput,
            ModuleType::Amplifier,
            ModuleType::Mixer,
        ]
        .into_iter()
        .find_map(|kind| {
            descriptors
                .keys()
                .find(|address| address.kind() == kind)
                .copied()
        });
        let channel = |names: &[&str]| -> Result<Option<GraphEndpoint>> {
            if let Some(module) = terminal {
                let descriptor = descriptors
                    .get(&module)
                    .ok_or_else(|| input(graph, "voice.output", "missing terminal descriptor"))?;
                if let Some(name) = names.iter().find(|name| {
                    descriptor.ports.iter().any(|port| {
                        port.direction == PortDirection::Output && port.name.as_str() == **name
                    })
                }) {
                    return canonical(&Endpoint {
                        module,
                        port: PortKey::try_from((*name).to_owned())?,
                    })
                    .map(Some);
                }
            }
            Ok(output.clone())
        };
        let voice = LegacyVoiceOutputs {
            terminal: terminal
                .map(|address| {
                    self.bindings
                        .get(&address)
                        .map(|binding| binding.node())
                        .ok_or_else(|| input(graph, "voice.output", "missing planned terminal"))
                })
                .transpose()?,
            left: channel(&["out_l", "left", "out"])?,
            right: channel(&["out_r", "right", "out"])?,
        };
        let order = order
            .into_iter()
            .map(|a| {
                self.bindings
                    .get(&a)
                    .map(|b| b.node())
                    .ok_or_else(|| input(graph, "processing_order", "missing planned node"))
            })
            .collect::<Result<Vec<_>>>()?;
        Ok(PreparedLegacyVoiceTopology {
            graph,
            edges,
            output,
            voice,
            order,
            allocation: batch.candidate_snapshot(&authority)?,
            resolutions,
            source_token: Arc::clone(&self.token),
            destination: self.destination.clone(),
        })
    }
}
fn processing_order(
    graph: GraphId,
    nodes: impl Iterator<Item = LegacyModuleAddress>,
    edges: &BTreeSet<Edge>,
) -> Result<Vec<LegacyModuleAddress>> {
    let mut degree: BTreeMap<_, usize> = nodes.map(|node| (node, 0)).collect();
    let mut adjacency = BTreeMap::<_, Vec<_>>::new();
    for edge in edges {
        let count = degree
            .get_mut(&edge.to.module)
            .ok_or_else(|| input(graph, "connections", "unknown destination node"))?;
        *count = count
            .checked_add(1)
            .ok_or_else(|| input(graph, "connections", "incoming count overflow"))?;
        adjacency
            .entry(edge.from.module)
            .or_default()
            .push(edge.to.module);
    }
    for neighbors in adjacency.values_mut() {
        neighbors.sort_unstable();
    }
    let mut queue: VecDeque<_> = degree
        .iter()
        .filter_map(|(node, count)| (*count == 0).then_some(*node))
        .collect();
    let mut order = Vec::new();
    while let Some(node) = queue.pop_front() {
        order.push(node);
        if let Some(neighbors) = adjacency.get(&node) {
            for next in neighbors {
                let count = degree
                    .get_mut(next)
                    .ok_or_else(|| input(graph, "connections", "unknown adjacency node"))?;
                *count = count
                    .checked_sub(1)
                    .ok_or_else(|| input(graph, "connections", "incoming count underflow"))?;
                if *count == 0 {
                    queue.push_back(*next);
                }
            }
        }
    }
    if order.len() != degree.len() {
        return Err(input(
            graph,
            "connections",
            "directed cycle is not admitted",
        ));
    }
    Ok(order)
}
