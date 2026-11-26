//! Display names shared by patch cards, the connection tree and the cable picker.
use crate::example_project::Error;
use std::collections::BTreeMap;
use synth_project_v2::{
    authoring::presentation::module_type,
    graph::{GraphEndpoint, GraphNode, NodeDefinition},
    identity::NodeId,
};
fn title(key: &str) -> String {
    let words = key.replace('_', " ");
    let mut chars = words.chars();
    chars.next().map_or_else(String::new, |first| {
        first.to_uppercase().collect::<String>() + chars.as_str()
    })
}

pub(super) fn port_label<'a>(definition: &NodeDefinition, key: &'a str, output: bool) -> &'a str {
    let direction = if output {
        synth_core::PortDirection::Output
    } else {
        synth_core::PortDirection::Input
    };
    module_type(definition)
        .and_then(|m| {
            m.ports
                .iter()
                .find(|p| p.key == key && p.direction == direction)
        })
        .map_or(
            match key {
                "out" => "Out",
                "in" => "In",
                "cv" => "CV",
                _ => key,
            },
            |p| p.short_name,
        )
}

pub(crate) struct PatchNames<'a>(BTreeMap<NodeId, (String, &'a NodeDefinition)>);
impl<'a> PatchNames<'a> {
    pub fn new(nodes: impl IntoIterator<Item = &'a GraphNode>) -> Result<Self, Error> {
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
            let caption = module_type(&node.definition)
                .map_or_else(|| title(kind), |module| module.short_name.to_owned());
            names.insert(node.id, (format!("{caption} {number}"), &node.definition));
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
            let (name, definition) = self.0.get(&ep.node).ok_or("Unknown cable endpoint")?;
            Ok(format!(
                "{name} · {}",
                port_label(definition, ep.port.as_str(), output)
            ))
        };
        Ok(format!(
            "{} → {}",
            endpoint(from, true)?,
            endpoint(to, false)?
        ))
    }
}
