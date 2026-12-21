//! Display names shared by patch cards, Inspector routing and the cable picker.
use crate::{document::Error, views::module::ModuleType};
use std::collections::BTreeMap;
use synth_project_v2::{
    authoring::presentation::PortDirection,
    graph::{GraphEndpoint, GraphNode},
    identity::NodeId,
};
fn title(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

/// Each node's display name and native variant.
#[derive(Clone)]
pub(crate) struct PatchNames(BTreeMap<NodeId, (String, ModuleType)>);
impl PatchNames {
    pub fn new<'a>(nodes: impl IntoIterator<Item = &'a GraphNode>) -> Result<Self, Error> {
        let mut names = BTreeMap::new();
        let mut occurrences = BTreeMap::new();
        for node in nodes {
            let kind = ModuleType::of(&node.definition)?;
            let number = occurrences.entry(kind.variant().to_owned()).or_insert(0);
            *number += 1;
            let caption = kind
                .info
                .map_or_else(|| title(kind.variant()), |m| m.short_name.to_owned());
            names.insert(node.id, (format!("{caption} {number}"), kind));
        }
        Ok(Self(names))
    }
    pub(in crate::views) fn kind(&self, id: NodeId) -> Option<&ModuleType> {
        self.0.get(&id).map(|(_, kind)| kind)
    }
    pub fn module(&self, id: NodeId) -> Result<&str, Error> {
        self.0
            .get(&id)
            .map(|(name, _)| name.as_str())
            .ok_or_else(|| "Unknown module in patch".into())
    }
    pub fn connection(&self, from: &GraphEndpoint, to: &GraphEndpoint) -> Result<String, Error> {
        let endpoint = |ep: &GraphEndpoint, direction| -> Result<String, Error> {
            let (name, kind) = self.0.get(&ep.node).ok_or("Unknown cable endpoint")?;
            Ok(format!(
                "{name} · {}",
                kind.ports
                    .iter()
                    .find(|p| p.key == ep.port.as_str() && p.direction == direction)
                    .map_or(ep.port.as_str(), |p| p.short_name)
            ))
        };
        Ok(format!(
            "{} → {}",
            endpoint(from, PortDirection::Output)?,
            endpoint(to, PortDirection::Input)?
        ))
    }
}
