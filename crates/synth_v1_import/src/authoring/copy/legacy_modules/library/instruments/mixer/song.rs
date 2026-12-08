//! Captured song metadata and explicit accepted tempo-law interpretation.
mod source;
mod stage;
pub mod timeline;
use super::*;
use serde_json::value::RawValue;
pub use source::SavedLegacySong;
use synth_project_v2::{automation::SongTick, identity::SectionId};
quantity!(LegacySongBytes);
quantity!(LegacyTempoChangeCount);
quantity!(LegacyMeterChangeCount);
quantity!(LegacySectionCount);
quantity!(LegacySongEntryCount);
quantity!(LegacySongEntryIndex);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct LegacySectionKey(u32);
impl LegacySectionKey {
    pub const fn new(value: u32) -> Self {
        Self(value)
    }
    pub const fn get(self) -> u32 {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct LegacySongSourceLimits {
    pub bytes: LegacySongBytes,
    pub tempo_changes: LegacyTempoChangeCount,
    pub meter_changes: LegacyMeterChangeCount,
    pub sections: LegacySectionCount,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacySongTempoInterpretation {
    RequireV1Timing,
    UseAcceptedPeriodLaw,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacySongTimingDisposition {
    StepOrTrailingRamp,
    AcceptedPeriodLaw,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacySongFieldDisposition {
    Retained,
    Defaulted,
    InterpretedV1,
    RemappedIdentity,
    AcceptedPeriodLaw,
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LegacySongFieldResolution {
    field: String,
    raw: Option<String>,
    projected: String,
    disposition: LegacySongFieldDisposition,
}
impl LegacySongFieldResolution {
    pub fn field(&self) -> &str {
        &self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub fn projected(&self) -> &str {
        &self.projected
    }
    pub const fn disposition(&self) -> LegacySongFieldDisposition {
        self.disposition
    }
    pub const fn authority(&self) -> Option<&'static str> {
        if matches!(
            self.disposition,
            LegacySongFieldDisposition::AcceptedPeriodLaw
        ) {
            Some("ADR-0049")
        } else {
            None
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacySectionBinding {
    pub source: LegacySectionKey,
    pub section: SectionId,
    pub source_index: LegacySongEntryIndex,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacySongTempoLawChange {
    pub source_index: LegacySongEntryIndex,
    pub at: SongTick,
    pub next: SongTick,
}
#[derive(Debug, Error)]
pub enum LegacySongError {
    #[error("song source requires {required:?} bytes, capacity {limit:?}")]
    Bytes {
        required: LegacySongBytes,
        limit: LegacySongBytes,
    },
    #[error("{field}: requires {required:?} entries, capacity {limit:?}")]
    Count {
        field: String,
        required: LegacySongEntryCount,
        limit: LegacySongEntryCount,
    },
    #[error("legacy song {field}: {reason}")]
    Field { field: String, reason: String },
    #[error("tempo change {index:?} at {at:?} requires ADR-0049 period-law interpretation")]
    TempoLaw {
        index: LegacySongEntryIndex,
        at: SongTick,
    },
    #[error(transparent)]
    Mixer(#[from] LegacyMixerError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
}
type SongResult<T> = std::result::Result<T, LegacySongError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacySongError {
    LegacySongError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacySongImportRequest {
    pub mixer: LegacyMixerImportRequest,
    pub song: SavedLegacySong,
    pub tempo: LegacySongTempoInterpretation,
}
#[derive(Debug)]
#[must_use]
pub struct LegacySongImportReport {
    source: SavedLegacySong,
    fields: Vec<LegacySongFieldResolution>,
    sections: Vec<LegacySectionBinding>,
    tempo_changes: Vec<LegacySongTempoLawChange>,
}
impl LegacySongImportReport {
    pub fn source(&self) -> &SavedLegacySong {
        &self.source
    }
    pub fn fields(&self) -> &[LegacySongFieldResolution] {
        &self.fields
    }
    pub fn sections(&self) -> &[LegacySectionBinding] {
        &self.sections
    }
    pub fn changed_tempo_laws(&self) -> &[LegacySongTempoLawChange] {
        &self.tempo_changes
    }
    pub fn timing(&self) -> LegacySongTimingDisposition {
        if self.tempo_changes.is_empty() {
            LegacySongTimingDisposition::StepOrTrailingRamp
        } else {
            LegacySongTimingDisposition::AcceptedPeriodLaw
        }
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacySongImportPlan {
    mixer: LegacyMixerImportPlan,
    song: Arc<LegacySongImportReport>,
}
pub trait LegacySongPlanExt {
    fn plan_legacy_song_import(
        &self,
        request: LegacySongImportRequest,
        limits: LegacyMixerImportLimits,
    ) -> SongResult<LegacySongImportPlan>;
}
impl LegacySongPlanExt for DocumentRevisionOwner {
    fn plan_legacy_song_import(
        &self,
        request: LegacySongImportRequest,
        limits: LegacyMixerImportLimits,
    ) -> SongResult<LegacySongImportPlan> {
        let mut staged = stage_mixer(self.snapshot(), request.mixer, limits)?;
        let song = stage::append(&mut staged.candidate, request.song, request.tempo)?;
        let mixer = finish_mixer(staged)?;
        Ok(LegacySongImportPlan {
            mixer,
            song: Arc::new(song),
        })
    }
}
impl LegacySongImportPlan {
    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.mixer.graphs()
    }
    pub fn mixer(&self) -> &LegacyMixerImportPlan {
        &self.mixer
    }
    pub fn report(&self) -> &LegacySongImportReport {
        &self.song
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> SongResult<PreparedLegacySongImport> {
        Ok(PreparedLegacySongImport {
            mixer: self.mixer.prepare(owner, contexts)?,
            song: Arc::clone(&self.song),
        })
    }
    pub(crate) fn prepare_finalized<E>(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
        finalize: impl FnOnce(&mut ProjectCandidate) -> std::result::Result<(), E>,
    ) -> std::result::Result<PreparedLegacySongImport, E>
    where
        E: From<LegacyMixerError> + From<LegacyGraphSetError>,
    {
        Ok(PreparedLegacySongImport {
            mixer: self.mixer.prepare_finalized(owner, contexts, finalize)?,
            song: Arc::clone(&self.song),
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacySongImport {
    mixer: PreparedLegacyMixerImport,
    song: Arc<LegacySongImportReport>,
}
impl PreparedLegacySongImport {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        self.mixer.snapshot()
    }
    pub fn mixer(&self) -> &PreparedLegacyMixerImport {
        &self.mixer
    }
    pub fn report(&self) -> &LegacySongImportReport {
        &self.song
    }
    #[must_use = "commit one checked snapshot and retain all import reports"]
    pub fn into_parts(self) -> (PreparedDocumentSnapshot, LegacySongImportReceipts) {
        let (instruments, mixer) = self.mixer.into_parts();
        let (snapshot, instruments, library, graphs) = instruments.into_parts();
        (
            snapshot,
            LegacySongImportReceipts {
                song: self.song,
                mixer,
                instruments,
                library,
                graphs,
            },
        )
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacySongImportReceipts {
    song: Arc<LegacySongImportReport>,
    mixer: Arc<LegacyMixerImportReport>,
    instruments: Arc<LegacyInstrumentImportReport>,
    library: Arc<LegacyLibraryReport>,
    graphs: Vec<LegacyGraphReport>,
}
impl LegacySongImportReceipts {
    pub fn song(&self) -> &LegacySongImportReport {
        &self.song
    }
    pub fn mixer(&self) -> &LegacyMixerImportReport {
        &self.mixer
    }
    pub fn instruments(&self) -> &LegacyInstrumentImportReport {
        &self.instruments
    }
    pub fn library(&self) -> &LegacyLibraryReport {
        &self.library
    }
    pub fn graphs(&self) -> &[LegacyGraphReport] {
        &self.graphs
    }
}

impl LegacySongImportReceipts {
    pub(crate) fn into_open_receipts(self) -> LegacySongOpenReceipts {
        LegacySongOpenReceipts {
            song: self.song,
            mixer: self.mixer,
            instruments: self.instruments,
            library: self.library,
            graphs: self
                .graphs
                .into_iter()
                .map(crate::authoring::saved_legacy_project::LegacyOpenGraphReport::from_import)
                .collect(),
        }
    }
}

/// Conversion evidence without any temporary snapshot or owner-bound check.
#[derive(Debug)]
#[must_use]
pub struct LegacySongOpenReceipts {
    song: Arc<LegacySongImportReport>,
    mixer: Arc<LegacyMixerImportReport>,
    instruments: Arc<LegacyInstrumentImportReport>,
    library: Arc<LegacyLibraryReport>,
    graphs: Vec<crate::authoring::saved_legacy_project::LegacyOpenGraphReport>,
}
impl LegacySongOpenReceipts {
    pub fn song(&self) -> &LegacySongImportReport {
        &self.song
    }
    pub fn mixer(&self) -> &LegacyMixerImportReport {
        &self.mixer
    }
    pub fn instruments(&self) -> &LegacyInstrumentImportReport {
        &self.instruments
    }
    pub fn library(&self) -> &LegacyLibraryReport {
        &self.library
    }
    pub fn graphs(&self) -> &[crate::authoring::saved_legacy_project::LegacyOpenGraphReport] {
        &self.graphs
    }
}
