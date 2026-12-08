//! Bounded V1 Mod Grid source data, before native identity/binding/admission.
mod source;
mod target;
mod topology;
use crate::authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use synth_core::{MidiCcNumber, params::ModuleType};
use synth_project_v2::{
    editor::CanvasPosition,
    mod_grid::{
        ModCombine, ModGridScope, ModMidiChannelSelection, ModModuleSeed, ModTransportSource,
        TargetRelativeDepth,
    },
    sampling::UnitValue,
    values::ProjectColor,
};
pub use target::*;
use thiserror::Error;
macro_rules! quantity {
    ($name:ident,$raw:ty) => {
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
quantity!(LegacyModPoolBytes, usize);
quantity!(LegacyModGraphCount, usize);
quantity!(LegacyModNodeCount, usize);
quantity!(LegacyModEdgeCount, usize);
quantity!(LegacyModAssignmentCount, usize);
quantity!(LegacyModParameterCount, usize);
quantity!(LegacyModSourceIndex, usize);
quantity!(LegacyModGraphKey, u32);
quantity!(LegacyModNodeKey, u32);
#[derive(Debug, Clone, Copy)]
pub struct LegacyModPoolLimits {
    pub bytes: LegacyModPoolBytes,
    pub graphs: LegacyModGraphCount,
    pub nodes: LegacyModNodeCount,
    pub nodes_per_graph: LegacyModNodeCount,
    pub edges: LegacyModEdgeCount,
    pub edges_per_graph: LegacyModEdgeCount,
    pub assignments: LegacyModAssignmentCount,
    pub parameters: LegacyModParameterCount,
    pub parameters_per_module: LegacyModParameterCount,
}
#[derive(Debug, Error)]
pub enum LegacyModPoolError {
    #[error("legacy Mod Grid pool {field}: {reason}")]
    Field { field: String, reason: String },
}
type PoolResult<T> = Result<T, LegacyModPoolError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyModPoolError {
    LegacyModPoolError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
/// Original field presence and lexeme; absence is never explicit null.
#[derive(Debug)]
#[must_use]
pub struct LegacyModField {
    field: &'static str,
    raw: Option<String>,
}
impl LegacyModField {
    pub const fn field(&self) -> &'static str {
        self.field
    }
    pub fn raw(&self) -> Option<&str> {
        self.raw.as_deref()
    }
    pub const fn defaulted(&self) -> bool {
        self.raw.is_none()
    }
}
/// A finite decoded source request whose physical unit belongs to its descriptor.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct LegacyModParameterValue(f32);
impl LegacyModParameterValue {
    pub const fn as_f32(self) -> f32 {
        self.0
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyModParameter {
    raw: String,
    value: LegacyModParameterValue,
}
impl LegacyModParameter {
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn value(&self) -> LegacyModParameterValue {
        self.value
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyModModule {
    kind: ModuleType,
    parameters_raw: String,
    parameters: BTreeMap<String, LegacyModParameter>,
    seed: Option<ModModuleSeed>,
}
impl LegacyModModule {
    pub const fn kind(&self) -> ModuleType {
        self.kind
    }
    pub fn parameters_raw(&self) -> &str {
        &self.parameters_raw
    }
    pub fn parameters(&self) -> &BTreeMap<String, LegacyModParameter> {
        &self.parameters
    }
    pub const fn seed(&self) -> Option<ModModuleSeed> {
        self.seed
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyModAudioTap {
    Track(LegacyTrackKey),
    Master,
}
#[derive(Debug)]
pub enum LegacyModConfig {
    Module(LegacyModModule),
    Macro {
        name: String,
        value: UnitValue,
    },
    Transport {
        source: ModTransportSource,
    },
    MidiCc {
        cc: MidiCcNumber,
        channel: ModMidiChannelSelection,
    },
    AudioTap {
        source: LegacyModAudioTap,
    },
    Target {
        target: LegacyModTarget,
        amount: TargetRelativeDepth,
        combine: ModCombine,
    },
}
#[derive(Debug)]
#[must_use]
pub struct LegacyPooledModNode {
    key: LegacyModNodeKey,
    raw: String,
    description: String,
    position: Option<CanvasPosition>,
    config: LegacyModConfig,
    fields: Vec<LegacyModField>,
}
impl LegacyPooledModNode {
    pub const fn key(&self) -> LegacyModNodeKey {
        self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn position(&self) -> Option<CanvasPosition> {
        self.position
    }
    pub fn config(&self) -> &LegacyModConfig {
        &self.config
    }
    pub fn fields(&self) -> &[LegacyModField] {
        &self.fields
    }
}
/// Port text is captured, not descriptor-qualified or rewritten.
#[derive(Debug)]
#[must_use]
pub struct LegacyPooledModConnection {
    from: LegacyModNodeKey,
    from_port: String,
    to: LegacyModNodeKey,
    to_port: String,
    source_index: LegacyModSourceIndex,
}
impl LegacyPooledModConnection {
    pub const fn from(&self) -> LegacyModNodeKey {
        self.from
    }
    pub fn from_port(&self) -> &str {
        &self.from_port
    }
    pub const fn to(&self) -> LegacyModNodeKey {
        self.to
    }
    pub fn to_port(&self) -> &str {
        &self.to_port
    }
    pub const fn source_index(&self) -> LegacyModSourceIndex {
        self.source_index
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyPooledModGraph {
    key: LegacyModGraphKey,
    raw: String,
    source_index: LegacyModSourceIndex,
    name: String,
    description: String,
    color: Option<ProjectColor>,
    scope: ModGridScope,
    assigned_tracks: Vec<LegacyTrackKey>,
    nodes: BTreeMap<LegacyModNodeKey, LegacyPooledModNode>,
    connections: Vec<LegacyPooledModConnection>,
    fields: Vec<LegacyModField>,
}
impl LegacyPooledModGraph {
    pub const fn key(&self) -> LegacyModGraphKey {
        self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn source_index(&self) -> LegacyModSourceIndex {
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
    pub const fn scope(&self) -> ModGridScope {
        self.scope
    }
    pub fn assigned_tracks(&self) -> &[LegacyTrackKey] {
        &self.assigned_tracks
    }
    pub fn nodes(&self) -> &BTreeMap<LegacyModNodeKey, LegacyPooledModNode> {
        &self.nodes
    }
    pub fn connections(&self) -> &[LegacyPooledModConnection] {
        &self.connections
    }
    pub fn fields(&self) -> &[LegacyModField] {
        &self.fields
    }
}
/// Owns source bytes and checked local shape, never a canonical project or source.
/// ```compile_fail,E0599
/// use synth_v1_import::authoring::saved_mod_pool::SavedLegacyModPool;
/// fn bypass(pool: &SavedLegacyModPool) { let _ = pool.prepare(); }
/// ```
#[derive(Debug)]
#[must_use]
pub struct SavedLegacyModPool {
    raw: String,
    graphs: Vec<LegacyPooledModGraph>,
}
impl SavedLegacyModPool {
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub fn graphs(&self) -> &[LegacyPooledModGraph] {
        &self.graphs
    }
    pub fn parse(text: &str, limits: LegacyModPoolLimits) -> PoolResult<Self> {
        source::parse(text, limits)
    }
}
