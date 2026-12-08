//! Shared best-effort clock interpretation for pattern and automation occurrences.
use super::{ProjectSourceRecord, SourceRecordError};
use synth_project_v2::{automation::SongTick, notes::TickSpan, patterns::ClipLength};

#[derive(Debug, Clone, Copy)]
#[must_use]
pub(super) struct PlacementWindow {
    decoded_start: Option<SongTick>,
    decoded_length: Option<Option<TickSpan>>,
}
impl PlacementWindow {
    pub(super) fn capture(record: &ProjectSourceRecord) -> Result<Self, SourceRecordError> {
        Ok(Self {
            decoded_start: record
                .field("start")?
                .and_then(|field| serde_json::from_str(field.raw()).ok()),
            decoded_length: record
                .field("length_override")?
                .and_then(|field| serde_json::from_str(field.raw()).ok()),
        })
    }
    pub(super) const fn decoded_start(self) -> Option<SongTick> {
        self.decoded_start
    }
    pub(super) const fn decoded_length(self) -> Option<Option<TickSpan>> {
        self.decoded_length
    }
    /// Missing or rejected source clocks use the arrangement's explicit zero repair.
    pub(super) fn start(self) -> SongTick {
        self.decoded_start.unwrap_or(SongTick::new(0))
    }
    /// Missing, null or rejected overrides retain the pattern's natural length.
    pub(super) const fn length_override(self) -> Option<TickSpan> {
        self.decoded_length.flatten()
    }
    pub(super) fn end_is_representable(self, length: ClipLength) -> bool {
        self.start()
            .as_u64()
            .checked_add(
                self.length_override()
                    .map_or(length.as_u64(), TickSpan::as_u64),
            )
            .is_some()
    }
}
