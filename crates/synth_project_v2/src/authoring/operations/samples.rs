//! Immutable payload staging and canonical sampling edits, without file I/O.
use super::*;
use crate::{
    assets::{AssetError, CanonicalAsset, CanonicalAssets},
    identity::SampleMapId,
    sampling::{
        SampleAsset, SampleDefaults, SampleMap, SampleSource, SampleZone, SampleZoneSettings,
        SamplingData, ZoneSelection,
    },
};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SampleImportMetadata {
    pub name: String,
    pub description: String,
    pub defaults: SampleDefaults,
    pub source: SampleSource,
}

#[derive(Debug, Clone, PartialEq)]
pub struct OneZoneMapDraft {
    pub name: String,
    pub selection: ZoneSelection,
    pub settings: SampleZoneSettings,
}

#[derive(Debug, Error)]
pub enum SampleImportError {
    #[error("the playable payload must be canonical PCM")]
    NotPcm,
    #[error(
        "the supplied original payload must be explicitly referenced by sample source metadata"
    )]
    UnreferencedOriginal,
    #[error("incoming payload byte length overflow")]
    ByteOverflow,
    #[error("asset staging failed: {0}")]
    Asset(#[from] AssetError),
}

/// A repeated import deliberately creates fresh sample/map/zone identities;
/// identical payloads deduplicate in the retained store. Every supplied blob
/// has an explicit sample reference. Existing source payload references are
/// allowed and validated together with the final candidate.
#[derive(Debug, Clone)]
#[must_use]
pub struct PcmSampleImport {
    metadata: Box<SampleImportMetadata>,
    pcm: crate::assets::AssetId,
    assets: CanonicalAssets,
    incoming_bytes: u64,
    map: Option<Box<OneZoneMapDraft>>,
}
impl PartialEq for PcmSampleImport {
    fn eq(&self, other: &Self) -> bool {
        self.metadata == other.metadata
            && self.pcm == other.pcm
            && self.map == other.map
            && self.incoming_bytes == other.incoming_bytes
            && self
                .assets
                .iter()
                .map(|a| (a.id(), a.encoding(), a.bytes()))
                .eq(other
                    .assets
                    .iter()
                    .map(|a| (a.id(), a.encoding(), a.bytes())))
    }
}
impl PcmSampleImport {
    pub fn new(
        pcm: CanonicalAsset,
        original: Option<CanonicalAsset>,
        metadata: SampleImportMetadata,
        map: Option<OneZoneMapDraft>,
    ) -> Result<Self, SampleImportError> {
        if pcm.pcm_shape().is_none() {
            return Err(SampleImportError::NotPcm);
        }
        if original
            .as_ref()
            .is_some_and(|asset| metadata.source.original_bytes() != Some(asset.id()))
        {
            return Err(SampleImportError::UnreferencedOriginal);
        }
        let pcm_id = pcm.id();
        let incoming_bytes = u64::try_from(pcm.bytes().len())
            .ok()
            .and_then(|n| {
                original.as_ref().map_or(Some(n), |a| {
                    n.checked_add(u64::try_from(a.bytes().len()).ok()?)
                })
            })
            .ok_or(SampleImportError::ByteOverflow)?;
        let assets =
            CanonicalAssets::default().admit_batch(std::iter::once(pcm).chain(original))?;
        Ok(Self {
            metadata: Box::new(metadata),
            pcm: pcm_id,
            assets,
            incoming_bytes,
            map: map.map(Box::new),
        })
    }
}

/// Positions select an earlier import with an explicitly requested map. Bare
/// sample imports, forward references and arbitrary guessed new IDs refuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SampleMapTarget {
    Existing(SampleMapId),
    CreatedBy(OperationPosition),
}

