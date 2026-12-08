//! Captured mixer fragments and explicit source-identity joins for one private import.
mod source;
use super::*;
use serde::{Deserialize, Serialize};
pub use source::SavedLegacyMixer;
use synth_project_v2::identity::{BusId, PlacementId, TrackId};

macro_rules! source_key {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
        #[must_use]
        pub struct $name(u16);
        impl $name {
            pub const fn new(value: u16) -> Self {
                Self(value)
            }
            pub const fn get(self) -> u16 {
                self.0
            }
        }
    };
}
source_key!(LegacyTrackKey);
source_key!(LegacyReturnKey);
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
quantity!(LegacyMixerBytes);
quantity!(LegacyTrackCount);
quantity!(LegacyReturnCount);
quantity!(LegacySendCount);
quantity!(LegacyReturnEffectCount);
quantity!(LegacyPlacementJoinCount);
quantity!(LegacyMixerEntryCount);
quantity!(LegacyMixerSourceIndex);
pub mod song;
#[derive(Debug, Clone, Copy)]
pub struct LegacyMixerSourceLimits {
    pub bytes: LegacyMixerBytes,
    pub tracks: LegacyTrackCount,
    pub returns: LegacyReturnCount,
    pub sends: LegacySendCount,
    pub return_effects: LegacyReturnEffectCount,
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyMixerImportLimits {
    pub instruments: LegacyInstrumentImportLimits,
    pub placements: LegacyPlacementJoinCount,
}
#[derive(Debug, Error)]
pub enum LegacyMixerError {
    #[error("mixer source requires {required:?} bytes, capacity {limit:?}")]
    Bytes {
        required: LegacyMixerBytes,
        limit: LegacyMixerBytes,
    },
    #[error("{field}: requires {required:?} entries, capacity {limit:?}")]
    Count {
        field: String,
        required: LegacyMixerEntryCount,
        limit: LegacyMixerEntryCount,
    },
    #[error("legacy mixer {field}: {reason}")]
    Field { field: String, reason: String },
    #[error(transparent)]
    Instruments(#[from] LegacyInstrumentError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Library(#[from] LegacyLibraryGraphError),
    #[error(transparent)]
    Graphs(#[from] LegacyGraphSetError),
}
type MixerResult<T> = std::result::Result<T, LegacyMixerError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyMixerError {
    LegacyMixerError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyMixerPlacementJoin {
    pub placement: PlacementId,
    pub track: LegacyTrackKey,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyTrackBinding {
    pub source: LegacyTrackKey,
    pub track: TrackId,
    pub instrument: InstrumentId,
    pub source_index: LegacyMixerSourceIndex,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyReturnBinding {
    pub source: LegacyReturnKey,
    pub bus: BusId,
    pub graph: GraphId,
    pub source_index: LegacyMixerSourceIndex,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyMixerFieldDisposition {
    Retained,
    Defaulted,
    InterpretedV1,
    RemappedIdentity,
    RemovedSession,
    RemovedSetting,
    RemovedConstant,
    NativeDefault,
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LegacyMixerFieldResolution {
    field: String,
    raw: Option<String>,
    projected: String,
    disposition: LegacyMixerFieldDisposition,
}
impl LegacyMixerFieldResolution {
    pub fn field(&self) -> &str {
        &self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub fn projected(&self) -> &str {
        &self.projected
    }
    pub const fn disposition(&self) -> LegacyMixerFieldDisposition {
        self.disposition
    }
    pub const fn removal_authority(&self) -> Option<&'static str> {
        match self.disposition {
            LegacyMixerFieldDisposition::RemovedSession
            | LegacyMixerFieldDisposition::RemovedSetting => Some("ADR-0013"),
            LegacyMixerFieldDisposition::RemovedConstant => Some("STATE-0039"),
            _ => None,
        }
    }
}

mod stage;
#[derive(Debug)]
#[must_use]
pub struct LegacyMixerImportRequest {
    pub instruments: SavedLegacyInstruments,
    pub focus: LegacyInstrumentFocus,
    pub mixer: SavedLegacyMixer,
    pub placements: Vec<LegacyMixerPlacementJoin>,
    pub metadata: LegacyBundleMetadata,
    pub waves: Vec<LegacyWaveCapture>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyMixerPlacementResolution {
    pub placement: PlacementId,
    pub source: LegacyTrackKey,
    pub original: TrackId,
    pub imported: TrackId,
}
#[derive(Debug)]
struct ExtraGraphOrder {
    graph: GraphId,
    order: Vec<crate::authoring::saved_modules::SavedModuleSourceKey>,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyMixerImportReport {
    source: SavedLegacyMixer,
    tracks: Vec<LegacyTrackBinding>,
    returns: Vec<LegacyReturnBinding>,
    placements: Vec<LegacyMixerPlacementResolution>,
    fields: Vec<LegacyMixerFieldResolution>,
    extra: Vec<ExtraGraphOrder>,
}
impl LegacyMixerImportReport {
    pub fn source(&self) -> &SavedLegacyMixer {
        &self.source
    }
    pub fn tracks(&self) -> &[LegacyTrackBinding] {
        &self.tracks
    }
    pub fn returns(&self) -> &[LegacyReturnBinding] {
        &self.returns
    }
    pub fn placements(&self) -> &[LegacyMixerPlacementResolution] {
        &self.placements
    }
    pub fn fields(&self) -> &[LegacyMixerFieldResolution] {
        &self.fields
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyMixerImportPlan {
    instruments: LegacyInstrumentImportPlan,
    mixer: Arc<LegacyMixerImportReport>,
    master: GraphId,
}
struct StagedMixer {
    destination: ProjectSnapshot,
    candidate: ProjectCandidate,
    sources: Vec<SavedNativeModules>,
    instruments: Arc<LegacyInstrumentImportReport>,
    mixer: LegacyMixerImportReport,
    metadata: LegacyBundleMetadata,
    waves: Vec<LegacyWaveCapture>,
    limits: LegacyMixerImportLimits,
}
fn stage_mixer(
    destination: ProjectSnapshot,
    request: LegacyMixerImportRequest,
    limits: LegacyMixerImportLimits,
) -> MixerResult<StagedMixer> {
    let mut staged = stage_instruments(
        &destination,
        request.instruments,
        request.focus,
        limits.instruments,
    )?;
    let (sources, mixer) = stage::append(
        &mut staged.candidate,
        request.mixer,
        request.placements,
        &staged.report,
        limits,
    )?;
    staged.sources.extend(sources);
    Ok(StagedMixer {
        destination,
        candidate: staged.candidate,
        sources: staged.sources,
        instruments: staged.report,
        mixer,
        metadata: request.metadata,
        waves: request.waves,
        limits,
    })
}
fn finish_mixer(staged: StagedMixer) -> MixerResult<LegacyMixerImportPlan> {
    let master = staged.candidate.master.effects.id;
    let library = stage_library_in_candidate(
        staged.destination,
        staged.candidate,
        staged.metadata,
        staged.waves,
        staged.limits.instruments.library,
    )?;
    let graphs = LegacyLibraryGraphSetPlan::capture_staged(
        library,
        staged.sources,
        staged.limits.instruments.graphs,
    )?;
    let plan = LegacyMixerImportPlan {
        instruments: LegacyInstrumentImportPlan {
            graphs,
            report: staged.instruments,
            limits: staged.limits.instruments,
        },
        mixer: Arc::new(staged.mixer),
        master,
    };
    stage::check_placement_scopes(&plan)?;
    Ok(plan)
}
pub trait LegacyMixerPlanExt {
    fn plan_legacy_mixer_import(
        &self,
        request: LegacyMixerImportRequest,
        limits: LegacyMixerImportLimits,
    ) -> MixerResult<LegacyMixerImportPlan>;
}
impl LegacyMixerPlanExt for DocumentRevisionOwner {
    fn plan_legacy_mixer_import(
        &self,
        request: LegacyMixerImportRequest,
        limits: LegacyMixerImportLimits,
    ) -> MixerResult<LegacyMixerImportPlan> {
        finish_mixer(stage_mixer(self.snapshot(), request, limits)?)
    }
}
impl LegacyMixerImportPlan {
    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.instruments.graphs()
    }
    pub fn instruments(&self) -> &LegacyInstrumentImportReport {
        self.instruments.report()
    }
    pub fn report(&self) -> &LegacyMixerImportReport {
        &self.mixer
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> MixerResult<PreparedLegacyMixerImport> {
        self.prepare_finalized(owner, contexts, |_| Ok(()))
    }
    pub(crate) fn prepare_finalized<E>(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
        finalize: impl FnOnce(&mut ProjectCandidate) -> std::result::Result<(), E>,
    ) -> std::result::Result<PreparedLegacyMixerImport, E>
    where
        E: From<LegacyMixerError> + From<LegacyGraphSetError>,
    {
        let group_ports = groups::GroupPorts::capture(&contexts);
        let captured = self
            .capture_graph_inputs(owner, contexts)
            .map_err(E::from)?;
        let preserved = std::collections::BTreeSet::from([self.master]);
        let graphs = self.instruments.graphs.prepare_finalized(
            owner,
            captured,
            &preserved,
            |candidate| {
                self.instruments
                    .append_groups(candidate, &group_ports)
                    .map_err(LegacyMixerError::from)
                    .map_err(E::from)?;
                finalize(candidate)
            },
        )?;
        Ok(PreparedLegacyMixerImport {
            instruments: PreparedLegacyInstrumentImport {
                graphs,
                report: Arc::clone(&self.instruments.report),
            },
            mixer: Arc::clone(&self.mixer),
        })
    }
    fn capture_graph_inputs(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> MixerResult<Vec<LegacyGraphInput>> {
        self.instruments.graphs.check_destination(owner)?;
        let mut inputs = unique_contexts(contexts)?;
        let mut captured = self.instruments.capture_instrument_inputs(&mut inputs)?;
        for extra in &self.mixer.extra {
            let ctx = inputs
                .remove(&extra.graph)
                .ok_or_else(|| invalid("graphs", format!("missing mixer graph {}", extra.graph)))?;
            captured.push(LegacyGraphInput {
                graph: extra.graph,
                contexts: ctx.contexts,
                effective: ctx.effective,
                layout: ctx.layout,
                topology: LegacyGraphTopologyInput::Effects(extra.order.clone()),
            });
        }
        if let Some(graph) = inputs.keys().next() {
            return Err(invalid("graphs", format!("extra graph context {graph}")));
        }
        Ok(captured)
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyMixerImport {
    instruments: PreparedLegacyInstrumentImport,
    mixer: Arc<LegacyMixerImportReport>,
}
impl PreparedLegacyMixerImport {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        self.instruments.snapshot()
    }
    pub fn instruments(&self) -> &PreparedLegacyInstrumentImport {
        &self.instruments
    }
    pub fn report(&self) -> &LegacyMixerImportReport {
        &self.mixer
    }
    #[must_use = "commit one checked snapshot and retain header, mixer, library and graph reports"]
    pub fn into_parts(self) -> (PreparedLegacyInstrumentImport, Arc<LegacyMixerImportReport>) {
        (self.instruments, self.mixer)
    }
}
