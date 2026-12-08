use super::*;
use crate::{authoring::saved_modules::OptionalField, legacy_json::parse_legacy_value};
use serde::{
    Deserialize,
    de::{DeserializeSeed, MapAccess, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{collections::BTreeSet, fmt};
use synth_project_v2::mod_grid::{ModMidiChannelRequest, ModMidiChannelSelection};
macro_rules! object {
    ($name:ident {$($required:ident),* ; $($optional:ident),*})=>{
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct $name<'a>{
            $(#[serde(borrow)]$required:&'a RawValue,)*
            $(#[serde(borrow,default)]$optional:OptionalField<&'a RawValue>,)*
        }
    };
}
object!(Graph {id,name;scope,assigned_tracks,description,color,nodes,node_descriptions,connections,node_positions});
object!(Connection {from,from_port,to,to_port;});
object!(Position {x,y;});
object!(Module {module_type;params,seed});
object!(Macro {name;value});
object!(Transport {;source});
object!(MidiCc {;cc,channel});
object!(AudioTap {source;});
object!(Target {target;amount,combine});
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Color {
    r: u8,
    g: u8,
    b: u8,
}
#[derive(Deserialize)]
enum Kind<'a> {
    Module(#[serde(borrow)] &'a RawValue),
    Macro(#[serde(borrow)] &'a RawValue),
    Transport(#[serde(borrow)] &'a RawValue),
    MidiCc(#[serde(borrow)] &'a RawValue),
    AudioTap(#[serde(borrow)] &'a RawValue),
    Target(#[serde(borrow)] &'a RawValue),
}
#[derive(Deserialize)]
enum Scope {
    Global,
    Track,
}
#[derive(Deserialize)]
enum TransportSource {
    BeatPhase,
    BarPhase,
    Tempo,
    PositionBeats,
}
#[derive(Deserialize)]
enum Tap {
    Track(LegacyTrackKey),
    Master,
}
#[derive(Deserialize)]
enum Combine {
    Add,
}
pub(super) fn present<'a>(value: &OptionalField<&'a RawValue>) -> Option<&'a RawValue> {
    match value {
        OptionalField::Absent => None,
        OptionalField::Value(raw) => Some(*raw),
    }
}
pub(super) fn text<'a>(value: &OptionalField<&'a RawValue>, default: &'a str) -> &'a str {
    present(value).map_or(default, RawValue::get)
}
pub(super) fn read<'a, T: Deserialize<'a>>(text: &'a str, path: &str) -> PoolResult<T> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value = T::deserialize(synth_project_v2::json::Strict(&mut de))
        .map_err(|e| invalid(path, e.to_string()))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(value)
}
fn fields(values: &[(&'static str, Option<&RawValue>)]) -> Vec<LegacyModField> {
    values
        .iter()
        .map(|(field, raw)| LegacyModField {
            field,
            raw: raw.map(|v| v.get().to_owned()),
        })
        .collect()
}
#[derive(Clone, Copy)]
enum Collection {
    Sequence,
    Nodes,
    Parameters,
}
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
enum Key {
    Node(LegacyModNodeKey),
    Parameter(String),
}
struct KeySeed {
    full: bool,
    kind: Collection,
}
impl<'de> DeserializeSeed<'de> for KeySeed {
    type Value = Key;
    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<Key, D::Error> {
        if self.full {
            return Err(serde::de::Error::custom("source entry capacity"));
        }
        de.deserialize_str(self)
    }
}
impl Visitor<'_> for KeySeed {
    type Value = Key;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("source map key")
    }
    fn visit_str<E: serde::de::Error>(self, key: &str) -> Result<Key, E> {
        match self.kind {
            Collection::Nodes => crate::legacy_json::legacy_u32_map_key::<E>(key)
                .map(|v| Key::Node(LegacyModNodeKey::new(v))),
            Collection::Parameters => Ok(Key::Parameter(key.to_owned())),
            Collection::Sequence => Err(E::custom("source array required")),
        }
    }
}
struct Bounded {
    limit: usize,
    kind: Collection,
}
impl<'de> DeserializeSeed<'de> for Bounded {
    type Value = Vec<(Option<Key>, &'de RawValue)>;
    fn deserialize<D: serde::Deserializer<'de>>(self, de: D) -> Result<Self::Value, D::Error> {
        if matches!(self.kind, Collection::Sequence) {
            de.deserialize_seq(self)
        } else {
            de.deserialize_map(self)
        }
    }
}
impl<'de> Visitor<'de> for Bounded {
    type Value = Vec<(Option<Key>, &'de RawValue)>;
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
        while let Some(key) = map.next_key_seed(KeySeed {
            full: result.len() == self.limit,
            kind: self.kind,
        })? {
            if !keys.insert(key.clone()) {
                return Err(serde::de::Error::custom("duplicate normalized source key"));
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
    kind: Collection,
    path: &str,
) -> PoolResult<Vec<(Option<Key>, &'a RawValue)>> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value = Bounded { limit, kind }
        .deserialize(&mut de)
        .map_err(|e| invalid(path, e.to_string()))?;
    de.end().map_err(|e| invalid(path, e.to_string()))?;
    Ok(value)
}
fn nodes<'a>(
    text: &'a str,
    limit: usize,
    path: &str,
) -> PoolResult<BTreeMap<LegacyModNodeKey, &'a RawValue>> {
    entries(text, limit, Collection::Nodes, path)?
        .into_iter()
        .map(|(key, raw)| {
            if let Some(Key::Node(key)) = key {
                Ok((key, raw))
            } else {
                Err(invalid(path, "source node map required"))
            }
        })
        .collect()
}
fn position(raw: &str, path: &str) -> PoolResult<CanvasPosition> {
    let value: Position<'_> = read(raw, path)?;
    Ok(CanvasPosition {
        x: parse_legacy_value(value.x.get()).map_err(|e| invalid(path, e.to_string()))?,
        y: parse_legacy_value(value.y.get()).map_err(|e| invalid(path, e.to_string()))?,
    })
}
#[derive(Default)]
struct Totals {
    nodes: usize,
    edges: usize,
    assignments: usize,
    parameters: usize,
}
pub(super) fn parse(text: &str, limits: LegacyModPoolLimits) -> PoolResult<SavedLegacyModPool> {
    if text.len() > limits.bytes.get() {
        return Err(invalid("mod_graphs", "source byte capacity"));
    }
    let mut graphs = Vec::new();
    let mut keys = BTreeSet::new();
    let mut totals = Totals::default();
    for (index, (_, raw)) in entries(
        text,
        limits.graphs.get(),
        Collection::Sequence,
        "mod_graphs",
    )?
    .into_iter()
    .enumerate()
    {
        let path = format!("mod_graphs[{index}]");
        let graph = graph(raw, index, limits, &mut totals, &path)?;
        if !keys.insert(graph.key) {
            return Err(invalid(&path, "duplicate source graph identity"));
        }
        graphs.push(graph);
    }
    Ok(SavedLegacyModPool {
        raw: text.to_owned(),
        graphs,
    })
}
fn graph(
    raw: &RawValue,
    index: usize,
    limits: LegacyModPoolLimits,
    totals: &mut Totals,
    path: &str,
) -> PoolResult<LegacyPooledModGraph> {
    let source: Graph<'_> = read(raw.get(), path)?;
    let cap = limits
        .nodes_per_graph
        .get()
        .min(limits.nodes.get().saturating_sub(totals.nodes));
    let raw_nodes = nodes(text(&source.nodes, "{}"), cap, path)?;
    totals.nodes += raw_nodes.len();
    let descriptions = nodes(text(&source.node_descriptions, "{}"), cap, path)?;
    let positions = nodes(text(&source.node_positions, "{}"), cap, path)?;
    if descriptions
        .keys()
        .chain(positions.keys())
        .any(|key| !raw_nodes.contains_key(key))
    {
        return Err(invalid(path, "metadata refers to absent source node"));
    }
    let mut parsed = BTreeMap::new();
    for (key, raw) in raw_nodes {
        let np = format!("{path}.nodes[{}]", key.get());
        let (config, mut receipts) = config(raw.get(), limits, totals, &np)?;
        let desc = descriptions.get(&key).copied();
        let pos = positions.get(&key).copied();
        receipts.extend(fields(&[
            ("node_description", desc),
            ("node_position", pos),
        ]));
        let _previous = parsed.insert(
            key,
            LegacyPooledModNode {
                key,
                raw: raw.get().to_owned(),
                description: desc.map_or(Ok(String::new()), |v| read(v.get(), &np))?,
                position: pos.map(|v| position(v.get(), &np)).transpose()?,
                config,
                fields: receipts,
            },
        );
    }
    let mut assigned_tracks = Vec::new();
    for (_, raw) in entries(
        text(&source.assigned_tracks, "[]"),
        limits.assignments.get().saturating_sub(totals.assignments),
        Collection::Sequence,
        path,
    )? {
        assigned_tracks.push(read(raw.get(), path)?);
    }
    totals.assignments += assigned_tracks.len();
    let mut connections = Vec::new();
    let cap = limits
        .edges_per_graph
        .get()
        .min(limits.edges.get().saturating_sub(totals.edges));
    for (index, (_, raw)) in entries(
        text(&source.connections, "[]"),
        cap,
        Collection::Sequence,
        path,
    )?
    .into_iter()
    .enumerate()
    {
        let edge: Connection<'_> = read(raw.get(), path)?;
        connections.push(LegacyPooledModConnection {
            from: read(edge.from.get(), path)?,
            to: read(edge.to.get(), path)?,
            from_port: read(edge.from_port.get(), path)?,
            to_port: read(edge.to_port.get(), path)?,
            source_index: LegacyModSourceIndex::new(index),
        });
    }
    totals.edges += connections.len();
    let color: Option<Color> = read(text(&source.color, "null"), path)?;
    let scope = match read::<Scope>(text(&source.scope, "\"Global\""), path)? {
        Scope::Global => ModGridScope::Global,
        Scope::Track => ModGridScope::Track,
    };
    let graph = LegacyPooledModGraph {
        key: read(source.id.get(), path)?,
        raw: raw.get().to_owned(),
        source_index: LegacyModSourceIndex::new(index),
        name: read(source.name.get(), path)?,
        description: read(text(&source.description, "\"\""), path)?,
        color: color.map(|v| ProjectColor::new([v.r, v.g, v.b, 255])),
        scope,
        assigned_tracks,
        nodes: parsed,
        connections,
        fields: fields(&[
            ("id", Some(source.id)),
            ("name", Some(source.name)),
            ("scope", present(&source.scope)),
            ("assigned_tracks", present(&source.assigned_tracks)),
            ("description", present(&source.description)),
            ("color", present(&source.color)),
            ("nodes", present(&source.nodes)),
            ("node_descriptions", present(&source.node_descriptions)),
            ("connections", present(&source.connections)),
            ("node_positions", present(&source.node_positions)),
        ]),
    };
    topology::check(&graph, path)?;
    Ok(graph)
}
fn module(
    raw: &str,
    limits: LegacyModPoolLimits,
    totals: &mut Totals,
    path: &str,
) -> PoolResult<(LegacyModConfig, Vec<LegacyModField>)> {
    let value: Module<'_> = read(raw, path)?;
    let cap = limits
        .parameters_per_module
        .get()
        .min(limits.parameters.get().saturating_sub(totals.parameters));
    let mut parameters = BTreeMap::new();
    let raw_params = text(&value.params, "{}");
    for (key, raw) in entries(raw_params, cap, Collection::Parameters, path)? {
        let Some(Key::Parameter(key)) = key else {
            return Err(invalid(path, "source parameter map required"));
        };
        let scalar = crate::legacy_json::parse_legacy_scalar(raw.get())
            .map_err(|e| invalid(format!("{path}.params.{key}"), e.to_string()))?;
        let _previous = parameters.insert(
            key,
            LegacyModParameter {
                raw: raw.get().to_owned(),
                value: LegacyModParameterValue(scalar),
            },
        );
    }
    totals.parameters += parameters.len();
    let seed: Option<u64> = read(text(&value.seed, "null"), path)?;
    Ok((
        LegacyModConfig::Module(LegacyModModule {
            kind: read(value.module_type.get(), path)?,
            parameters_raw: raw_params.to_owned(),
            parameters,
            seed: seed.map(ModModuleSeed::new),
        }),
        fields(&[
            ("module_type", Some(value.module_type)),
            ("params", present(&value.params)),
            ("seed", present(&value.seed)),
        ]),
    ))
}
fn config(
    raw: &str,
    limits: LegacyModPoolLimits,
    totals: &mut Totals,
    path: &str,
) -> PoolResult<(LegacyModConfig, Vec<LegacyModField>)> {
    match read::<Kind<'_>>(raw, path)? {
        Kind::Module(raw) => module(raw.get(), limits, totals, path),
        Kind::Macro(raw) => {
            let v: Macro<'_> = read(raw.get(), path)?;
            Ok((
                LegacyModConfig::Macro {
                    name: read(v.name.get(), path)?,
                    value: parse_legacy_value(text(&v.value, "0"))
                        .map_err(|e| invalid(path, e.to_string()))?,
                },
                fields(&[("name", Some(v.name)), ("value", present(&v.value))]),
            ))
        }
        Kind::Transport(raw) => {
            let v: Transport<'_> = read(raw.get(), path)?;
            let source = match read::<TransportSource>(text(&v.source, "\"BeatPhase\""), path)? {
                TransportSource::BeatPhase => ModTransportSource::BeatPhase,
                TransportSource::BarPhase => ModTransportSource::BarPhase,
                TransportSource::Tempo => ModTransportSource::Tempo,
                TransportSource::PositionBeats => ModTransportSource::PositionBeats,
            };
            Ok((
                LegacyModConfig::Transport { source },
                fields(&[("source", present(&v.source))]),
            ))
        }
        Kind::MidiCc(raw) => {
            let v: MidiCc<'_> = read(raw.get(), path)?;
            let channel = read::<Option<u8>>(text(&v.channel, "null"), path)?
                .map_or(ModMidiChannelSelection::Omni {}, |v| {
                    ModMidiChannelSelection::ChannelRequest(ModMidiChannelRequest::new(v))
                });
            Ok((
                LegacyModConfig::MidiCc {
                    cc: read(text(&v.cc, "0"), path)?,
                    channel,
                },
                fields(&[("cc", present(&v.cc)), ("channel", present(&v.channel))]),
            ))
        }
        Kind::AudioTap(raw) => {
            let v: AudioTap<'_> = read(raw.get(), path)?;
            let source = match read::<Tap>(v.source.get(), path)? {
                Tap::Master => LegacyModAudioTap::Master,
                Tap::Track(id) => LegacyModAudioTap::Track(id),
            };
            Ok((
                LegacyModConfig::AudioTap { source },
                fields(&[("source", Some(v.source))]),
            ))
        }
        Kind::Target(raw) => {
            let v: Target<'_> = read(raw.get(), path)?;
            let (target, extra) = target::parse(v.target.get(), path)?;
            let Combine::Add = read::<Combine>(text(&v.combine, "\"Add\""), path)?;
            let mut receipts = fields(&[
                ("target", Some(v.target)),
                ("amount", present(&v.amount)),
                ("combine", present(&v.combine)),
            ]);
            receipts.extend(extra);
            Ok((
                LegacyModConfig::Target {
                    target,
                    amount: parse_legacy_value(text(&v.amount, "0"))
                        .map_err(|e| invalid(path, e.to_string()))?,
                    combine: ModCombine::Add,
                },
                receipts,
            ))
        }
    }
}