pub(super) struct SampleState {
    pub assets: CanonicalAssets,
    pub incoming_bytes: u64,
    maps: Vec<Option<SampleMapId>>,
    pending_map: Option<SampleMapId>,
}
impl SampleState {
    pub fn new(assets: CanonicalAssets) -> Self {
        Self {
            assets,
            incoming_bytes: 0,
            maps: vec![],
            pending_map: None,
        }
    }
    pub fn finish_step(&mut self) {
        self.maps.push(self.pending_map.take());
    }
    pub fn import(
        &mut self,
        candidate: &mut ProjectCandidate,
        batch: &mut AllocationBatch,
        import: PcmSampleImport,
        created: &mut Vec<EntityIdentity>,
        touched: &mut BTreeSet<EditedEntity>,
    ) -> Result<(), EditError> {
        self.incoming_bytes = self
            .incoming_bytes
            .checked_add(import.incoming_bytes)
            .ok_or(EditError::Invalid("incoming asset byte length overflow"))?;
        self.assets = self
            .assets
            .retain_admitted(&import.assets)
            .map_err(|_| EditError::Invalid("asset staging failed"))?;
        let sample_id = batch.allocate()?;
        let sample = SampleAsset::new(
            sample_id,
            import.metadata.name,
            import.metadata.description,
            import.pcm,
            import.metadata.defaults,
            import.metadata.source,
        );
        let mut samples = candidate.sampling.samples().to_vec();
        let mut maps = candidate.sampling.maps().to_vec();
        samples.push(sample);
        created.push(EntityIdentity::of(sample_id));
        touched.insert(EditedEntity::Sample(sample_id));
        if let Some(map) = import.map {
            let map_id = batch.allocate()?;
            let zone_id = batch.allocate()?;
            maps.push(
                SampleMap::new(
                    map_id,
                    map.name,
                    map.selection,
                    vec![SampleZone::new(zone_id, sample_id, map.settings)],
                )
                .map_err(|_| EditError::Invalid("invalid sample map"))?,
            );
            self.pending_map = Some(map_id);
            created.extend([EntityIdentity::of(map_id), EntityIdentity::of(zone_id)]);
            touched.extend([
                EditedEntity::SampleMap(map_id),
                EditedEntity::SampleZone(zone_id),
            ]);
        }
        candidate.sampling = SamplingData::new(samples, maps)
            .map_err(|_| EditError::Invalid("invalid sampling edit"))?;
        Ok(())
    }
    pub fn resolve_map(
        &self,
        base: &ProjectDocument,
        map: SampleMapTarget,
    ) -> Result<SampleMapId, EditError> {
        match map {
            SampleMapTarget::Existing(id) => {
                if !base.data().sampling.maps().iter().any(|map| map.id() == id) {
                    return Err(EditError::Missing(EntityIdentity::of(id)));
                }
                Ok(id)
            }
            SampleMapTarget::CreatedBy(position) => self
                .maps
                .get(position.get())
                .copied()
                .flatten()
                .ok_or(EditError::Invalid(
                    "map dependency must name an earlier mapped sample import",
                )),
        }
    }
    pub fn bind(
        &self,
        candidate: &mut ProjectCandidate,
        base: &ProjectDocument,
        graph: GraphId,
        node: NodeId,
        map: SampleMapTarget,
        touched: &mut BTreeSet<EditedEntity>,
    ) -> Result<(), EditError> {
        let map = self.resolve_map(base, map)?;
        if !base
            .data()
            .dsp_graph_captures()
            .any(|g| g.graph().id == graph && g.graph().nodes.iter().any(|n| n.id == node))
        {
            return Err(EditError::Missing(EntityIdentity::of(node)));
        }
        let target = candidate
            .dsp_graphs_mut()
            .find(|g| g.id == graph)
            .and_then(|g| g.nodes.iter_mut().find(|n| n.id == node))
            .ok_or(EditError::Missing(EntityIdentity::of(node)))?;
        let NodeDefinition::Sampler(definition) = &mut target.definition else {
            return Err(EditError::ParameterKind);
        };
        definition.map = map;
        touched.insert(EditedEntity::Node(node));
        Ok(())
    }
}
