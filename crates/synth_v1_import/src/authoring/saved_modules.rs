//! Whole legacy ModuleState declarations with explicit temporary source bindings.
//! No graph edges, persistent legacy IDs, allocation authority or publication.
use super::saved_parameters::{
    AdmittedSavedNativeParameters, LegacyParameterLookup, SavedNativeParameterDraft,
    SavedNativeParameters, SavedParameterBytes, SavedParameterCount, SavedParameterError,
    SavedParameterLimits, prepare_saved_native_parameters,
};
use serde::{
    Deserialize, Deserializer,
    de::{self, DeserializeSeed, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};
use synth_core::{
    ModuleDescriptor,
    params::{ModuleType, Param},
};
use synth_project_v2::{
    editor::{CanvasPosition, NodeLayout},
    graph::GraphNode,
    identity::{GraphId, NodeId},
};
use thiserror::Error;

/// Temporary exact source address, never a canonical persistent reference.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct SavedModuleSourceKey(String);
impl SavedModuleSourceKey {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}
impl TryFrom<String> for SavedModuleSourceKey {
    type Error = SavedModuleError;
    fn try_from(value: String) -> Result<Self> {
        if value.is_empty() {
            return Err(SavedModuleError::EmptySourceKey);
        }
        Ok(Self(value))
    }
}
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
quantity!(SavedModuleBytes);
quantity!(SavedModuleCount);
#[derive(Debug, Clone, Copy)]
pub struct SavedModuleLimits {
    pub bytes: SavedModuleBytes,
    pub modules: SavedModuleCount,
    pub parameters: SavedParameterLimits,
}
/// Trusted host context. IDs must come from the caller's allocation/binding
/// service, and constructor/descriptor data from its actual private V1 objects.
#[derive(Debug, Clone)]
pub struct SavedNativeModuleContext {
    pub source: SavedModuleSourceKey,
    pub node: NodeId,
    pub kind: ModuleType,
    pub constructor: Vec<Param>,
    pub descriptor: ModuleDescriptor,
}
#[derive(Debug, Clone)]
pub struct SavedNativeModuleEffective {
    pub node: NodeId,
    pub parameters: Vec<Param>,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DefaultedModuleField {
    Description,
    Parameters,
    Scripts,
}
#[derive(Debug, Error)]
pub enum SavedModuleError {
    #[error("legacy module source key is empty")]
    EmptySourceKey,
    #[error("graph {graph}: module input needs {required:?}, capacity {limit:?}")]
    Bytes {
        graph: GraphId,
        required: SavedModuleBytes,
        limit: SavedModuleBytes,
    },
    #[error("graph {graph}: module input needs {required:?}, capacity {limit:?}")]
    Count {
        graph: GraphId,
        required: SavedModuleCount,
        limit: SavedModuleCount,
    },
    #[error("graph {graph}: module input failed at {field}: {source}")]
    Json {
        graph: GraphId,
        field: String,
        #[source]
        source: serde_json::Error,
    },
    #[error("graph {graph}: {field}: {reason}")]
    Input {
        graph: GraphId,
        field: String,
        reason: &'static str,
    },
    #[error("graph {graph}: module {key:?} scripts must be an empty object: {source}")]
    Scripts {
        graph: GraphId,
        key: SavedModuleSourceKey,
        #[source]
        source: SavedParameterError,
    },
    #[error(transparent)]
    Parameters(#[from] SavedParameterError),
}
type Result<T> = std::result::Result<T, SavedModuleError>;
fn input(graph: GraphId, field: String, reason: &'static str) -> SavedModuleError {
    SavedModuleError::Input {
        graph,
        field,
        reason,
    }
}
#[derive(Debug, Clone)]
pub(crate) struct SavedModuleHeader {
    pub(crate) source: SavedModuleSourceKey,
    pub(crate) node: NodeId,
    pub(crate) kind: ModuleType,
    pub(crate) description: String,
    pub(crate) position: CanvasPosition,
    pub(crate) defaulted: Vec<DefaultedModuleField>,
}
pub(crate) struct SavedModuleInput {
    pub(crate) header: SavedModuleHeader,
    pub(crate) parameters: SavedNativeParameters,
}
/// Bounded raw module array. Object/value lexemes are retained until decoding.
#[derive(Debug)]
#[must_use]
pub struct SavedNativeModules {
    graph: GraphId,
    modules: Vec<Box<RawValue>>,
    limits: SavedModuleLimits,
}
impl SavedNativeModules {
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub(crate) fn declarations(&self) -> Result<Vec<(SavedModuleSourceKey, ModuleType)>> {
        self.modules
            .iter()
            .enumerate()
            .map(|(index, raw)| {
                let module = decode_module(self.graph, index, raw)?;
                Ok((
                    SavedModuleSourceKey::try_from(module.id)?,
                    module.module_type,
                ))
            })
            .collect()
    }
    pub(crate) fn filtered(
        &self,
        graph: GraphId,
        keep: impl Fn(ModuleType) -> bool,
    ) -> Result<Self> {
        let mut modules = Vec::new();
        for (index, raw) in self.modules.iter().enumerate() {
            if keep(decode_module(self.graph, index, raw)?.module_type) {
                modules.push(raw.clone());
            }
        }
        Ok(Self {
            graph,
            modules,
            limits: self.limits,
        })
    }
    pub fn parse(graph: GraphId, text: &str, limits: SavedModuleLimits) -> Result<Self> {
        if text.len() > limits.bytes.get() {
            return Err(SavedModuleError::Bytes {
                graph,
                required: SavedModuleBytes::new(text.len()),
                limit: limits.bytes,
            });
        }
        let mut failure = None;
        let mut deserializer = serde_json::Deserializer::from_str(text);
        let decoded = ModuleArraySeed {
            graph,
            limit: limits.modules,
            failure: &mut failure,
        }
        .deserialize(&mut deserializer);
        let modules = decoded.map_err(|source| {
            failure.unwrap_or(SavedModuleError::Json {
                graph,
                field: "modules".to_owned(),
                source,
            })
        })?;
        deserializer
            .end()
            .map_err(|source| SavedModuleError::Json {
                graph,
                field: "modules".to_owned(),
                source,
            })?;
        Ok(Self {
            graph,
            modules,
            limits,
        })
    }
    /// Pure whole-batch preparation. Missing/extra/duplicate explicit bindings
    /// refuse; no source prefix or declaration position is interpreted as ID.
    pub fn prepare(
        &self,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<SavedNativeModuleBatchDraft> {
        let modules = self.prepare_with(contexts, |input, context| -> Result<_> {
            let parameters = prepare_saved_native_parameters(
                context.node,
                context.kind,
                &context.constructor,
                &context.descriptor,
                &input.parameters,
                LegacyParameterLookup::Patch,
            )?;
            let header = input.header;
            Ok(SavedNativeModuleDraft {
                source: header.source,
                node: header.node,
                kind: header.kind,
                description: header.description,
                position: header.position,
                parameters,
                defaulted: header.defaulted,
            })
        })?;
        Ok(SavedNativeModuleBatchDraft {
            graph: self.graph,
            modules,
        })
    }
    pub(crate) fn prepare_with<T, E>(
        &self,
        contexts: &[SavedNativeModuleContext],
        mut prepare: impl FnMut(
            SavedModuleInput,
            &SavedNativeModuleContext,
        ) -> std::result::Result<T, E>,
    ) -> std::result::Result<Vec<T>, E>
    where
        E: From<SavedModuleError>,
    {
        let mut bindings = BTreeMap::new();
        let mut nodes = BTreeSet::new();
        for context in contexts {
            if bindings.insert(&context.source, context).is_some() {
                return Err(input(
                    self.graph,
                    context.source.as_str().to_owned(),
                    "duplicate source binding",
                )
                .into());
            }
            if !nodes.insert(context.node) {
                return Err(input(
                    self.graph,
                    context.node.to_string(),
                    "canonical node is bound more than once",
                )
                .into());
            }
        }
        let mut seen = BTreeSet::new();
        let mut modules = Vec::new();
        for (index, raw) in self.modules.iter().enumerate() {
            let decoded = decode_module(self.graph, index, raw)?;
            let key = SavedModuleSourceKey::try_from(decoded.id)?;
            if !seen.insert(key.clone()) {
                return Err(input(
                    self.graph,
                    key.as_str().to_owned(),
                    "duplicate source declaration",
                )
                .into());
            }
            let context = bindings.get(&key).ok_or_else(|| {
                input(
                    self.graph,
                    key.as_str().to_owned(),
                    "missing explicit source binding",
                )
            })?;
            if decoded.module_type != context.kind {
                return Err(input(
                    self.graph,
                    key.as_str().to_owned(),
                    "saved kind differs from bound kind",
                )
                .into());
            }
            let mut defaulted = Vec::new();
            let description = match decoded.description {
                OptionalField::Absent => {
                    defaulted.push(DefaultedModuleField::Description);
                    String::new()
                }
                OptionalField::Value(value) => value,
            };
            let parameter_text = match &decoded.parameters {
                OptionalField::Absent => {
                    defaulted.push(DefaultedModuleField::Parameters);
                    "{}"
                }
                OptionalField::Value(value) => value.get(),
            };
            let script_text = match &decoded.scripts {
                OptionalField::Absent => {
                    defaulted.push(DefaultedModuleField::Scripts);
                    "{}"
                }
                OptionalField::Value(value) => value.get(),
            };
            let _empty_scripts = SavedNativeParameters::parse(
                context.node,
                script_text,
                SavedParameterLimits {
                    bytes: SavedParameterBytes::new(self.limits.bytes.get()),
                    entries: SavedParameterCount::new(0),
                },
            )
            .map_err(|source| SavedModuleError::Scripts {
                graph: self.graph,
                key: key.clone(),
                source,
            })?;
            let saved =
                SavedNativeParameters::parse(context.node, parameter_text, self.limits.parameters)
                    .map_err(SavedModuleError::from)?;
            let module = prepare(
                SavedModuleInput {
                    header: SavedModuleHeader {
                        source: key,
                        node: context.node,
                        kind: context.kind,
                        description,
                        position: decoded.position,
                        defaulted,
                    },
                    parameters: saved,
                },
                context,
            )?;
            modules.push((context.node, module));
        }
        if let Some(key) = bindings.keys().find(|key| !seen.contains(*key)) {
            return Err(input(self.graph, key.as_str().to_owned(), "unused source binding").into());
        }
        modules.sort_by_key(|(node, _)| *node);
        Ok(modules.into_iter().map(|(_, module)| module).collect())
    }
}
fn decode_module(graph: GraphId, index: usize, raw: &RawValue) -> Result<ModuleState> {
    if !raw.get().starts_with('{') {
        return Err(input(
            graph,
            format!("modules[{index}]"),
            "ModuleState must be a JSON object",
        ));
    }
    let mut deserializer = serde_json::Deserializer::from_str(raw.get());
    let decoded = serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        SavedModuleError::Json {
            graph,
            field: format!("modules[{index}].{}", error.path()),
            source: error.into_inner(),
        }
    })?;
    deserializer
        .end()
        .map_err(|source| SavedModuleError::Json {
            graph,
            field: format!("modules[{index}]"),
            source,
        })?;
    Ok(decoded)
}
struct ModuleArraySeed<'a> {
    graph: GraphId,
    limit: SavedModuleCount,
    failure: &'a mut Option<SavedModuleError>,
}
impl<'de> DeserializeSeed<'de> for ModuleArraySeed<'_> {
    type Value = Vec<Box<RawValue>>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        deserializer.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for ModuleArraySeed<'_> {
    type Value = Vec<Box<RawValue>>;
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a legacy ModuleState array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut modules = Vec::new();
        loop {
            let seed = ModuleSeed {
                graph: self.graph,
                limit: self.limit,
                count: modules.len(),
                failure: self.failure,
            };
            let Some(module) = access.next_element_seed(seed)? else {
                break;
            };
            modules.push(module);
        }
        Ok(modules)
    }
}
struct ModuleSeed<'a> {
    graph: GraphId,
    limit: SavedModuleCount,
    count: usize,
    failure: &'a mut Option<SavedModuleError>,
}
impl<'de> DeserializeSeed<'de> for ModuleSeed<'_> {
    type Value = Box<RawValue>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = SavedModuleCount::new(
            self.count
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("module count overflow"))?,
        );
        if required > self.limit {
            *self.failure = Some(SavedModuleError::Count {
                graph: self.graph,
                required,
                limit: self.limit,
            });
            return Err(de::Error::custom("module capacity exceeded"));
        }
        Box::<RawValue>::deserialize(deserializer)
    }
}
#[derive(Debug, Default)]
pub(crate) enum OptionalField<T> {
    #[default]
    Absent,
    Value(T),
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for OptionalField<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> std::result::Result<Self, D::Error> {
        T::deserialize(deserializer).map(Self::Value)
    }
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct ModuleState {
    id: String,
    #[serde(rename = "type")]
    module_type: ModuleType,
    #[serde(deserialize_with = "object_position")]
    position: CanvasPosition,
    #[serde(default)]
    description: OptionalField<String>,
    #[serde(default)]
    parameters: OptionalField<Box<RawValue>>,
    #[serde(default)]
    scripts: OptionalField<Box<RawValue>>,
}
fn object_position<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> std::result::Result<CanvasPosition, D::Error> {
    let raw = Box::<RawValue>::deserialize(deserializer)?;
    if !raw.get().starts_with('{') {
        return Err(de::Error::custom("module position must be a JSON object"));
    }
    let mut inner = serde_json::Deserializer::from_str(raw.get());
    serde_path_to_error::deserialize(&mut inner).map_err(de::Error::custom)
}
#[derive(Debug, Clone)]
#[must_use]
pub struct SavedNativeModuleDraft {
    source: SavedModuleSourceKey,
    node: NodeId,
    kind: ModuleType,
    description: String,
    position: CanvasPosition,
    parameters: SavedNativeParameterDraft,
    defaulted: Vec<DefaultedModuleField>,
}
impl SavedNativeModuleDraft {
    pub fn source(&self) -> &SavedModuleSourceKey {
        &self.source
    }
    pub const fn node(&self) -> NodeId {
        self.node
    }
    pub const fn kind(&self) -> ModuleType {
        self.kind
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn position(&self) -> CanvasPosition {
        self.position
    }
    pub const fn parameters(&self) -> &SavedNativeParameterDraft {
        &self.parameters
    }
    pub fn defaulted_fields(&self) -> &[DefaultedModuleField] {
        &self.defaulted
    }
}
#[derive(Debug, Clone)]
#[must_use]
pub struct SavedNativeModuleBatchDraft {
    graph: GraphId,
    modules: Vec<SavedNativeModuleDraft>,
}
impl SavedNativeModuleBatchDraft {
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub fn modules(&self) -> &[SavedNativeModuleDraft] {
        &self.modules
    }
    /// Exact whole-batch value agreement, conditional on trusted actual host
    /// snapshots. It does not certify their provenance or admit a whole graph.
    pub fn admit(
        &self,
        effective: &[SavedNativeModuleEffective],
    ) -> Result<AdmittedSavedNativeModules> {
        let expected: BTreeSet<_> = self.modules.iter().map(|module| module.node).collect();
        let mut actual = BTreeMap::new();
        for snapshot in effective {
            if !expected.contains(&snapshot.node) {
                return Err(input(
                    self.graph,
                    snapshot.node.to_string(),
                    "foreign effective snapshot node",
                ));
            }
            if actual.insert(snapshot.node, &snapshot.parameters).is_some() {
                return Err(input(
                    self.graph,
                    snapshot.node.to_string(),
                    "duplicate effective snapshot node",
                ));
            }
        }
        let mut modules = Vec::new();
        for module in &self.modules {
            let snapshot = actual.get(&module.node).ok_or_else(|| {
                input(
                    self.graph,
                    module.node.to_string(),
                    "missing effective snapshot node",
                )
            })?;
            let parameters = module.parameters.admit(snapshot)?;
            modules.push(AdmittedModule {
                draft: module.clone(),
                parameters,
            });
        }
        Ok(AdmittedSavedNativeModules {
            graph: self.graph,
            modules,
        })
    }
}
#[derive(Debug)]
struct AdmittedModule {
    draft: SavedNativeModuleDraft,
    parameters: AdmittedSavedNativeParameters,
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedSavedNativeModules {
    graph: GraphId,
    modules: Vec<AdmittedModule>,
}
impl AdmittedSavedNativeModules {
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    /// Materialize declarations and presentation positions only. The caller must
    /// still resolve graph edges/output and run complete Project validation.
    pub fn into_parts(self) -> (GraphId, Vec<GraphNode>, Vec<NodeLayout>) {
        let mut nodes = Vec::new();
        let mut layouts = Vec::new();
        for module in self.modules {
            nodes.push(GraphNode {
                id: module.draft.node,
                description: module.draft.description,
                definition: module.parameters.into_definition(),
            });
            layouts.push(NodeLayout {
                node: module.draft.node,
                position: module.draft.position,
            });
        }
        (self.graph, nodes, layouts)
    }
}
