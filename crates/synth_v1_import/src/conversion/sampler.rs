//! Checked native resource maps for root instrument Sampler conversion.
//! Node/reference replay and report V5 are separate consumers of this stage.
mod nodes;
mod reference;
mod standalone;
pub use nodes::{
    SamplerHydrationRequest, SamplerNodeConversion, SamplerNodeTrace, SamplerReferenceEvent,
    SamplerReferenceOutcome, convert_sampler_node,
};
pub(crate) use nodes::{SamplerNodeScope, convert_mod_grid_sampler_node};
pub use reference::{SamplerReferenceInput, SamplerReferenceRoute};
pub use standalone::{
    StandaloneSamplerGraph, StandaloneSamplerNodeConversion, StandaloneSamplerNodeTrace,
    StandaloneSamplerProjection,
};

use super::{
    sample_library::{
        LibraryConversion, LibraryConversionError, LibrarySampleResolution, LibrarySourceMetadata,
        LibraryTrace, LibraryWaveBindings, SourceMetadataStatus,
    },
    source::SourceCapture,
};
use std::{collections::HashMap, sync::Arc};
use synth_core::{MidiNote, SampleId as SourceSampleId};
use synth_project_v2::{
    assets::{AssetEncoding, CanonicalAssets},
    authoring::{AllocationBatch, AllocationBatchIdentity},
    identity::{ProjectNamespace, SampleId, SampleMapId},
    sampling::{
        KeyRange, SampleAsset, SampleFrame, SampleMap, SampleRegion, SampleZone,
        SampleZoneSettings, SamplingData, VelocityRange, ZoneFineTune, ZoneGain, ZoneSelection,
    },
};

