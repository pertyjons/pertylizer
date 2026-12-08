//! Bounded V1 pooled Note Grid source reconstruction, without native admission.
//! No persistent identities are minted and no event source is prepared here.
mod source;
mod topology;
use super::saved_note_config::{LegacyNoteConfigLimits, LegacyNoteConfigReceipt};
use std::collections::BTreeMap;
use synth_project_v2::{
    editor::CanvasPosition,
    note_grid::{NoteGridConfig, NoteInput, NoteSignal},
    values::ProjectColor,
};
use thiserror::Error;
macro_rules! quantity {
    ($name:ident, $raw:ty) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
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
quantity!(LegacyNotePoolBytes, usize);
quantity!(LegacyNotePoolGraphCount, usize);
quantity!(LegacyNotePoolNodeCount, usize);
quantity!(LegacyNotePoolEdgeCount, usize);
quantity!(LegacyNotePoolSourceIndex, usize);
quantity!(LegacyNoteGraphKey, u32);
quantity!(LegacyNoteNodeKey, u32);
quantity!(LegacyNoteControlIndex, u8);
/// Source local node keys are meaningful only inside their owning graph.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct LegacyScopedNoteNodeKey {
    pub graph: LegacyNoteGraphKey,
    pub node: LegacyNoteNodeKey,
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyNotePoolLimits {
    pub bytes: LegacyNotePoolBytes,
    pub graphs: LegacyNotePoolGraphCount,
    pub nodes: LegacyNotePoolNodeCount,
    pub nodes_per_graph: LegacyNotePoolNodeCount,
    pub edges: LegacyNotePoolEdgeCount,
    pub edges_per_graph: LegacyNotePoolEdgeCount,
    pub configuration: LegacyNoteConfigLimits,
}
#[derive(Debug, Error)]
pub enum LegacyNotePoolError {
    #[error("legacy Note Grid pool {field}: {reason}")]
    Field { field: String, reason: String },
}
type PoolResult<T> = Result<T, LegacyNotePoolError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyNotePoolError {
    LegacyNotePoolError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyPooledNoteNode {
    key: LegacyNoteNodeKey,
    description: String,
    position: Option<CanvasPosition>,
    config: NoteGridConfig,
    receipt: LegacyNoteConfigReceipt,
}
impl LegacyPooledNoteNode {
    pub const fn key(&self) -> LegacyNoteNodeKey {
        self.key
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn position(&self) -> Option<CanvasPosition> {
        self.position
    }
    pub fn config(&self) -> &NoteGridConfig {
        &self.config
    }
    pub fn receipt(&self) -> &LegacyNoteConfigReceipt {
        &self.receipt
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyPooledNoteConnection {
    from: LegacyNoteNodeKey,
    to: LegacyNoteNodeKey,
    signal: NoteSignal,
    input: NoteInput,
    source_input: LegacyNoteControlIndex,
    input_defaulted: bool,
    source_index: LegacyNotePoolSourceIndex,
}
impl LegacyPooledNoteConnection {
    pub const fn from(&self) -> LegacyNoteNodeKey {
        self.from
    }
    pub const fn to(&self) -> LegacyNoteNodeKey {
        self.to
    }
    pub const fn signal(&self) -> NoteSignal {
        self.signal
    }
    pub fn input(&self) -> &NoteInput {
        &self.input
    }
    /// Ignored by V1 for NoteStream; retained as source data, never identity.
    pub const fn source_input(&self) -> LegacyNoteControlIndex {
        self.source_input
    }
    pub const fn input_defaulted(&self) -> bool {
        self.input_defaulted
    }
    pub const fn source_index(&self) -> LegacyNotePoolSourceIndex {
        self.source_index
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyPooledNoteGraph {
    key: LegacyNoteGraphKey,
    raw: String,
    source_index: LegacyNotePoolSourceIndex,
    name: String,
    description: String,
    color: Option<ProjectColor>,
    nodes: BTreeMap<LegacyNoteNodeKey, LegacyPooledNoteNode>,
    connections: Vec<LegacyPooledNoteConnection>,
    output: Option<LegacyNoteNodeKey>,
}
impl LegacyPooledNoteGraph {
    pub const fn key(&self) -> LegacyNoteGraphKey {
        self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn source_index(&self) -> LegacyNotePoolSourceIndex {
        self.source_index
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn color(&self) -> Option<ProjectColor> {
        self.color
    }
    pub fn nodes(&self) -> &BTreeMap<LegacyNoteNodeKey, LegacyPooledNoteNode> {
        &self.nodes
    }
    pub fn connections(&self) -> &[LegacyPooledNoteConnection] {
        &self.connections
    }
    /// Effective V1 terminal in source identity space, or untouched source notes.
    pub const fn output(&self) -> Option<LegacyNoteNodeKey> {
        self.output
    }
}
/// Owns the exact input, including whitespace. Closed capture and V1 drawn-edge
/// validation do not replace native non-edge analysis or Script compilation.
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyNotePool {
    raw: String,
    graphs: Vec<LegacyPooledNoteGraph>,
}
impl SavedLegacyNotePool {
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub fn graphs(&self) -> &[LegacyPooledNoteGraph] {
        &self.graphs
    }
    pub fn parse(text: &str, limits: LegacyNotePoolLimits) -> PoolResult<Self> {
        source::parse(text, limits)
    }
}
