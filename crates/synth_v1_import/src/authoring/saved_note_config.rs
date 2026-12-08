//! Actual V1 Note Grid configuration capture; no graph binding or event admission.
mod projection;
mod source;
use serde::{Deserialize, Serialize};
use serde_json::value::RawValue;
pub use source::SavedLegacyNoteConfig;
use synth_project_v2::note_grid::NoteGridConfig;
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
quantity!(LegacyNoteConfigBytes);
quantity!(LegacyNoteConfigEntries);
#[derive(Debug, Clone, Copy)]
pub struct LegacyNoteConfigLimits {
    pub bytes: LegacyNoteConfigBytes,
    pub step_levels: LegacyNoteConfigEntries,
    pub custom_offsets: LegacyNoteConfigEntries,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyNoteKind {
    ScaleQuantize,
    Chord,
    Arpeggiator,
    Humanize,
    Euclidean,
    ProbabilityGate,
    NoteLfo,
    StepLfo,
    Envelope,
    Script,
    Delay,
    Ratchet,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyNoteConfigDisposition {
    Retained,
    Defaulted,
    InterpretedV1,
}
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct LegacyNoteConfigField {
    field: String,
    raw: Option<String>,
    projected: String,
    disposition: LegacyNoteConfigDisposition,
}
impl LegacyNoteConfigField {
    pub fn field(&self) -> &str {
        &self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub fn projected(&self) -> &str {
        &self.projected
    }
    pub const fn disposition(&self) -> LegacyNoteConfigDisposition {
        self.disposition
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct LegacyChordCount(u8);
impl LegacyChordCount {
    pub const fn new(value: u8) -> Self {
        Self(value)
    }
    pub const fn get(self) -> u8 {
        self.0
    }
}
#[derive(Debug, Error)]
pub enum LegacyNoteConfigError {
    #[error("note configuration requires {required:?} bytes, capacity {limit:?}")]
    Bytes {
        required: LegacyNoteConfigBytes,
        limit: LegacyNoteConfigBytes,
    },
    #[error("{field}: requires {required:?} entries, capacity {limit:?}")]
    Entries {
        field: String,
        required: LegacyNoteConfigEntries,
        limit: LegacyNoteConfigEntries,
    },
    #[error("legacy note configuration {field}: {reason}")]
    Field { field: String, reason: String },
    #[error(
        "legacy Chord count {requested:?} cannot preserve its full bank until the pending Chord contract is approved"
    )]
    PendingChord { requested: LegacyChordCount },
}
type ConfigResult<T> = Result<T, LegacyNoteConfigError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyNoteConfigError {
    LegacyNoteConfigError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyNoteConfigProjection {
    config: NoteGridConfig,
    receipt: LegacyNoteConfigReceipt,
}
impl LegacyNoteConfigProjection {
    pub fn config(&self) -> &NoteGridConfig {
        &self.config
    }
    pub fn receipt(&self) -> &LegacyNoteConfigReceipt {
        &self.receipt
    }
    #[must_use = "retain the source disposition receipt with its converted configuration"]
    pub fn into_parts(self) -> (NoteGridConfig, LegacyNoteConfigReceipt) {
        (self.config, self.receipt)
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyNoteConfigReceipt {
    source: SavedLegacyNoteConfig,
    fields: Vec<LegacyNoteConfigField>,
}
impl LegacyNoteConfigReceipt {
    pub fn source(&self) -> &SavedLegacyNoteConfig {
        &self.source
    }
    pub fn fields(&self) -> &[LegacyNoteConfigField] {
        &self.fields
    }
}
