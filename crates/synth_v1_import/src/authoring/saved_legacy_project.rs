//! Actual ProjectFile 1.1 input for additive import and fresh-namespace opening.
//! This is not a native envelope, ZIP reader or active-project replacement service.
mod open;
mod source;
pub use super::saved_mod_import::{
    LegacyModImportReport, LegacyModModuleContext, LegacyModPreparationReport,
};
use super::saved_mod_import::{ModFinalizationEvidence, ModImportPlan, TargetCatalog};
use super::saved_mod_pool::{LegacyModPoolLimits, SavedLegacyModPool};
use super::{
    copy::legacy_modules::{
        LegacyModuleIdentityPlan,
        library::instruments::{
            LegacyInstrumentFocus, LegacyInstrumentGraphContext, LegacyInstrumentImportReport,
            LegacyInstrumentSourceLimits, SavedLegacyInstruments,
            mixer::{
                LegacyMixerImportReport, LegacyMixerImportRequest, LegacyMixerSourceLimits,
                SavedLegacyMixer,
                song::{
                    LegacySongImportReport, LegacySongImportRequest, LegacySongSourceLimits,
                    LegacySongTempoInterpretation, SavedLegacySong,
                    timeline::{
                        LegacyTimelineImportRequest, LegacyTimelineReport,
                        LegacyTimelineSourceLimits, SavedLegacyTimeline, note_pool::*,
                    },
                },
            },
        },
    },
    legacy_sample_assets::{LegacyBundleMetadata, LegacyWaveCapture},
    saved_note_pool::{LegacyNotePoolLimits, SavedLegacyNotePool},
};
pub use open::*;
use synth_project_v2::{
    authoring::revision::{DocumentRevisionOwner, PreparedDocumentSnapshot},
    identity::{AllocationState, InstrumentId},
};
#[derive(Debug)]
pub struct LegacyProjectImportContexts {
    pub instruments: Vec<LegacyInstrumentGraphContext>,
    pub mod_modules: Vec<LegacyModModuleContext>,
}
impl From<super::copy::legacy_modules::library::batch::LegacyGraphSetError>
    for LegacyProjectSourceError
{
    fn from(error: super::copy::legacy_modules::library::batch::LegacyGraphSetError) -> Self {
        super::copy::legacy_modules::library::instruments::mixer::LegacyMixerError::from(error)
            .into()
    }
}
impl From<super::copy::legacy_modules::library::instruments::mixer::LegacyMixerError>
    for LegacyProjectSourceError
{
    fn from(
        error: super::copy::legacy_modules::library::instruments::mixer::LegacyMixerError,
    ) -> Self {
        Self::Import(LegacyNotePoolJoinError::Mixer(error))
    }
}
use std::sync::Arc;
use synth_core::InstrumentId as LegacyInstrumentId;
use thiserror::Error;
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyProjectBytes(usize);
impl LegacyProjectBytes {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyProjectSourceLimits {
    pub bytes: LegacyProjectBytes,
    pub instruments: LegacyInstrumentSourceLimits,
    pub mixer: LegacyMixerSourceLimits,
    pub song: LegacySongSourceLimits,
    pub timeline: LegacyTimelineSourceLimits,
    pub note_pool: LegacyNotePoolLimits,
}
macro_rules! cursor {
    ($name:ident,$raw:ty) => {
        /// Historical V1 cursor value, never native allocation authority.
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[must_use]
        pub struct $name($raw);
        impl $name {
            pub const fn new(value: $raw) -> Self {
                Self(value)
            }
            pub const fn get(self) -> $raw {
                self.0
            }
        }
    };
}
cursor!(LegacyPatternCursor, u32);
cursor!(LegacyTrackCursor, u16);
cursor!(LegacySectionCursor, u32);
cursor!(LegacyReturnCursor, u16);
cursor!(LegacyNoteGraphCursor, u32);
cursor!(LegacyModGraphCursor, u32);
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyProjectCursorValue {
    Pattern(LegacyPatternCursor),
    Track(LegacyTrackCursor),
    Section(LegacySectionCursor),
    Return(LegacyReturnCursor),
    NoteGraph(LegacyNoteGraphCursor),
    ModGraph(LegacyModGraphCursor),
}
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectCursorCapture {
    field: &'static str,
    raw: Option<String>,
    value: LegacyProjectCursorValue,
}
impl LegacyProjectCursorCapture {
    pub const fn field(&self) -> &'static str {
        self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub const fn value(&self) -> LegacyProjectCursorValue {
        self.value
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyProjectSourceVersion {
    V1_1,
}
impl LegacyProjectSourceVersion {
    pub const fn as_str(self) -> &'static str {
        "1.1"
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectSourceReport {
    raw: String,
    version: LegacyProjectSourceVersion,
    requested_focus: LegacyInstrumentId,
    cursors: Vec<LegacyProjectCursorCapture>,
}
impl LegacyProjectSourceReport {
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn version(&self) -> LegacyProjectSourceVersion {
        self.version
    }
    pub const fn requested_focus(&self) -> LegacyInstrumentId {
        self.requested_focus
    }
    pub fn cursors(&self) -> &[LegacyProjectCursorCapture] {
        &self.cursors
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyProjectFocusInterpretation {
    /// Refuse every missing reference, including an empty instrument list.
    ExactReference,
    /// Match saved ID; otherwise use first source declaration or no focus.
    V1LoadFallback,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyProjectFocusDisposition {
    ExactSource,
    V1FallbackToFirst,
    V1UnfocusedEmpty,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyProjectFocusResolution {
    pub requested: LegacyInstrumentId,
    pub source: Option<LegacyInstrumentId>,
    pub disposition: LegacyProjectFocusDisposition,
}
#[derive(Debug, Error)]
pub enum LegacyProjectSourceError {
    #[error("legacy project {field}: {reason}")]
    Field { field: String, reason: String },
    #[error("legacy project {field} needs {required:?} bytes, capacity {limit:?}")]
    Bytes {
        field: String,
        required: LegacyProjectBytes,
        limit: LegacyProjectBytes,
    },
    #[error(transparent)]
    Import(#[from] LegacyNotePoolJoinError),
}
type ProjectResult<T> = std::result::Result<T, LegacyProjectSourceError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyProjectSourceError {
    LegacyProjectSourceError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyProject {
    report: Arc<LegacyProjectSourceReport>,
    instruments: SavedLegacyInstruments,
    mixer: SavedLegacyMixer,
    song: SavedLegacySong,
    timeline: SavedLegacyTimeline,
    pool: SavedLegacyNotePool,
    mods: SavedLegacyModPool,
}
impl SavedLegacyProject {
    pub fn parse(text: &str, limits: LegacyProjectSourceLimits) -> ProjectResult<Self> {
        source::parse(text, limits, None)
    }
    pub fn parse_with_mod_grids(
        text: &str,
        limits: LegacyProjectSourceLimits,
        mods: LegacyModPoolLimits,
    ) -> ProjectResult<Self> {
        source::parse(text, limits, Some(mods))
    }
    pub fn report(&self) -> &LegacyProjectSourceReport {
        &self.report
    }
    fn focus(
        &self,
        policy: LegacyProjectFocusInterpretation,
    ) -> ProjectResult<LegacyProjectFocusResolution> {
        let requested = self.report.requested_focus;
        let exact = self
            .instruments
            .entries()
            .iter()
            .find(|i| i.source() == requested)
            .map(|i| i.source());
        if let Some(source) = exact {
            return Ok(LegacyProjectFocusResolution {
                requested,
                source: Some(source),
                disposition: LegacyProjectFocusDisposition::ExactSource,
            });
        }
        if policy == LegacyProjectFocusInterpretation::ExactReference {
            return Err(invalid(
                "active_instrument_id",
                "no matching source instrument; an explicit V1 load fallback policy is required",
            ));
        }
        let source = self.instruments.entries().first().map(|i| i.source());
        Ok(LegacyProjectFocusResolution {
            requested,
            source,
            disposition: if source.is_some() {
                LegacyProjectFocusDisposition::V1FallbackToFirst
            } else {
                LegacyProjectFocusDisposition::V1UnfocusedEmpty
            },
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectImportRequest {
    pub project: SavedLegacyProject,
    pub metadata: LegacyBundleMetadata,
    pub waves: Vec<LegacyWaveCapture>,
    pub focus: LegacyProjectFocusInterpretation,
    pub tempo: LegacySongTempoInterpretation,
}
#[derive(Debug)]
#[must_use]
/// Source reports expose no unchecked subordinate preparation capability.
/// ```compile_fail,E0599
/// use synth_project_v2::authoring::revision::DocumentRevisionOwner;
/// use synth_v1_import::authoring::saved_legacy_project::LegacyProjectImportPlan;
/// fn bypass(plan: &LegacyProjectImportPlan, owner: &DocumentRevisionOwner) {
///     let _ = plan.pool().prepare(owner, Vec::new());
/// }
/// ```
pub struct LegacyProjectImportPlan {
    pool: LegacyNotePoolImportPlan,
    mods: ModImportPlan,
    source: Arc<LegacyProjectSourceReport>,
    focus: LegacyProjectFocusResolution,
}
pub trait LegacyProjectImportExt {
    /// Add this source closure to the selected owner, retaining its namespace and
    /// allocation history. Full V1 file opening requires a fresh namespace.
    fn plan_legacy_project_import(
        &self,
        request: LegacyProjectImportRequest,
        limits: LegacyNotePoolJoinLimits,
    ) -> ProjectResult<LegacyProjectImportPlan>;
}
impl LegacyProjectImportExt for DocumentRevisionOwner {
    fn plan_legacy_project_import(
        &self,
        request: LegacyProjectImportRequest,
        limits: LegacyNotePoolJoinLimits,
    ) -> ProjectResult<LegacyProjectImportPlan> {
        let focus = request.project.focus(request.focus)?;
        let source = request.project.report;
        let mods = request.project.mods;
        let (pool, mods) = crate::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::plan_legacy_note_pool_staged(
            self,
            LegacyNotePoolImportRequest {
                timeline: LegacyTimelineImportRequest {
                    song: LegacySongImportRequest {
                        mixer: LegacyMixerImportRequest {
                            instruments: request.project.instruments,
                            focus: focus.source.map_or(
                                LegacyInstrumentFocus::Unfocused,
                                LegacyInstrumentFocus::Source,
                            ),
                            mixer: request.project.mixer,
                            placements: Vec::new(),
                            metadata: request.metadata,
                            waves: request.waves,
                        },
                        song: request.project.song,
                        tempo: request.tempo,
                    },
                    timeline: request.project.timeline,
                },
                pool: request.project.pool,
            },
            limits,
            |candidate| ModImportPlan::reserve(candidate, mods),
        )?;
        Ok(LegacyProjectImportPlan {
            pool,
            mods,
            source,
            focus,
        })
    }
}
impl LegacyProjectImportPlan {
    pub fn source(&self) -> &LegacyProjectSourceReport {
        &self.source
    }
    pub const fn focus(&self) -> LegacyProjectFocusResolution {
        self.focus
    }
    pub fn pool(&self) -> &LegacyNotePoolJoinReport {
        self.pool.report()
    }
    pub fn timeline(&self) -> &LegacyTimelineReport {
        self.pool.timeline()
    }
    pub fn song(&self) -> &LegacySongImportReport {
        self.pool.song()
    }
    pub fn mixer(&self) -> &LegacyMixerImportReport {
        self.pool.mixer()
    }
    pub fn instruments(&self) -> &LegacyInstrumentImportReport {
        self.pool.instruments()
    }
    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.pool.graphs()
    }
    pub fn mod_grids(&self) -> &LegacyModImportReport {
        self.mods.report()
    }
    pub fn mod_grid_source(&self) -> &SavedLegacyModPool {
        self.mods.source()
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> ProjectResult<PreparedLegacyProjectImport> {
        self.prepare_with_mod_grids(
            owner,
            LegacyProjectImportContexts {
                instruments: contexts,
                mod_modules: Vec::new(),
            },
        )
    }
    pub fn prepare_with_mod_grids(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: LegacyProjectImportContexts,
    ) -> ProjectResult<PreparedLegacyProjectImport> {
        self.pool.check_destination(owner)?;
        let targets = if self.mods.source().graphs().is_empty() {
            TargetCatalog::default()
        } else {
            TargetCatalog::capture(self.graphs(), self.instruments(), &contexts.instruments)?
        };
        let mut mod_records = ModFinalizationEvidence::default();
        let pool = self
            .pool
            .prepare_finalized(owner, contexts.instruments, |candidate| {
                self.mods.finalize(
                    candidate,
                    contexts.mod_modules,
                    targets,
                    super::saved_mod_import::ModImportEnvironment {
                        instruments: self.instruments(),
                        mixer: self.mixer(),
                        destination: owner.snapshot(),
                        sampler_bindings: self.pool.sampler_bindings(),
                    },
                    &mut mod_records,
                )
            })?;
        let expected = self
            .focus
            .source
            .map(|source| {
                self.instruments()
                    .instruments()
                    .iter()
                    .find(|i| i.binding().source() == source)
                    .map(|i| i.binding().instance())
                    .ok_or_else(|| {
                        invalid("active_instrument_id", "missing private source binding")
                    })
            })
            .transpose()?;
        let actual = pool.snapshot().candidate().data().editor.focused_instrument;
        if expected != actual {
            return Err(invalid(
                "active_instrument_id",
                "prepared focus differs from resolved source focus",
            ));
        }
        let allocation = pool.snapshot().candidate().data().allocation.clone();
        Ok(PreparedLegacyProjectImport {
            pool,
            mods: self.mods.prepared_report(mod_records),
            source: Arc::clone(&self.source),
            focus: self.focus,
            native_focus: actual,
            allocation,
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyProjectImport {
    mods: Arc<LegacyModPreparationReport>,
    pool: PreparedLegacyNotePoolImport,
    source: Arc<LegacyProjectSourceReport>,
    focus: LegacyProjectFocusResolution,
    native_focus: Option<InstrumentId>,
    allocation: AllocationState,
}
impl PreparedLegacyProjectImport {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        self.pool.snapshot()
    }
    #[must_use = "publish one checked snapshot and retain root plus component receipts"]
    pub fn into_parts(self) -> (PreparedDocumentSnapshot, LegacyProjectImportReceipts) {
        let (snapshot, pool) = self.pool.into_parts();
        (
            snapshot,
            LegacyProjectImportReceipts {
                pool,
                mods: self.mods,
                source: self.source,
                focus: self.focus,
                native_focus: self.native_focus,
                allocation: self.allocation,
            },
        )
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectImportReceipts {
    mods: Arc<LegacyModPreparationReport>,
    pool: LegacyNotePoolImportReceipts,
    source: Arc<LegacyProjectSourceReport>,
    focus: LegacyProjectFocusResolution,
    native_focus: Option<InstrumentId>,
    allocation: AllocationState,
}
impl LegacyProjectImportReceipts {
    pub fn mod_grids(&self) -> &LegacyModPreparationReport {
        &self.mods
    }
    pub fn source(&self) -> &LegacyProjectSourceReport {
        &self.source
    }
    pub fn pool(&self) -> &LegacyNotePoolImportReceipts {
        &self.pool
    }
    pub const fn focus(&self) -> LegacyProjectFocusResolution {
        self.focus
    }
    pub const fn native_focus(&self) -> Option<InstrumentId> {
        self.native_focus
    }
    /// All historical source cursor domains are replaced by this actual checked
    /// destination authority. No old cursor is an allocation floor or history.
    pub fn allocation(&self) -> &AllocationState {
        &self.allocation
    }
}

impl LegacyProjectImportReceipts {
    pub(crate) fn into_open_receipts(self) -> LegacyProjectOpenReceipts {
        LegacyProjectOpenReceipts {
            mods: self.mods,
            pool: self.pool.into_open_receipts(),
            source: self.source,
            focus: self.focus,
            native_focus: self.native_focus,
            allocation: self.allocation,
        }
    }
}

/// Conversion evidence without any temporary snapshot or owner-bound check.
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectOpenReceipts {
    mods: Arc<LegacyModPreparationReport>,
    pool: LegacyNotePoolOpenReceipts,
    source: Arc<LegacyProjectSourceReport>,
    focus: LegacyProjectFocusResolution,
    native_focus: Option<InstrumentId>,
    allocation: AllocationState,
}
impl LegacyProjectOpenReceipts {
    pub fn mod_grids(&self) -> &LegacyModPreparationReport {
        &self.mods
    }
    pub fn source(&self) -> &LegacyProjectSourceReport {
        &self.source
    }
    pub fn pool(&self) -> &LegacyNotePoolOpenReceipts {
        &self.pool
    }
    pub const fn focus(&self) -> LegacyProjectFocusResolution {
        self.focus
    }
    pub const fn native_focus(&self) -> Option<InstrumentId> {
        self.native_focus
    }
    /// All historical source cursor domains are replaced by this actual checked
    /// destination authority. No old cursor is an allocation floor or history.
    pub fn allocation(&self) -> &AllocationState {
        &self.allocation
    }
}
