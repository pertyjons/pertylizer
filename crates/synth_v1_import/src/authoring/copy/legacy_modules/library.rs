//! One private library/node/edge allocation continuation and one canonical preparation.
pub mod batch;
pub mod instruments;
use super::{
    LegacyModuleIdentityError, LegacyModuleIdentityPlan,
    bound::LegacyBoundModuleError,
    connections::{PreparedLegacyVoiceTopology, SavedLegacyConnections},
};
use crate::authoring::{
    copy::legacy_sampler::{LegacySamplerBindingCount, LegacySamplerMapBinding},
    legacy_sample_assets::{
        LegacyBundleMetadata, LegacyMetadataIndex, LegacyMetadataResolution,
        LegacySampleAssetError, LegacyWaveCapture, LegacyWaveKey,
    },
    saved_modules::{SavedNativeModuleContext, SavedNativeModuleEffective, SavedNativeModules},
};
use std::{collections::BTreeMap, sync::Arc};
use synth_core::SampleId;
use synth_project_v2::{
    assets::{AssetError, AssetId, CanonicalAssets, PcmShape},
    authoring::{
        AllocationAuthority,
        revision::{
            DocumentRevisionOwner, PreparedDocumentSnapshot, ProjectSnapshot, RevisionError,
        },
    },
    document::ProjectCandidate,
    editor::GraphLayout,
    graph::GraphDefinition,
    identity::{AllocationError, AllocationState, EditorLayoutId, GraphId},
    sampling::{
        KeyRange, SampleFrame, SampleMap, SampleRegion, SampleZone, SampleZoneSettings,
        SamplingData, SamplingError, VelocityRange, ZoneFineTune, ZoneGain, ZoneSelection,
    },
};
use thiserror::Error;
macro_rules! quantity {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
quantity!(LegacyLibraryEntries);
quantity!(LegacyLibraryBytes);
quantity!(LegacyLibraryEntryIndex);
#[derive(Debug, Clone, Copy)]
pub struct LegacyLibraryLimits {
    pub entries: LegacyLibraryEntries,
    pub bytes: LegacyLibraryBytes,
}
#[derive(Debug, Error)]
pub enum LegacyLibraryGraphError {
    #[error("library requires {required:?} entries, capacity {limit:?}")]
    Entries {
        required: LegacyLibraryEntries,
        limit: LegacyLibraryEntries,
    },
    #[error("library requires {required:?} source/PCM bytes, capacity {limit:?}")]
    Bytes {
        required: LegacyLibraryBytes,
        limit: LegacyLibraryBytes,
    },
    #[error("library payload arithmetic is unrepresentable")]
    Overflow,
    #[error("destination graph {0} must be empty before import")]
    NonemptyGraph(GraphId),
    #[error("layout scaffold must have no nodes or groups")]
    NonemptyLayout,
    #[error("layout {layout} must target imported graph {graph}")]
    LayoutScope {
        layout: EditorLayoutId,
        graph: GraphId,
    },
    #[error(transparent)]
    Identity(#[from] LegacyModuleIdentityError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Sample(#[from] LegacySampleAssetError),
    #[error(transparent)]
    Sampling(#[from] SamplingError),
    #[error(transparent)]
    Asset(#[from] AssetError),
    #[error(transparent)]
    Modules(#[from] LegacyBoundModuleError),
    #[error("canonical library/graph preparation: {0}")]
    Revision(#[source] Box<RevisionError>),
}
type Result<T> = std::result::Result<T, LegacyLibraryGraphError>;
// Ordering adapter retains the existing legacy domain type without changing its public API.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
struct OrderedSource(SampleId);
impl Ord for OrderedSource {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0.as_u64().cmp(&other.0.as_u64())
    }
}
impl PartialOrd for OrderedSource {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[derive(Debug)]
#[must_use]
pub struct LegacyLibraryEntry {
    index: LegacyLibraryEntryIndex,
    key: LegacyWaveKey,
    shape: PcmShape,
    original: AssetId,
    pcm: AssetId,
    selected: bool,
}
impl LegacyLibraryEntry {
    pub const fn index(&self) -> LegacyLibraryEntryIndex {
        self.index
    }
    pub fn key(&self) -> &LegacyWaveKey {
        &self.key
    }
    pub const fn shape(&self) -> PcmShape {
        self.shape
    }
    pub const fn original(&self) -> AssetId {
        self.original
    }
    pub const fn pcm(&self) -> AssetId {
        self.pcm
    }
    pub const fn selected(&self) -> bool {
        self.selected
    }
}
/// Named V1 playback projection; SampleAsset defaults retain independent authored intent.
#[derive(Debug)]
#[must_use]
pub struct LegacyLibrarySampleResolution {
    source: SampleId,
    entry: LegacyLibraryEntryIndex,
    metadata: LegacyMetadataResolution,
    root_defaulted: bool,
}
impl LegacyLibrarySampleResolution {
    pub const fn source(&self) -> SampleId {
        self.source
    }
    pub const fn entry(&self) -> LegacyLibraryEntryIndex {
        self.entry
    }
    pub fn metadata(&self) -> &LegacyMetadataResolution {
        &self.metadata
    }
    pub const fn root_defaulted(&self) -> bool {
        self.root_defaulted
    }
    /// V1 hydration passes neither crop nor loop to the sampler.
    pub const fn uses_full_frames_without_loop(&self) -> bool {
        true
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyLibraryReport {
    entries: Vec<LegacyLibraryEntry>,
    metadata: LegacyBundleMetadata,
    unmatched_metadata: Vec<LegacyMetadataIndex>,
    samples: Vec<LegacyLibrarySampleResolution>,
}
impl LegacyLibraryReport {
    pub fn entries(&self) -> &[LegacyLibraryEntry] {
        &self.entries
    }
    pub fn metadata(&self) -> &LegacyBundleMetadata {
        &self.metadata
    }
    pub fn unmatched_metadata(&self) -> &[LegacyMetadataIndex] {
        &self.unmatched_metadata
    }
    pub fn samples(&self) -> &[LegacyLibrarySampleResolution] {
        &self.samples
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyLibraryGraphPlan {
    modules: LegacyModuleIdentityPlan,
    sampling: SamplingData,
    assets: CanonicalAssets,
    bindings: Vec<LegacySamplerMapBinding>,
    report: Arc<LegacyLibraryReport>,
}
pub trait LegacyLibraryPlanExt {
    /// Source order is archive evidence; fresh canonical identities use sorted typed source IDs.
    fn plan_legacy_library_graph(
        &self,
        source: SavedNativeModules,
        metadata: LegacyBundleMetadata,
        waves: Vec<LegacyWaveCapture>,
        limits: LegacyLibraryLimits,
    ) -> Result<LegacyLibraryGraphPlan>;
}
impl LegacyLibraryPlanExt for DocumentRevisionOwner {
    fn plan_legacy_library_graph(
        &self,
        source: SavedNativeModules,
        metadata: LegacyBundleMetadata,
        waves: Vec<LegacyWaveCapture>,
        limits: LegacyLibraryLimits,
    ) -> Result<LegacyLibraryGraphPlan> {
        let destination = self.snapshot();
        let graph = destination
            .document()
            .data()
            .dsp_graph_captures()
            .find(|c| c.graph().id == source.graph())
            .ok_or(LegacyModuleIdentityError::DestinationGraph {
                graph: source.graph(),
            })?
            .graph();
        if !graph.nodes.is_empty() || !graph.edges.is_empty() || graph.output.is_some() {
            return Err(LegacyLibraryGraphError::NonemptyGraph(graph.id));
        }
        let stage = stage_library(destination, metadata, waves, limits)?;
        let modules = LegacyModuleIdentityPlan::capture(
            stage.destination.clone(),
            source,
            stage.allocation.clone(),
        )?;
        Ok(LegacyLibraryGraphPlan {
            modules,
            sampling: stage.sampling,
            assets: stage.assets,
            bindings: stage.bindings,
            report: stage.report,
        })
    }
}
#[derive(Debug)]
#[must_use]
struct StagedLibrary {
    destination: ProjectSnapshot,
    candidate: ProjectCandidate,
    allocation: AllocationState,
    sampling: SamplingData,
    assets: CanonicalAssets,
    bindings: Vec<LegacySamplerMapBinding>,
    report: Arc<LegacyLibraryReport>,
}
fn stage_library(
    destination: ProjectSnapshot,
    metadata: LegacyBundleMetadata,
    waves: Vec<LegacyWaveCapture>,
    limits: LegacyLibraryLimits,
) -> Result<StagedLibrary> {
    let candidate = destination.document().candidate();
    stage_library_in_candidate(destination, candidate, metadata, waves, limits)
}
fn stage_library_in_candidate(
    destination: ProjectSnapshot,
    candidate: ProjectCandidate,
    metadata: LegacyBundleMetadata,
    waves: Vec<LegacyWaveCapture>,
    limits: LegacyLibraryLimits,
) -> Result<StagedLibrary> {
    let required = LegacyLibraryEntries::new(waves.len());
    if required > limits.entries {
        return Err(LegacyLibraryGraphError::Entries {
            required,
            limit: limits.entries,
        });
    }
    let bytes = waves.iter().try_fold(0_usize, |total, wave| {
        total
            .checked_add(wave.original().bytes().len())
            .and_then(|n| n.checked_add(wave.pcm().bytes().len()))
            .ok_or(LegacyLibraryGraphError::Overflow)
    })?;
    let required = LegacyLibraryBytes::new(bytes);
    if required > limits.bytes {
        return Err(LegacyLibraryGraphError::Bytes {
            required,
            limit: limits.bytes,
        });
    }
    let mut entries = Vec::new();
    let mut selected = BTreeMap::new();
    for (index, wave) in waves.into_iter().enumerate() {
        let index = LegacyLibraryEntryIndex::new(index);
        entries.push(LegacyLibraryEntry {
            index,
            key: wave.key().clone(),
            shape: wave.shape(),
            original: wave.original().id(),
            pcm: wave.pcm().id(),
            selected: false,
        });
        // Replacement is the declared V1 alias law; every displaced entry remains in the ledger.
        let _shadowed = selected.insert(OrderedSource(wave.key().source()), (index, wave));
    }
    for (index, _) in selected.values() {
        entries
            .get_mut(index.get())
            .ok_or(LegacyLibraryGraphError::Overflow)?
            .selected = true;
    }
    let unmatched_metadata = metadata
        .entries()
        .iter()
        .filter(|entry| !selected.contains_key(&OrderedSource(entry.source())))
        .map(|entry| entry.index())
        .collect();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let mut samples = candidate.sampling.samples().to_vec();
    let mut maps = candidate.sampling.maps().to_vec();
    let empty = SampleMap::new(
        batch.allocate()?,
        "Unassigned legacy sample".into(),
        ZoneSelection::FirstMatch,
        Vec::new(),
    )?;
    let mut bindings = vec![LegacySamplerMapBinding {
        source: SampleId::new(0),
        sample: None,
        map: empty.id(),
    }];
    maps.push(empty);
    let mut assets = destination.assets().clone();
    let mut resolutions = Vec::new();
    for (OrderedSource(source), (entry, wave)) in selected {
        let frames = wave.shape().frames();
        let draft = metadata.prepare_sample(wave, batch.allocate()?)?;
        let (sample, captured) = draft.admit()?.into_parts();
        let root_defaulted = sample.defaults().root_key().is_none();
        let settings = SampleZoneSettings::new(
            KeyRange::FULL,
            VelocityRange::FULL,
            sample
                .defaults()
                .root_key()
                .unwrap_or(synth_core_v2::MidiNote::C4),
            ZoneFineTune::try_from(synth_core_v2::Cents::ZERO)?,
            SampleRegion::new(SampleFrame::new(0), SampleFrame::new(frames.as_u64()))?,
            None,
            ZoneGain::try_from(synth_core_v2::Gain::UNITY)?,
        )?;
        let map = SampleMap::new(
            batch.allocate()?,
            sample.name().to_owned(),
            ZoneSelection::FirstMatch,
            vec![SampleZone::new(batch.allocate()?, sample.id(), settings)],
        )?;
        bindings.push(LegacySamplerMapBinding {
            source,
            sample: Some(sample.id()),
            map: map.id(),
        });
        // Recover selected/defaulted raw resolution from the same immutable metadata source.
        // The decoder/sample pair cannot be substituted: both assets come from admission above.
        let metadata_resolution = metadata.resolution(source);
        resolutions.push(LegacyLibrarySampleResolution {
            source,
            entry,
            metadata: metadata_resolution,
            root_defaulted,
        });
        for asset in captured {
            let _admitted = assets.insert(asset)?;
        }
        samples.push(sample);
        maps.push(map);
    }
    let sampling = SamplingData::new(samples, maps)?;
    let allocation = batch.candidate_snapshot(&authority)?;
    sampling.validate(&allocation, &assets)?;
    Ok(StagedLibrary {
        destination,
        candidate,
        allocation,
        sampling,
        assets,
        bindings,
        report: Arc::new(LegacyLibraryReport {
            entries,
            metadata,
            unmatched_metadata,
            samples: resolutions,
        }),
    })
}

impl LegacyLibraryGraphPlan {
    pub fn module_plan(&self) -> &LegacyModuleIdentityPlan {
        &self.modules
    }
    pub fn bindings(&self) -> &[LegacySamplerMapBinding] {
        &self.bindings
    }
    pub fn report(&self) -> &LegacyLibraryReport {
        &self.report
    }
    pub fn sampling(&self) -> &SamplingData {
        &self.sampling
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        connections: &SavedLegacyConnections,
        contexts: &[SavedNativeModuleContext],
        effective: &[SavedNativeModuleEffective],
        mut layout: GraphLayout,
    ) -> Result<PreparedLegacyLibraryGraph> {
        self.modules.check_destination(owner)?;
        if !layout.nodes.is_empty() || !layout.groups.is_empty() {
            return Err(LegacyLibraryGraphError::NonemptyLayout);
        }
        if !layout.targets_graph(self.modules.graph()) {
            return Err(LegacyLibraryGraphError::LayoutScope {
                layout: layout.id,
                graph: self.modules.graph(),
            });
        }
        let draft = self.modules.prepare_bound_voice_graph_with_sampling(
            connections,
            contexts,
            &self.bindings,
            LegacySamplerBindingCount::new(self.bindings.len()),
            &self.sampling,
        )?;
        let admitted = draft.admit(effective)?;
        admitted.check_source(&self.modules)?;
        admitted.check_destination(owner)?;
        let (graph, positions, topology) = admitted.into_parts();
        let authority = AllocationAuthority::open(topology.candidate_allocation().clone());
        let mut batch = authority.begin();
        layout.id = batch.allocate()?;
        layout.nodes = positions;
        let captured = self.modules.destination();
        let mut candidate = captured.document().candidate();
        install(&mut candidate, graph, topology.processing_order())?;
        candidate.sampling = self.sampling.clone();
        candidate.editor.layouts.push(layout);
        candidate.allocation = batch.candidate_snapshot(&authority)?;
        let snapshot = owner
            .prepare(
                captured.revision().expected(),
                candidate,
                self.assets.clone(),
            )
            .map_err(|error| LegacyLibraryGraphError::Revision(Box::new(error)))?;
        Ok(PreparedLegacyLibraryGraph {
            snapshot,
            topology,
            report: Arc::clone(&self.report),
        })
    }
}
fn install(
    candidate: &mut ProjectCandidate,
    graph: GraphDefinition,
    order: &[synth_project_v2::identity::NodeId],
) -> Result<()> {
    for instrument in &mut candidate.instruments {
        if instrument.patch.graph.id == graph.id {
            instrument.patch.graph = graph;
            return Ok(());
        }
        if instrument.channel.inserts.id == graph.id {
            instrument.channel.inserts = graph;
            instrument.channel.insert_order = order.to_vec();
            return Ok(());
        }
    }
    for bus in &mut candidate.returns {
        if bus.effects.id == graph.id {
            bus.effects = graph;
            bus.effect_order = order.to_vec();
            return Ok(());
        }
    }
    if candidate.master.effects.id != graph.id {
        return Err(LegacyModuleIdentityError::DestinationGraph { graph: graph.id }.into());
    }
    candidate.master.effects = graph;
    candidate.master.effect_order = order.to_vec();
    Ok(())
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyLibraryGraph {
    snapshot: PreparedDocumentSnapshot,
    topology: PreparedLegacyVoiceTopology,
    report: Arc<LegacyLibraryReport>,
}
impl PreparedLegacyLibraryGraph {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        &self.snapshot
    }
    pub fn report(&self) -> &LegacyLibraryReport {
        &self.report
    }
    pub fn topology(&self) -> &PreparedLegacyVoiceTopology {
        &self.topology
    }
    #[must_use = "commit the checked preparation and retain its library/topology reports"]
    pub fn into_parts(
        self,
    ) -> (
        PreparedDocumentSnapshot,
        Arc<LegacyLibraryReport>,
        PreparedLegacyVoiceTopology,
    ) {
        (self.snapshot, self.report, self.topology)
    }
}
