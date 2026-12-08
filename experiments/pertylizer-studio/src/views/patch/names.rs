//! Display names shared by patch cards, the connection tree and the cable picker.
use crate::document::Error;
use std::collections::BTreeMap;
use synth_project_v2::{
    authoring::presentation::{module, ports},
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

/// A socket's short name. A name the type does not declare is shown as kept.
pub(super) fn port_label<'a>(variant: &str, key: &'a str, output: bool) -> &'a str {
    let direction = if output {
        synth_project_v2::authoring::presentation::PortDirection::Output
    } else {
        synth_project_v2::authoring::presentation::PortDirection::Input
    };
    ports(variant)
        .iter()
        .find(|p| p.key == key && p.direction == direction)
        .map_or(key, |p| p.short_name)
}

/// Each node's display name and native variant.
#[derive(Clone)]
pub(crate) struct PatchNames(BTreeMap<NodeId, (String, String)>);
impl PatchNames {
    pub fn new<'a>(nodes: impl IntoIterator<Item = &'a GraphNode>) -> Result<Self, Error> {
        let mut names = BTreeMap::new();
        let mut occurrences = BTreeMap::new();
        for node in nodes {
            let json = serde_json::to_value(&node.definition)?;
            let (kind, _) = json
                .as_object()
                .and_then(|obj| obj.iter().next())
                .ok_or("Missing native node kind")?;
            let number = occurrences.entry(kind.clone()).or_insert(0);
            *number += 1;
            let caption =
                module(kind).map_or_else(|| title(kind), |module| module.short_name.to_owned());
            names.insert(node.id, (format!("{caption} {number}"), kind.clone()));
        }
        Ok(Self(names))
    }
    pub fn module(&self, id: NodeId) -> Result<&str, Error> {
        self.0
            .get(&id)
            .map(|(name, _)| name.as_str())
            .ok_or_else(|| "Unknown module in patch".into())
    }
    pub fn connection(&self, from: &GraphEndpoint, to: &GraphEndpoint) -> Result<String, Error> {
        let endpoint = |ep: &GraphEndpoint, output| -> Result<String, Error> {
            let (name, variant) = self.0.get(&ep.node).ok_or("Unknown cable endpoint")?;
            Ok(format!(
                "{name} · {}",
                port_label(variant, ep.port.as_str(), output)
            ))
        };
        Ok(format!(
            "{} → {}",
            endpoint(from, true)?,
            endpoint(to, false)?
        ))
    }
}
