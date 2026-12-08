//! Captured pattern-local notes and fresh arrangement occurrence joins.
pub mod note_pool;
mod source;
mod stage;
use super::*;
pub use source::SavedLegacyTimeline;
use synth_project_v2::identity::{NoteId, PatternId, PlacementId};
quantity!(LegacyTimelineBytes);
quantity!(LegacyPatternCount);
quantity!(LegacyNoteCount);
quantity!(LegacyArrangementCount);
quantity!(LegacyTimelineIndex);
macro_rules! key {
    ($name:ident, $raw:ty) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
        #[serde(transparent)]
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
key!(LegacyPatternKey, u32);
key!(LegacyLocalNoteKey, u64);
key!(LegacyNoteCursor, u64);
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyScopedNoteKey {
    pub pattern: LegacyPatternKey,
    pub note: LegacyLocalNoteKey,
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyTimelineSourceLimits {
    pub bytes: LegacyTimelineBytes,
    pub patterns: LegacyPatternCount,
    pub notes: LegacyNoteCount,
    pub notes_per_pattern: LegacyNoteCount,
    pub placements: LegacyArrangementCount,
}
#[derive(Debug, Error)]
pub enum LegacyTimelineError {
    #[error("timeline source requires {required:?} bytes, capacity {limit:?}")]
    Bytes {
        required: LegacyTimelineBytes,
        limit: LegacyTimelineBytes,
    },
    #[error("legacy timeline {field}: {reason}")]
    Field { field: String, reason: String },
    #[error(transparent)]
    Song(#[from] LegacySongError),
    #[error(transparent)]
    Mixer(#[from] LegacyMixerError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
}
type TimelineResult<T> = std::result::Result<T, LegacyTimelineError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyTimelineError {
    LegacyTimelineError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyTimelineDisposition {
    Retained,
    Defaulted,
    InterpretedV1,
    RemappedIdentity,
    ReplacedAllocationAuthority,
    RemovedVestigial,
    NormalizedEmptyExpression,
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LegacyTimelineFieldResolution {
    field: String,
    raw: Option<String>,
    projected: String,
    disposition: LegacyTimelineDisposition,
}
impl LegacyTimelineFieldResolution {
    pub fn field(&self) -> &str {
        &self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub fn projected(&self) -> &str {
        &self.projected
    }
    pub const fn disposition(&self) -> LegacyTimelineDisposition {
        self.disposition
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyPatternBinding {
    pub source: LegacyPatternKey,
    pub pattern: PatternId,
    pub source_index: LegacyTimelineIndex,
    pub source_cursor: LegacyNoteCursor,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyNoteBinding {
    pub source: LegacyScopedNoteKey,
    pub note: NoteId,
    pub source_index: LegacyTimelineIndex,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyArrangementBinding {
    pub source_index: LegacyTimelineIndex,
    pub placement: PlacementId,
    pub pattern: PatternId,
    pub track: TrackId,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyTimelineReport {
    source: SavedLegacyTimeline,
    fields: Vec<LegacyTimelineFieldResolution>,
    patterns: Vec<LegacyPatternBinding>,
    notes: Vec<LegacyNoteBinding>,
    placements: Vec<LegacyArrangementBinding>,
}
impl LegacyTimelineReport {
    pub fn source(&self) -> &SavedLegacyTimeline {
        &self.source
    }
    pub fn fields(&self) -> &[LegacyTimelineFieldResolution] {
        &self.fields
    }
    pub fn patterns(&self) -> &[LegacyPatternBinding] {
        &self.patterns
    }
    pub fn notes(&self) -> &[LegacyNoteBinding] {
        &self.notes
    }
    pub fn placements(&self) -> &[LegacyArrangementBinding] {
        &self.placements
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyTimelineImportRequest {
    pub song: LegacySongImportRequest,
    pub timeline: SavedLegacyTimeline,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyTimelineImportPlan {
    song: LegacySongImportPlan,
    timeline: Arc<LegacyTimelineReport>,
}
pub trait LegacyTimelinePlanExt {
    fn plan_legacy_timeline_import(
        &self,
        request: LegacyTimelineImportRequest,
        limits: LegacyMixerImportLimits,
    ) -> TimelineResult<LegacyTimelineImportPlan>;
}
impl LegacyTimelinePlanExt for DocumentRevisionOwner {
    fn plan_legacy_timeline_import(
        &self,
        request: LegacyTimelineImportRequest,
        limits: LegacyMixerImportLimits,
    ) -> TimelineResult<LegacyTimelineImportPlan> {
        let mut staged = stage_mixer(self.snapshot(), request.song.mixer, limits)?;
        let song =
            super::stage::append(&mut staged.candidate, request.song.song, request.song.tempo)?;
        let timeline = stage::append(
            &mut staged.candidate,
            request.timeline,
            staged.mixer.tracks(),
        )?;
        let mixer = finish_mixer(staged)?;
        Ok(LegacyTimelineImportPlan {
            song: LegacySongImportPlan {
                mixer,
                song: Arc::new(song),
            },
            timeline: Arc::new(timeline),
        })
    }
}
impl LegacyTimelineImportPlan {
    pub fn song(&self) -> &LegacySongImportPlan {
        &self.song
    }
    pub fn report(&self) -> &LegacyTimelineReport {
        &self.timeline
    }
    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.song.graphs()
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> TimelineResult<PreparedLegacyTimelineImport> {
        Ok(PreparedLegacyTimelineImport {
            song: self.song.prepare(owner, contexts)?,
            timeline: Arc::clone(&self.timeline),
        })
    }
    pub(crate) fn prepare_finalized<E>(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
        finalize: impl FnOnce(&mut ProjectCandidate) -> std::result::Result<(), E>,
    ) -> std::result::Result<PreparedLegacyTimelineImport, E>
    where
        E: From<LegacyMixerError> + From<LegacyGraphSetError>,
    {
        Ok(PreparedLegacyTimelineImport {
            song: self.song.prepare_finalized(owner, contexts, finalize)?,
            timeline: Arc::clone(&self.timeline),
        })
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyTimelineImport {
    song: PreparedLegacySongImport,
    timeline: Arc<LegacyTimelineReport>,
}
impl PreparedLegacyTimelineImport {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        self.song.snapshot()
    }
    pub fn report(&self) -> &LegacyTimelineReport {
        &self.timeline
    }
    #[must_use = "commit one checked snapshot and retain all import reports"]
    pub fn into_parts(self) -> (PreparedDocumentSnapshot, LegacyTimelineImportReceipts) {
        let (snapshot, song) = self.song.into_parts();
        (
            snapshot,
            LegacyTimelineImportReceipts {
                song,
                timeline: self.timeline,
            },
        )
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyTimelineImportReceipts {
    song: LegacySongImportReceipts,
    timeline: Arc<LegacyTimelineReport>,
}
impl LegacyTimelineImportReceipts {
    pub fn song(&self) -> &LegacySongImportReceipts {
        &self.song
    }
    pub fn timeline(&self) -> &LegacyTimelineReport {
        &self.timeline
    }
}

impl LegacyTimelineImportReceipts {
    pub(crate) fn into_open_receipts(self) -> LegacyTimelineOpenReceipts {
        LegacyTimelineOpenReceipts {
            song: self.song.into_open_receipts(),
            timeline: self.timeline,
        }
    }
}

/// Conversion evidence without any temporary snapshot or owner-bound check.
#[derive(Debug)]
#[must_use]
pub struct LegacyTimelineOpenReceipts {
    song: LegacySongOpenReceipts,
    timeline: Arc<LegacyTimelineReport>,
}
impl LegacyTimelineOpenReceipts {
    pub fn song(&self) -> &LegacySongOpenReceipts {
        &self.song
    }
    pub fn timeline(&self) -> &LegacyTimelineReport {
        &self.timeline
    }
}