macro_rules! count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
count!(SamplerMapCount);
count!(SamplerZoneCount);
#[derive(Debug, Clone, Copy)]
pub struct SamplerResourceLimits {
    pub maps: SamplerMapCount,
    pub zones: SamplerZoneCount,
}
#[derive(Debug, thiserror::Error)]
pub enum SamplerError {
    #[error(transparent)]
    Allocation(#[from] synth_project_v2::identity::AllocationError),
    #[error(transparent)]
    Parameters(#[from] super::parameter_object::ParameterObjectError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Capture(#[from] super::source::CaptureError),
    #[error("Sampler resource construction exceeds its trusted map/zone limit")]
    Budget,
    #[error("Sampler conversion received a modified or foreign library stage")]
    LibraryContext,
    #[error(transparent)]
    Library(#[from] LibraryConversionError),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct SamplerResource {
    map: SampleMapId,
    sample: Option<SampleId>,
    v1_root: Option<MidiNote>,
    native_root: Option<MidiNote>,
    metadata_repaired: bool,
}
impl SamplerResource {
    pub const fn map(self) -> SampleMapId {
        self.map
    }
    pub const fn sample(self) -> Option<SampleId> {
        self.sample
    }
    pub const fn v1_root(self) -> Option<MidiNote> {
        self.v1_root
    }
    pub const fn native_root(self) -> Option<MidiNote> {
        self.native_root
    }
    pub const fn metadata_repaired(self) -> bool {
        self.metadata_repaired
    }
    pub fn root_changed(self) -> bool {
        self.v1_root != self.native_root
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamplerResourceResolution {
    Retained(SamplerResource),
    Omitted,
    Undeclared,
}
/// Exact source/native resource context; cloneable reads grant no publication or
/// allocation authority and hold no PCM/original asset leases.
#[derive(Debug)]
#[must_use]
pub struct SamplerMapBindings {
    batch: AllocationBatchIdentity,
    capture: Arc<SourceCapture>,
    namespace: ProjectNamespace,
    catalogue: String,
    library: LibraryWaveBindings,
    metadata: LibrarySourceMetadata,
    rows: HashMap<SourceSampleId, SamplerResource>,
    expected_samples: Vec<SampleAsset>,
    expected_maps: Vec<SampleMap>,
}
impl SamplerMapBindings {
    pub(crate) fn verify_projected_map(
        &self,
        data: &SamplingData,
        map: SampleMapId,
    ) -> Result<(), SamplerError> {
        let expected = self
            .expected_maps
            .iter()
            .find(|entry| entry.id() == map)
            .ok_or(SamplerError::LibraryContext)?;
        if data.maps().iter().find(|entry| entry.id() == map) != Some(expected) {
            return Err(SamplerError::LibraryContext);
        }
        for zone in expected.zones() {
            let sample = self
                .expected_samples
                .iter()
                .find(|sample| sample.id() == zone.sample())
                .ok_or(SamplerError::LibraryContext)?;
            if data
                .samples()
                .iter()
                .find(|entry| entry.id() == sample.id())
                != Some(sample)
            {
                return Err(SamplerError::LibraryContext);
            }
        }
        Ok(())
    }
    pub(crate) fn binds_allocation(&self, allocation: &AllocationBatch) -> bool {
        self.batch.matches(allocation)
    }
    pub fn capture(&self) -> &Arc<SourceCapture> {
        &self.capture
    }
    pub const fn namespace(&self) -> ProjectNamespace {
        self.namespace
    }
    pub fn catalogue(&self) -> &str {
        &self.catalogue
    }
    pub fn source_metadata(&self) -> &LibrarySourceMetadata {
        &self.metadata
    }
    pub fn resolve(
        &self,
        capture: &Arc<SourceCapture>,
        source: SourceSampleId,
    ) -> Result<SamplerResourceResolution, SamplerError> {
        if !Arc::ptr_eq(capture, &self.capture) {
            return Err(SamplerError::LibraryContext);
        }
        if let Some(resource) = self.rows.get(&source) {
            return Ok(SamplerResourceResolution::Retained(*resource));
        }
        Ok(match self.library.resolve(capture, source)? {
            LibrarySampleResolution::Omitted => SamplerResourceResolution::Omitted,
            LibrarySampleResolution::Undeclared => SamplerResourceResolution::Undeclared,
            LibrarySampleResolution::Retained(_) => return Err(SamplerError::LibraryContext),
        })
    }
    /// Verify the complete bound values by stable identity after parent canonicalization.
    /// Other parent-owned samples/maps may coexist; none can replace this scope.
    pub fn verify_sampling(&self, data: &SamplingData) -> Result<(), SamplerError> {
        for expected in &self.expected_samples {
            let actual = data
                .samples()
                .binary_search_by_key(&expected.id(), SampleAsset::id)
                .ok()
                .and_then(|index| data.samples().get(index));
            if actual != Some(expected) {
                return Err(SamplerError::LibraryContext);
            }
        }
        for expected in &self.expected_maps {
            let actual = data
                .maps()
                .binary_search_by_key(&expected.id(), SampleMap::id)
                .ok()
                .and_then(|index| data.maps().get(index));
            if actual != Some(expected) {
                return Err(SamplerError::LibraryContext);
            }
        }
        Ok(())
    }
}
#[derive(Debug)]
#[must_use]
pub struct SamplerLibrary {
    pub sampling: SamplingData,
    pub assets: CanonicalAssets,
    pub library_trace: LibraryTrace,
    pub bindings: Arc<SamplerMapBindings>,
    pub allocation: AllocationBatch,
}
/// Build the complete derived map scope, including its unassigned constructor map.
/// The parent calls this only for a Sampler scope. Maps remain owned even if a
/// later node is omitted or a reference write is superseded.
pub fn prepare_sampler_resources(
    library: LibraryConversion,
    limits: SamplerResourceLimits,
) -> Result<SamplerLibrary, SamplerError> {
    if !library.trace.verifies_samples(&library.sampling) || !library.sampling.maps().is_empty() {
        return Err(SamplerError::LibraryContext);
    }
    let mut pairs = library.bindings.retained_pairs().collect::<Vec<_>>();
    pairs.sort_by_key(|(source, _)| source.as_u64());
    let map_count = pairs
        .len()
        .checked_add(1)
        .ok_or(LibraryConversionError::Overflow)?;
    if map_count > limits.maps.get() || pairs.len() > limits.zones.get() {
        return Err(SamplerError::Budget);
    }
    let capture = library.bindings.capture().clone();
    if !library.trace.belongs_to(&capture) {
        return Err(SamplerError::LibraryContext);
    }
    let _source_default = library
        .source_metadata
        .root_key(&capture, SourceSampleId::new(0))?;
    for sample in library.sampling.samples() {
        for (id, encoding) in sample.asset_references() {
            let _verified = library
                .assets
                .get(id, encoding)
                .map_err(LibraryConversionError::from)?;
        }
    }
    let namespace = library.trace.namespace();
    let catalogue = library.trace.catalogue().to_owned();
    let mut allocation = library.allocation;
    let empty = SampleMap::new(
        allocation
            .allocate()
            .map_err(LibraryConversionError::from)?,
        "Unassigned imported sample".into(),
        ZoneSelection::FirstMatch,
        Vec::new(),
    )
    .map_err(LibraryConversionError::from)?;
    let mut rows = HashMap::new();
    rows.insert(
        SourceSampleId::new(0),
        SamplerResource {
            map: empty.id(),
            sample: None,
            v1_root: None,
            native_root: None,
            metadata_repaired: false,
        },
    );
    let mut maps = vec![empty];
    for (source, id) in pairs {
        let sample = library
            .sampling
            .samples()
            .binary_search_by_key(&id, SampleAsset::id)
            .ok()
            .and_then(|index| library.sampling.samples().get(index))
            .ok_or(SamplerError::LibraryContext)?;
        let frames = library
            .assets
            .get(sample.pcm(), AssetEncoding::PcmF32LeV1)
            .map_err(LibraryConversionError::from)?
            .pcm_shape()
            .ok_or(SamplerError::LibraryContext)?
            .frames();
        let native_root = sample
            .defaults()
            .root_key()
            .unwrap_or(synth_core_v2::MidiNote::C4);
        let settings = SampleZoneSettings::new(
            KeyRange::FULL,
            VelocityRange::FULL,
            native_root,
            ZoneFineTune::try_from(synth_core_v2::Cents::ZERO)
                .map_err(LibraryConversionError::from)?,
            SampleRegion::new(SampleFrame::new(0), SampleFrame::new(frames.as_u64()))
                .map_err(LibraryConversionError::from)?,
            None,
            ZoneGain::try_from(synth_core_v2::Gain::UNITY).map_err(LibraryConversionError::from)?,
        )
        .map_err(LibraryConversionError::from)?;
        let map_id = allocation
            .allocate()
            .map_err(LibraryConversionError::from)?;
        let zone_id = allocation
            .allocate()
            .map_err(LibraryConversionError::from)?;
        let map = SampleMap::new(
            map_id,
            sample.name().into(),
            ZoneSelection::FirstMatch,
            vec![SampleZone::new(zone_id, id, settings)],
        )
        .map_err(LibraryConversionError::from)?;
        let v1_root = library.source_metadata.root_key(&capture, source)?;
        rows.insert(
            source,
            SamplerResource {
                map: map_id,
                sample: Some(id),
                v1_root: Some(v1_root),
                native_root: Some(MidiNote::new(native_root.as_u8())),
                metadata_repaired: library.source_metadata.status()
                    == SourceMetadataStatus::Rejected,
            },
        );
        maps.push(map);
    }
    let samples = library.sampling.samples().to_vec();
    let bindings = Arc::new(SamplerMapBindings {
        batch: allocation.identity(),
        capture,
        namespace,
        catalogue,
        library: library.bindings,
        metadata: library.source_metadata,
        rows,
        expected_samples: samples.clone(),
        expected_maps: maps.clone(),
    });
    let sampling = SamplingData::new(samples, maps).map_err(LibraryConversionError::from)?;
    bindings.verify_sampling(&sampling)?;
    Ok(SamplerLibrary {
        sampling,
        assets: library.assets,
        library_trace: library.trace,
        bindings,
        allocation,
    })
}
