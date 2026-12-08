//! Join saved editor groups against the same captured voice/effect identities.
use super::*;
use crate::authoring::copy::legacy_modules::LegacyModuleAddress;
use serde::{Deserialize, Deserializer, de};
use serde_json::value::RawValue;
use std::collections::BTreeSet;
use synth_core::{PortDescriptor, PortDirection, params::ModuleType};
use synth_project_v2::{
    editor::{CanvasPosition, EditorLayoutScope, ExposedPort, ModuleGroup},
    identity::NodeId,
    values::PortKey,
};

/// V1's instrument-local group key; zero is valid and never a native identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(transparent)]
#[must_use]
pub(crate) struct SourceGroupId(u32);

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct SourcePort {
    label: String,
    module_id: String,
    port: PortKey,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SourceGroup {
    id: SourceGroupId,
    name: String,
    #[serde(default)]
    color: Option<String>,
    members: Vec<String>,
    collapsed: bool,
    #[serde(deserialize_with = "position")]
    position: CanvasPosition,
    #[serde(default)]
    exposed_inputs: Vec<SourcePort>,
    #[serde(default)]
    exposed_outputs: Vec<SourcePort>,
}

fn position<'de, D: Deserializer<'de>>(de: D) -> std::result::Result<CanvasPosition, D::Error> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Position {
        x: Box<RawValue>,
        y: Box<RawValue>,
    }
    let raw = Box::<RawValue>::deserialize(de)?;
    if !raw.get().trim_start().starts_with('{') {
        return Err(de::Error::custom("group position must be a JSON object"));
    }
    let source: Position =
        synth_project_v2::json::from_str(raw.get()).map_err(de::Error::custom)?;
    Ok(CanvasPosition {
        x: crate::legacy_json::parse_legacy_value(source.x.get()).map_err(de::Error::custom)?,
        y: crate::legacy_json::parse_legacy_value(source.y.get()).map_err(de::Error::custom)?,
    })
}

/// Complete instrument input is already byte-bounded by its source capture.
pub(super) fn parse(source: &SavedLegacyInstrument) -> Result<Vec<SourceGroup>> {
    synth_project_v2::json::from_str(source.patch("groups").unwrap_or("[]"))
        .map_err(|e| field(source.source(), "patch.groups", e.to_string()))
}

fn resolve(
    source: LegacyId,
    key: &str,
    bindings: &BTreeMap<LegacyModuleAddress, NodeId>,
) -> Result<NodeId> {
    let address = key
        .parse::<LegacyModuleAddress>()
        .map_err(|e| field(source, "patch.groups.module_id", e.to_string()))?;
    bindings.get(&address).copied().ok_or_else(|| {
        field(
            source,
            "patch.groups.module_id",
            format!("module {key} is absent from the captured instrument"),
        )
    })
}

/// Descriptor data captured before graph preparation consumes the host contexts.
#[must_use]
pub(super) struct GroupPorts(BTreeMap<NodeId, Vec<PortDescriptor>>);
impl GroupPorts {
    pub(super) fn capture(contexts: &[LegacyInstrumentGraphContext]) -> Self {
        Self(
            contexts
                .iter()
                .flat_map(|graph| &graph.contexts)
                .map(|module| (module.node, module.descriptor.ports.clone()))
                .collect(),
        )
    }
}

fn ports(
    source: LegacyId,
    ports: Vec<SourcePort>,
    bindings: &BTreeMap<LegacyModuleAddress, NodeId>,
    catalog: &GroupPorts,
    direction: PortDirection,
) -> Result<Vec<ExposedPort>> {
    ports
        .into_iter()
        .map(|port| {
            let node = resolve(source, &port.module_id, bindings)?;
            let address = port
                .module_id
                .parse::<LegacyModuleAddress>()
                .map_err(|e| field(source, "patch.groups.port", e.to_string()))?;
            let name = match (direction, address.kind(), port.port.as_str()) {
                (
                    PortDirection::Output,
                    ModuleType::Amplifier | ModuleType::StereoOutput,
                    "left",
                ) => "out_l",
                (
                    PortDirection::Output,
                    ModuleType::Amplifier | ModuleType::StereoOutput,
                    "right",
                ) => "out_r",
                _ => port.port.as_str(),
            };
            let descriptors = catalog
                .0
                .get(&node)
                .ok_or_else(|| field(source, "patch.groups.port", "missing captured descriptor"))?;
            let mut matches = descriptors.iter().filter(|p| p.name.as_str() == name);
            let descriptor = matches.next().ok_or_else(|| {
                field(
                    source,
                    "patch.groups.port",
                    format!(
                        "{}.{name}: port is absent from the captured descriptor",
                        port.module_id
                    ),
                )
            })?;
            if matches.next().is_some() || descriptor.direction != direction {
                return Err(field(
                    source,
                    "patch.groups.port",
                    "port is ambiguous or has the wrong direction",
                ));
            }
            Ok(ExposedPort {
                label: port.label,
                node,
                port: PortKey::try_from(name.to_owned())
                    .map_err(|e| field(source, "patch.groups.port", e.to_string()))?,
            })
        })
        .collect()
}

