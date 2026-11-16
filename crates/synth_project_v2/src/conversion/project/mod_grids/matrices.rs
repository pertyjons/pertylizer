//! Source factory instance addresses precede retained native Matrix endpoints.
use super::*;
use crate::{
    authoring::copy::legacy_modules::{LegacyModuleAddress, LegacyModuleInstance},
    conversion::graph_parts::ModGridModuleBindings,
};

#[must_use]
pub(super) struct SourceHostCensus {
    entries: Vec<(LegacyModNodeKey, LegacyModuleAddress, ModuleType)>,
}
impl SourceHostCensus {
    pub(super) fn capture(draft: &Draft) -> Result<Self, ProjectModGridError> {
        let mut counts = BTreeMap::new();
        for node in &draft.nodes {
            if let Some(key) = node.key {
                *counts.entry(key).or_insert(0usize) += 1;
            }
        }
        let mut counters = BTreeMap::new();
        let mut entries = Vec::new();
        // preflight sorted nodes by numeric source key, not JSON map order.
        for node in &draft.nodes {
            let Some(key) = node.key.filter(|key| counts.get(key) == Some(&1)) else {
                continue;
            };
            if node.tag != Some("Module") {
                continue;
            }
            let Some(kind) = node
                .body
                .as_ref()
                .map(|body| body.field("module_type"))
                .transpose()?
                .flatten()
                .and_then(|field| serde_json::from_str::<ModuleType>(field.raw()).ok())
                // V1 factory admission, independently of native catalogue coverage.
                .filter(|kind| kind.is_voice_module())
            else {
                continue;
            };
            let count = counters.entry(kind).or_insert(LegacyModuleInstance::new(0));
            *count = LegacyModuleInstance::new(
                count
                    .as_u16()
                    .checked_add(1)
                    .ok_or(ProjectModGridError::Limit)?,
            );
            let address = format!("{}-{}", kind.prefix(), count.as_u16())
                .parse()
                .map_err(|_| ProjectModGridError::Context)?;
            entries.push((key, address, kind));
        }
        Ok(Self { entries })
    }
    pub(super) fn bind(
        self,
        state: &State,
        scope: JsonPointer,
        graph: GraphId,
        keys: &BTreeMap<LegacyModNodeKey, NodeId>,
    ) -> Result<ModGridModuleBindings, ProjectModGridError> {
        Ok(ModGridModuleBindings::new(
            state.source.clone(),
            scope,
            graph,
            self.entries
                .into_iter()
                .map(|(key, address, kind)| (address, kind, keys.get(&key).copied())),
        )?)
    }
}

pub(super) fn finish(
    parameters: &mut [ModuleTrace],
    nodes: &mut [ModGridNode],
    bindings: &ModGridModuleBindings,
    catalogue: &Catalogue,
) -> Result<(), ProjectModGridError> {
    for trace in parameters {
        if let ModuleTrace::Matrix(trace) = trace {
            let (slots, diagnostics) = trace.bind_mod_grid(bindings, catalogue)?;
            trace.finish(slots, diagnostics)?;
            let node = nodes
                .iter_mut()
                .find(|node| node.id == trace.node())
                .ok_or(ProjectModGridError::Context)?;
            let ModGridConfig::Module { definition, .. } = &mut node.config else {
                return Err(ProjectModGridError::Context);
            };
            **definition = trace.definition().clone();
        }
    }
    Ok(())
}
