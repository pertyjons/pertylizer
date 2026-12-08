use super::*;
use crate::authoring::{saved_modules::OptionalField, saved_note_config::SavedLegacyNoteConfig};
use serde::{
    Deserialize,
    de::{DeserializeSeed, MapAccess, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{collections::BTreeSet, fmt};
use synth_project_v2::values::PortKey;
macro_rules! object {
    ($name:ident {$($required:ident),* ; $($optional:ident),*}) => {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name<'a> {
            $(#[serde(borrow)] $required: &'a RawValue,)*
            $(#[serde(borrow, default)] $optional: OptionalField<&'a RawValue>,)*
        }
    };
}
object!(Graph {id,name;description,color,nodes,node_descriptions,connections,node_positions});
object!(Connection {from,to,port;to_input});
object!(Position {x,y;});
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Color {
    r: u8,
    g: u8,
    b: u8,
}
#[derive(Deserialize)]
enum Signal {
    NoteStream,
    Value,
    Gate,
}
fn optional<'a>(value: OptionalField<&'a RawValue>, default: &'a str) -> &'a str {
    match value {
        OptionalField::Absent => default,
        OptionalField::Value(raw) => raw.get(),
    }
}
fn read<'a, T: Deserialize<'a>>(text: &'a str, path: &str) -> PoolResult<T> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value = T::deserialize(synth_project_v2::json::Strict(&mut de))
        .map_err(|e| invalid(path, e.to_string()))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(value)
}
struct NodeKeySeed {
    full: bool,
}
impl<'de> DeserializeSeed<'de> for NodeKeySeed {
    type Value = LegacyNoteNodeKey;
    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<Self::Value, D::Error> {
        if self.full {
            return Err(serde::de::Error::custom("source entry capacity"));
        }
        de.deserialize_str(self)
    }
}
impl Visitor<'_> for NodeKeySeed {
    type Value = LegacyNoteNodeKey;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("source u32 node key")
    }
    fn visit_str<E: serde::de::Error>(self, key: &str) -> Result<Self::Value, E> {
        crate::legacy_json::legacy_u32_map_key::<E>(key).map(LegacyNoteNodeKey::new)
    }
}
struct Bounded {
    limit: usize,
    map: bool,
}
impl<'de> DeserializeSeed<'de> for Bounded {
    type Value = Vec<(Option<LegacyNoteNodeKey>, &'de RawValue)>;
    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<Self::Value, D::Error> {
        if self.map {
            de.deserialize_map(self)
        } else {
            de.deserialize_seq(self)
        }
    }
}
impl<'de> Visitor<'de> for Bounded {
    type Value = Vec<(Option<LegacyNoteNodeKey>, &'de RawValue)>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("bounded source collection")
    }
    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Self::Value, A::Error> {
        let mut result = Vec::new();
        while let Some(raw) = seq.next_element::<&RawValue>()? {
            if result.len() == self.limit {
                return Err(serde::de::Error::custom("source entry capacity"));
            }
            result.push((None, raw));
        }
        Ok(result)
    }
    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<Self::Value, A::Error> {
        let mut result = Vec::new();
        let mut keys = BTreeSet::new();
        // MapAccess invokes the seed only when another entry exists. Refuse
        // there before requesting even a decoded/owned key from JSON.
        while let Some(key) = map.next_key_seed(NodeKeySeed {
            full: result.len() == self.limit,
        })? {
            if !keys.insert(key) {
                return Err(serde::de::Error::custom(
                    "duplicate normalized source node key",
                ));
            }
            let raw = map.next_value::<&RawValue>()?;
            result.push((Some(key), raw));
        }
        Ok(result)
    }
}
fn entries<'a>(
    text: &'a str,
    limit: usize,
    map: bool,
    path: &str,
) -> PoolResult<Vec<(Option<LegacyNoteNodeKey>, &'a RawValue)>> {
    let mut de = serde_json::Deserializer::from_str(text);
    let result = Bounded { limit, map }
        .deserialize(&mut de)
        .map_err(|e| invalid(path, e.to_string()))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(result)
}
fn node_map<'a>(
    text: &'a str,
    limit: usize,
    path: &str,
) -> PoolResult<BTreeMap<LegacyNoteNodeKey, &'a RawValue>> {
    entries(text, limit, true, path)?
        .into_iter()
        .map(|(key, value)| {
            key.map(|key| (key, value))
                .ok_or_else(|| invalid(path, "source object required"))
        })
        .collect()
}
fn position(raw: &str, path: &str) -> PoolResult<CanvasPosition> {
    let value: Position<'_> = read(raw, path)?;
    let scalar = |raw: &RawValue| {
        crate::legacy_json::parse_legacy_value(raw.get()).map_err(|e| invalid(path, e.to_string()))
    };
    Ok(CanvasPosition {
        x: scalar(value.x)?,
        y: scalar(value.y)?,
    })
}
fn control(config: &NoteGridConfig, index: u8, path: &str) -> PoolResult<NoteInput> {
    let key = match config {
        NoteGridConfig::ProbabilityGate { .. } if index == 0 => "threshold",
        NoteGridConfig::Script { .. } => match index {
            0 => "in1",
            1 => "in2",
            2 => "in3",
            3 => "in4",
            _ => return Err(invalid(path, "invalid source control input")),
        },
        _ => return Err(invalid(path, "target has no such control input")),
    };
    Ok(NoteInput::Control(
        PortKey::try_from(key.to_owned()).map_err(|e| invalid(path, e.to_string()))?,
    ))
}
pub(super) fn parse(text: &str, limits: LegacyNotePoolLimits) -> PoolResult<SavedLegacyNotePool> {
    if text.len() > limits.bytes.get() {
        return Err(invalid("note_graphs", "source byte capacity"));
    }
    let mut graphs = Vec::new();
    let mut keys = BTreeSet::new();
    let mut total_nodes = 0usize;
    let mut total_edges = 0usize;
    for (index, (_, raw)) in entries(text, limits.graphs.get(), false, "note_graphs")?
        .into_iter()
        .enumerate()
    {
        let path = format!("note_graphs[{index}]");
        let source: Graph<'_> = read(raw.get(), &path)?;
        let key = LegacyNoteGraphKey::new(read(source.id.get(), &format!("{path}.id"))?);
        if !keys.insert(key) {
            return Err(invalid(&path, "duplicate source graph identity"));
        }
        let node_cap = limits
            .nodes_per_graph
            .get()
            .min(limits.nodes.get().saturating_sub(total_nodes));
        let raw_nodes = node_map(
            optional(source.nodes, "{}"),
            node_cap,
            &format!("{path}.nodes"),
        )?;
        total_nodes += raw_nodes.len();
        let descriptions = node_map(
            optional(source.node_descriptions, "{}"),
            node_cap,
            &format!("{path}.node_descriptions"),
        )?;
        let positions = node_map(
            optional(source.node_positions, "{}"),
            node_cap,
            &format!("{path}.node_positions"),
        )?;
        for key in descriptions.keys().chain(positions.keys()) {
            if !raw_nodes.contains_key(key) {
                return Err(invalid(&path, "metadata refers to absent source node"));
            }
        }
        let mut nodes = BTreeMap::new();
        for (node, config) in raw_nodes {
            let np = format!("{path}.nodes[{}]", node.get());
            let (config, receipt) =
                SavedLegacyNoteConfig::parse(config.get(), limits.configuration)
                    .and_then(SavedLegacyNoteConfig::project)
                    .map_err(|e| invalid(&np, e.to_string()))?
                    .into_parts();
            let description = descriptions
                .get(&node)
                .map_or(Ok(String::new()), |v| read(v.get(), &np))?;
            let position = positions
                .get(&node)
                .map(|v| position(v.get(), &np))
                .transpose()?;
            let _previous = nodes.insert(
                node,
                LegacyPooledNoteNode {
                    key: node,
                    description,
                    position,
                    config,
                    receipt,
                },
            );
        }
        let edge_cap = limits
            .edges_per_graph
            .get()
            .min(limits.edges.get().saturating_sub(total_edges));
        let mut connections = Vec::new();
        for (index, (_, raw)) in entries(
            optional(source.connections, "[]"),
            edge_cap,
            false,
            &format!("{path}.connections"),
        )?
        .into_iter()
        .enumerate()
        {
            let ep = format!("{path}.connections[{index}]");
            let edge: Connection<'_> = read(raw.get(), &ep)?;
            let from = LegacyNoteNodeKey::new(read(edge.from.get(), &ep)?);
            let to = LegacyNoteNodeKey::new(read(edge.to.get(), &ep)?);
            let source = nodes
                .get(&from)
                .ok_or_else(|| invalid(&ep, "missing source node"))?;
            let target = nodes
                .get(&to)
                .ok_or_else(|| invalid(&ep, "missing destination node"))?;
            let defaulted = matches!(edge.to_input, OptionalField::Absent);
            let index_value: u8 = read(optional(edge.to_input, "0"), &ep)?;
            let (signal, input) = match read::<Signal>(edge.port.get(), &ep)? {
                Signal::NoteStream => {
                    if !source.config.stream_output() || !target.config.stream_input() {
                        return Err(invalid(&ep, "invalid stream endpoint"));
                    }
                    (NoteSignal::Notes, NoteInput::Notes)
                }
                signal => {
                    if !source.config.value_output() {
                        return Err(invalid(&ep, "source has no value output"));
                    }
                    (
                        if matches!(signal, Signal::Value) {
                            NoteSignal::Value
                        } else {
                            NoteSignal::Gate
                        },
                        control(&target.config, index_value, &ep)?,
                    )
                }
            };
            connections.push(LegacyPooledNoteConnection {
                from,
                to,
                signal,
                input,
                source_input: LegacyNoteControlIndex::new(index_value),
                input_defaulted: defaulted,
                source_index: LegacyNotePoolSourceIndex::new(index),
            });
        }
        total_edges += connections.len();
        let color: Option<Color> = read(optional(source.color, "null"), &format!("{path}.color"))?;
        let mut graph = LegacyPooledNoteGraph {
            key,
            raw: raw.get().to_owned(),
            source_index: LegacyNotePoolSourceIndex::new(index),
            name: read(source.name.get(), &format!("{path}.name"))?,
            description: read(
                optional(source.description, "\"\""),
                &format!("{path}.description"),
            )?,
            color: color.map(|v| ProjectColor::new([v.r, v.g, v.b, 255])),
            nodes,
            connections,
            output: None,
        };
        graph.output = topology::output(&graph, &path)?;
        graphs.push(graph);
    }
    Ok(SavedLegacyNotePool {
        raw: text.to_owned(),
        graphs,
    })
}
