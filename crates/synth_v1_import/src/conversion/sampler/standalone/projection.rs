//! Exact resources for supplied final standalone nodes, before package admission.
use super::{StandaloneSamplerGraph, StandaloneSamplerNodeConversion, check_batch};
use crate::conversion::{
    sample_library::LibraryConversionError,
    sampler::{SamplerError, SamplerLibrary},
};
use std::{collections::BTreeSet, sync::Arc};
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::AllocationAuthority,
    graph::NodeDefinition,
    sampling::{SampleAsset, SamplingData},
};

/// Exact resource values for the supplied nodes. Package admission must still
/// verify the assembled content, allocation state and complete resource closure.
#[derive(Debug)]
#[must_use]
pub struct StandaloneSamplerProjection {
    sampling: SamplingData,
    assets: CanonicalAssets,
}
impl StandaloneSamplerProjection {
    pub fn sampling(&self) -> &SamplingData {
        &self.sampling
    }
    pub fn assets(&self) -> &CanonicalAssets {
        &self.assets
    }
    pub fn into_parts(self) -> (SamplingData, CanonicalAssets) {
        (self.sampling, self.assets)
    }
}
impl StandaloneSamplerGraph {
    /// Select only final node references. Overwritten events remain in their
    /// original traces, without making their staged IDs package members.
    /// Input values and allocation state remain unchanged on success or error.
    pub fn project_resources(
        &self,
        library: &SamplerLibrary,
        nodes: &[StandaloneSamplerNodeConversion],
        authority: &AllocationAuthority,
    ) -> Result<StandaloneSamplerProjection, SamplerError> {
        if !Arc::ptr_eq(&self.bindings, &library.bindings) {
            return Err(SamplerError::LibraryContext);
        }
        check_batch(&self.bindings, &library.allocation, authority)?;
        self.bindings.verify_sampling(&library.sampling)?;
        let mut node_ids = BTreeSet::new();
        let mut source_paths = BTreeSet::new();
        let mut map_ids = BTreeSet::new();
        for node in nodes {
            if !Arc::ptr_eq(&node.trace.capture, &self.capture)
                || !Arc::ptr_eq(node.trace.bindings(), &self.bindings)
                || node.trace.target().graph != self.graph
                || !node_ids.insert(node.trace.target().node)
                || !source_paths.insert(node.trace.path().as_str())
                || node.definition.as_ref() != node.trace.expected()
            {
                return Err(SamplerError::LibraryContext);
            }
            match &node.definition {
                Some(NodeDefinition::Sampler(definition)) => {
                    map_ids.insert(definition.map);
                }
                None => {}
                Some(_) => return Err(SamplerError::LibraryContext),
            }
        }
        let maps: Vec<_> = library
            .sampling
            .maps()
            .iter()
            .filter(|map| map_ids.contains(&map.id()))
            .cloned()
            .collect();
        if maps.len() != map_ids.len() {
            return Err(SamplerError::LibraryContext);
        }
        let sample_ids: BTreeSet<_> = maps
            .iter()
            .flat_map(|map| map.zones().iter().map(|zone| zone.sample()))
            .collect();
        let samples: Vec<SampleAsset> = library
            .sampling
            .samples()
            .iter()
            .filter(|sample| sample_ids.contains(&sample.id()))
            .cloned()
            .collect();
        if samples.len() != sample_ids.len() {
            return Err(SamplerError::LibraryContext);
        }
        let sampling = SamplingData::new(samples, maps).map_err(LibraryConversionError::from)?;
        let mut assets = CanonicalAssets::default();
        for (id, encoding) in sampling.asset_references() {
            let lease = library
                .assets
                .lease(id, encoding)
                .map_err(LibraryConversionError::from)?;
            let inserted = assets
                .insert_lease(lease)
                .map_err(LibraryConversionError::from)?;
            if inserted != id {
                return Err(SamplerError::LibraryContext);
            }
        }
        Ok(StandaloneSamplerProjection { sampling, assets })
    }
}
