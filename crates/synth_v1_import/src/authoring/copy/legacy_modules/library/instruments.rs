//! Captured V1 instrument headers and centrally allocated private owned shells.
mod groups;
mod headers;
pub mod mixer;
mod source;
use super::super::{
    connections::{LegacyConnectionLimits, SavedLegacyConnections},
    effects::{EmbeddedSettingsLimits, SavedEmbeddedPatchSettings},
};
use super::{
    batch::{
        LegacyGraphInput, LegacyGraphReport, LegacyGraphSetError, LegacyGraphSetLimits,
        LegacyGraphTopologyInput, LegacyLibraryGraphSetPlan, PreparedLegacyGraphSet,
    },
    *,
};
use crate::authoring::{
    saved_metadata::{SavedMetadataLimits, SavedPatchMetadata},
    saved_modules::SavedModuleLimits,
};
pub(crate) use groups::SourceGroupId;
pub use source::{SavedLegacyInstrument, SavedLegacyInstruments};
use std::cmp::Ordering;
use synth_core::InstrumentId as LegacyId;
use synth_project_v2::{
    document::{
        ChannelMix, ChannelStrip, InstrumentInstance, PatchDefinition, PerformanceSettings,
    },
    editor::GraphLayout,
    graph::GraphDefinition,
    identity::{ChannelId, InstrumentId, PatchId},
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
quantity!(LegacyInstrumentBytes);
quantity!(LegacyInstrumentCount);
quantity!(LegacyInstrumentIndex);
#[derive(Debug, Clone, Copy)]
pub struct LegacyInstrumentSourceLimits {
    pub bytes: LegacyInstrumentBytes,
    pub entries: LegacyInstrumentCount,
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyInstrumentImportLimits {
    pub metadata: SavedMetadataLimits,
    pub settings: EmbeddedSettingsLimits,
    pub modules: SavedModuleLimits,
    pub connections: LegacyConnectionLimits,
    pub library: LegacyLibraryLimits,
    pub graphs: LegacyGraphSetLimits,
}
#[derive(Debug, Error)]
pub enum LegacyInstrumentError {
    #[error("instrument source requires {required:?} bytes, capacity {limit:?}")]
    Bytes {
        required: LegacyInstrumentBytes,
        limit: LegacyInstrumentBytes,
    },
    #[error("instrument source requires {required:?} entries, capacity {limit:?}")]
    Count {
        required: LegacyInstrumentCount,
        limit: LegacyInstrumentCount,
    },
    #[error("instrument source at {index:?}: {source}")]
    Json {
        index: Option<LegacyInstrumentIndex>,
        #[source]
        source: serde_json::Error,
    },
    #[error("duplicate legacy instrument {0}")]
    Duplicate(LegacyId),
    #[error("legacy instrument {instrument}: {field}: {reason}")]
    Field {
        instrument: LegacyId,
        field: String,
        reason: String,
    },
    #[error("requested focus source {0} is absent")]
    Focus(LegacyId),
    #[error("graph {graph}: {reason}")]
    Graph {
        graph: GraphId,
        reason: &'static str,
    },
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Graphs(#[from] LegacyGraphSetError),
    #[error(transparent)]
    Library(#[from] LegacyLibraryGraphError),
}
type Result<T> = std::result::Result<T, LegacyInstrumentError>;
fn field(instrument: LegacyId, key: &str, reason: impl Into<String>) -> LegacyInstrumentError {
    LegacyInstrumentError::Field {
        instrument,
        field: key.to_owned(),
        reason: reason.into(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
struct OrderedInstrument(LegacyId);
impl Ord for OrderedInstrument {
    fn cmp(&self, other: &Self) -> Ordering {
        self.0.as_u64().cmp(&other.0.as_u64())
    }
}
impl PartialOrd for OrderedInstrument {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyInstrumentFocus {
    KeepDestination,
    Unfocused,
    Source(LegacyId),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyInstrumentFieldDisposition {
    /// V1 retained the numeric setting without applying it to filter cutoff.
    NativeFilterVelocityResponse,
    Retained,
    Defaulted,
    InterpretedV1,
    RemovedSession,
    RemappedIdentity,
    NativeDefault,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyInstrumentFieldResolution {
    key: &'static str,
    raw: Option<String>,
    projected: String,
    disposition: LegacyInstrumentFieldDisposition,
}
impl LegacyInstrumentFieldResolution {
    pub const fn key(&self) -> &'static str {
        self.key
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub fn projected(&self) -> &str {
        &self.projected
    }
    pub const fn disposition(&self) -> LegacyInstrumentFieldDisposition {
        self.disposition
    }
    pub const fn removal_authority(&self) -> Option<&'static str> {
        if matches!(
            self.disposition,
            LegacyInstrumentFieldDisposition::RemovedSession
        ) {
            Some("ADR-0013")
        } else {
            None
        }
    }
}
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct LegacyInstrumentBinding {
    source: LegacyId,
    instance: InstrumentId,
    patch: PatchId,
    channel: ChannelId,
    voice: GraphId,
    effects: GraphId,
}
impl LegacyInstrumentBinding {
    pub const fn source(self) -> LegacyId {
        self.source
    }
    pub const fn instance(self) -> InstrumentId {
        self.instance
    }
    pub const fn patch(self) -> PatchId {
        self.patch
    }
    pub const fn channel(self) -> ChannelId {
        self.channel
    }
    pub const fn voice(self) -> GraphId {
        self.voice
    }
    pub const fn effects(self) -> GraphId {
        self.effects
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyInstrumentReport {
    binding: LegacyInstrumentBinding,
    index: LegacyInstrumentIndex,
    fields: Vec<LegacyInstrumentFieldResolution>,
    metadata: SavedPatchMetadata,
    settings: SavedEmbeddedPatchSettings,
    groups: Vec<groups::SourceGroup>,
}
impl LegacyInstrumentReport {
    pub const fn binding(&self) -> LegacyInstrumentBinding {
        self.binding
    }
    pub const fn source_index(&self) -> LegacyInstrumentIndex {
        self.index
    }
    pub fn fields(&self) -> &[LegacyInstrumentFieldResolution] {
        &self.fields
    }
    pub fn metadata(&self) -> &SavedPatchMetadata {
        &self.metadata
    }
    pub fn settings(&self) -> &SavedEmbeddedPatchSettings {
        &self.settings
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyInstrumentImportReport {
    source: SavedLegacyInstruments,
    instruments: Vec<LegacyInstrumentReport>,
}
impl LegacyInstrumentImportReport {
    pub fn source(&self) -> &SavedLegacyInstruments {
        &self.source
    }
    pub fn instruments(&self) -> &[LegacyInstrumentReport] {
        &self.instruments
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyInstrumentImportPlan {
    graphs: LegacyLibraryGraphSetPlan,
    report: Arc<LegacyInstrumentImportReport>,
    limits: LegacyInstrumentImportLimits,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyInstrumentGraphContext {
    pub graph: GraphId,
    pub contexts: Vec<SavedNativeModuleContext>,
    pub effective: Vec<SavedNativeModuleEffective>,
    pub layout: GraphLayout,
}
struct StagedInstruments {
    candidate: ProjectCandidate,
    sources: Vec<SavedNativeModules>,
    report: Arc<LegacyInstrumentImportReport>,
}
fn stage_instruments(
    destination: &ProjectSnapshot,
    source: SavedLegacyInstruments,
    focus: LegacyInstrumentFocus,
    limits: LegacyInstrumentImportLimits,
) -> Result<StagedInstruments> {
    let mut candidate = destination.document().candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let sorted: BTreeMap<_, _> = source
        .entries()
        .iter()
        .map(|entry| (OrderedInstrument(entry.source()), entry))
        .collect();
    let mut reports = Vec::new();
    let mut sources = Vec::new();
    for (OrderedInstrument(legacy), entry) in sorted {
        let binding = LegacyInstrumentBinding {
            source: legacy,
            instance: batch.allocate()?,
            patch: batch.allocate()?,
            channel: batch.allocate()?,
            voice: batch.allocate()?,
            effects: batch.allocate()?,
        };
        let (instrument, report) = headers::prepare(entry, binding, limits)?;
        let all = SavedNativeModules::parse(
            binding.voice,
            entry.patch("modules").unwrap_or("[]"),
            limits.modules,
        )
        .map_err(|e| field(legacy, "patch.modules", e.to_string()))?;
        for (key, kind) in all
            .declarations()
            .map_err(|e| field(legacy, "patch.modules", e.to_string()))?
        {
            if !kind.is_voice_module() && !kind.is_effect() {
                return Err(field(
                    legacy,
                    "patch.modules",
                    format!("{} requires explicit scope conversion", key.as_str()),
                ));
            }
        }
        sources.push(
            all.filtered(binding.voice, |kind| kind.is_voice_module())
                .map_err(|e| field(legacy, "patch.modules", e.to_string()))?,
        );
        sources.push(
            all.filtered(binding.effects, |kind| !kind.is_voice_module())
                .map_err(|e| field(legacy, "patch.modules", e.to_string()))?,
        );
        candidate.instruments.push(instrument);
        reports.push(report);
    }
    match focus {
        LegacyInstrumentFocus::KeepDestination => {}
        LegacyInstrumentFocus::Unfocused => candidate.editor.focused_instrument = None,
        LegacyInstrumentFocus::Source(id) => {
            candidate.editor.focused_instrument = Some(
                reports
                    .iter()
                    .find(|r| r.binding.source == id)
                    .ok_or(LegacyInstrumentError::Focus(id))?
                    .binding
                    .instance,
            )
        }
    }
    candidate.allocation = batch.candidate_snapshot(&authority)?;
    Ok(StagedInstruments {
        candidate,
        sources,
        report: Arc::new(LegacyInstrumentImportReport {
            source,
            instruments: reports,
        }),
    })
}
pub trait LegacyInstrumentsPlanExt {
    fn plan_legacy_instrument_import(
        &self,
        source: SavedLegacyInstruments,
        focus: LegacyInstrumentFocus,
        metadata: LegacyBundleMetadata,
        waves: Vec<LegacyWaveCapture>,
        limits: LegacyInstrumentImportLimits,
    ) -> Result<LegacyInstrumentImportPlan>;
}
impl LegacyInstrumentsPlanExt for DocumentRevisionOwner {
    fn plan_legacy_instrument_import(
        &self,
        source: SavedLegacyInstruments,
        focus: LegacyInstrumentFocus,
        metadata: LegacyBundleMetadata,
        waves: Vec<LegacyWaveCapture>,
        limits: LegacyInstrumentImportLimits,
    ) -> Result<LegacyInstrumentImportPlan> {
        let destination = self.snapshot();
        let StagedInstruments {
            candidate,
            sources,
            report,
        } = stage_instruments(&destination, source, focus, limits)?;
        let library =
            stage_library_in_candidate(destination, candidate, metadata, waves, limits.library)?;
        let graphs = LegacyLibraryGraphSetPlan::capture_staged(library, sources, limits.graphs)?;
        Ok(LegacyInstrumentImportPlan {
            graphs,
            report,
            limits,
        })
    }
}
fn unique_contexts(
    contexts: Vec<LegacyInstrumentGraphContext>,
) -> Result<BTreeMap<GraphId, LegacyInstrumentGraphContext>> {
    let mut inputs = BTreeMap::new();
    for input in contexts {
        let graph = input.graph;
        if inputs.insert(graph, input).is_some() {
            return Err(LegacyInstrumentError::Graph {
                graph,
                reason: "duplicate graph context",
            });
        }
    }
    Ok(inputs)
}
impl LegacyInstrumentImportPlan {
    fn capture_instrument_inputs(
        &self,
        inputs: &mut BTreeMap<GraphId, LegacyInstrumentGraphContext>,
    ) -> Result<Vec<LegacyGraphInput>> {
        let mut captured = Vec::new();
        for report in &self.report.instruments {
            let b = report.binding;
            let source = self
                .report
                .source
                .entries()
                .get(report.index.get())
                .ok_or_else(|| field(b.source, "source", "source ledger index is absent"))?;
            for (graph, voice) in [(b.voice, true), (b.effects, false)] {
                let ctx = inputs
                    .remove(&graph)
                    .ok_or_else(|| field(b.source, "graphs", format!("missing graph {graph}")))?;
                let topology = if voice {
                    LegacyGraphTopologyInput::Voice(
                        SavedLegacyConnections::parse(
                            graph,
                            source.patch("connections").unwrap_or("[]"),
                            self.limits.connections,
                        )
                        .map_err(|e| field(b.source, "patch.connections", e.to_string()))?,
                    )
                } else {
                    LegacyGraphTopologyInput::Effects(report.settings.requested_order().to_vec())
                };
                captured.push(LegacyGraphInput {
                    graph,
                    contexts: ctx.contexts,
                    effective: ctx.effective,
                    layout: ctx.layout,
                    topology,
                });
            }
        }
        Ok(captured)
    }

    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.graphs.graphs()
    }
    pub fn report(&self) -> &LegacyInstrumentImportReport {
        &self.report
    }
    pub fn bindings(&self) -> impl ExactSizeIterator<Item = LegacyInstrumentBinding> + '_ {
        self.report.instruments.iter().map(|r| r.binding)
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> Result<PreparedLegacyInstrumentImport> {
        self.graphs.check_destination(owner)?;
        let group_ports = groups::GroupPorts::capture(&contexts);
        let mut inputs = unique_contexts(contexts)?;
        let captured = self.capture_instrument_inputs(&mut inputs)?;
        if let Some(graph) = inputs.keys().next() {
            return Err(LegacyInstrumentError::Graph {
                graph: *graph,
                reason: "extra graph context",
            });
        }
        let graphs = self.graphs.prepare_finalized(
            owner,
            captured,
            &std::collections::BTreeSet::new(),
            |candidate| self.append_groups(candidate, &group_ports),
        )?;
        Ok(PreparedLegacyInstrumentImport {
            graphs,
            report: Arc::clone(&self.report),
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyInstrumentImport {
    graphs: PreparedLegacyGraphSet,
    report: Arc<LegacyInstrumentImportReport>,
}
impl PreparedLegacyInstrumentImport {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        self.graphs.snapshot()
    }
    pub fn report(&self) -> &LegacyInstrumentImportReport {
        &self.report
    }
    pub fn graph_set(&self) -> &PreparedLegacyGraphSet {
        &self.graphs
    }
    #[must_use = "commit one checked preparation and retain all header/library/graph reports"]
    pub fn into_parts(
        self,
    ) -> (
        PreparedDocumentSnapshot,
        Arc<LegacyInstrumentImportReport>,
        Arc<LegacyLibraryReport>,
        Vec<LegacyGraphReport>,
    ) {
        let (snapshot, library, graphs) = self.graphs.into_parts();
        (snapshot, self.report, library, graphs)
    }
}