impl LegacyInstrumentImportPlan {
    /// Runs before the sole owner preparation; failure discards the whole candidate.
    pub(super) fn append_groups(
        &self,
        candidate: &mut ProjectCandidate,
        catalog: &GroupPorts,
    ) -> Result<()> {
        let authority = AllocationAuthority::open(candidate.allocation.clone());
        let mut batch = authority.begin();
        for report in &self.report.instruments {
            let b = report.binding;
            if report.groups.is_empty() {
                continue;
            }
            let bindings: BTreeMap<_, _> = self
                .graphs
                .graphs()
                .filter(|plan| plan.graph() == b.voice || plan.graph() == b.effects)
                .flat_map(LegacyModuleIdentityPlan::bindings)
                .map(|binding| (binding.address(), binding.node()))
                .collect();
            let mut ids = BTreeSet::new();
            let mut converted = Vec::new();
            for group in report.groups.iter().cloned() {
                if !ids.insert(group.id) {
                    return Err(field(
                        b.source,
                        "patch.groups.id",
                        "duplicate source group identity",
                    ));
                }
                let members = group
                    .members
                    .iter()
                    .map(|key| resolve(b.source, key, &bindings))
                    .collect::<Result<Vec<_>>>()?;
                let color = group
                    .color
                    .as_deref()
                    .map(|text| crate::authoring::saved_metadata::color(b.instance, text))
                    .transpose()
                    .map_err(|e| field(b.source, "patch.groups.color", e.to_string()))?;
                converted.push(ModuleGroup {
                    id: batch.allocate()?,
                    name: group.name,
                    color,
                    position: group.position,
                    collapsed: group.collapsed,
                    members,
                    inputs: ports(
                        b.source,
                        group.exposed_inputs,
                        &bindings,
                        catalog,
                        PortDirection::Input,
                    )?,
                    outputs: ports(
                        b.source,
                        group.exposed_outputs,
                        &bindings,
                        catalog,
                        PortDirection::Output,
                    )?,
                });
            }
            merge_layouts(candidate, b, converted)?;
        }
        candidate.allocation = batch.candidate_snapshot(&authority)?;
        Ok(())
    }
}

fn merge_layouts(
    candidate: &mut ProjectCandidate,
    b: LegacyInstrumentBinding,
    converted: Vec<ModuleGroup>,
) -> Result<()> {
    // A V1 editor surface can group voice modules and channel effects
    // together. Keep both owned graphs on one existing instrument scope.
    let effect_index = candidate
        .editor
        .layouts
        .iter()
        .position(|layout| layout.targets_graph(b.effects))
        .ok_or_else(|| field(b.source, "patch.groups", "effect layout is absent"))?;
    let effect_layout = candidate.editor.layouts.remove(effect_index);
    let voice_layout = candidate
        .editor
        .layouts
        .iter_mut()
        .find(|layout| layout.targets_graph(b.voice))
        .ok_or_else(|| field(b.source, "patch.groups", "voice layout is absent"))?;
    if voice_layout.viewport != effect_layout.viewport {
        return Err(field(
            b.source,
            "patch.groups",
            "instrument viewports disagree",
        ));
    }
    voice_layout.scope = EditorLayoutScope::Instrument {
        instrument: b.instance,
    };
    voice_layout.nodes.extend(effect_layout.nodes);
    voice_layout.groups = converted;
    Ok(())
}
