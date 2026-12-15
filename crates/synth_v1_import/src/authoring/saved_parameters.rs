//! Pure bounded preparation of raw legacy parameter objects, before fidelity admission.
pub mod global_effects;

use super::native_parameters::{
    NativeParameterError, convert_native_parameters, native_parameter_assignment,
};
use crate::legacy_json::{parse_legacy_parameter_scalar, parse_legacy_scalar};
use serde::{
    Serialize, Serializer,
    de::{self, DeserializeSeed, MapAccess, Visitor},
    ser::{SerializeMap, SerializeSeq},
};
use serde_json::{Value, value::RawValue};
use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
};
use synth_core::{
    ModuleDescriptor, ModuleParam, ParamKind, ParameterDescriptor,
    params::{DelayParam, ModuleType, Param},
};
use synth_project_v2::{graph::NodeDefinition, identity::NodeId};
use thiserror::Error;

pub mod dsp_differences;
pub mod envelope;
pub(crate) mod matrix;
pub mod sampler;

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
quantity!(SavedParameterBytes);
quantity!(SavedParameterCount);
#[derive(Debug, Clone, Copy)]
pub struct SavedParameterLimits {
    pub bytes: SavedParameterBytes,
    pub entries: SavedParameterCount,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyParameterLookup {
    Patch,
    GlobalEffect,
}
#[derive(Clone, Copy)]
enum ParameterContext {
    Patch,
    GlobalEffect,
    ModGrid,
}
impl ParameterContext {
    fn numeric(self, owner: NodeId, key: &str, value: &RawValue) -> Result<f32> {
        if matches!(self, Self::ModGrid) {
            parse_legacy_scalar(value.get())
                .map_err(|_| input(owner, key, "expected a finite representable numeric value"))
        } else {
            numeric(owner, key, value)
        }
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SavedValueEncoding {
    Numeric,
    Boolean,
    Choice,
    LegacyNumericBoolean,
    LegacyNumericInteger,
    LegacyNumericChoice,
}
#[derive(Debug, Clone)]
#[must_use]
pub struct SavedParameterResolution {
    key: String,
    raw: String,
    paths: Vec<String>,
    shadowed_paths: Vec<String>,
    encoding: SavedValueEncoding,
}
impl SavedParameterResolution {
    pub fn key(&self) -> &str {
        &self.key
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub fn paths(&self) -> &[String] {
        &self.paths
    }
    /// Paths from this update subsequently overwritten by a later source key.
    pub fn shadowed_paths(&self) -> &[String] {
        &self.shadowed_paths
    }
    pub const fn encoding(&self) -> SavedValueEncoding {
        self.encoding
    }
}
#[derive(Debug, Clone)]
#[must_use]
pub struct NativeParameterDifference {
    field: String,
    authored: String,
    effective: String,
}
impl NativeParameterDifference {
    pub fn field(&self) -> &str {
        &self.field
    }
    pub fn authored(&self) -> &str {
        &self.authored
    }
    pub fn effective(&self) -> &str {
        &self.effective
    }
}
#[derive(Debug, Error)]
pub enum SavedParameterError {
    #[error("node {owner}: parameter input needs {required:?}, capacity {limit:?}")]
    Bytes {
        owner: NodeId,
        required: SavedParameterBytes,
        limit: SavedParameterBytes,
    },
    #[error("node {owner}: parameter input needs {required:?}, capacity {limit:?}")]
    Entries {
        owner: NodeId,
        required: SavedParameterCount,
        limit: SavedParameterCount,
    },
    #[error("node {owner}: duplicate literal parameter key {key:?}")]
    Duplicate { owner: NodeId, key: String },
    #[error("node {owner}: parameter input failed: {source}")]
    Json {
        owner: NodeId,
        #[source]
        source: serde_json::Error,
    },
    #[error("node {owner}: {field}: {reason}")]
    Input {
        owner: NodeId,
        field: String,
        reason: &'static str,
    },
    #[error("node {owner}: canonical decoding failed at {field}: {source}")]
    Canonical {
        owner: NodeId,
        field: String,
        #[source]
        source: serde_json::Error,
    },
    #[error(transparent)]
    Native(#[from] NativeParameterError),
    #[error("node {owner}: unqualified V1 value fidelity: {differences:?}")]
    Fidelity {
        owner: NodeId,
        differences: Vec<NativeParameterDifference>,
    },
}
type Result<T> = std::result::Result<T, SavedParameterError>;
fn input(owner: NodeId, field: &str, reason: &'static str) -> SavedParameterError {
    SavedParameterError::Input {
        owner,
        field: field.to_owned(),
        reason,
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedNativeParameters {
    entries: BTreeMap<String, Box<RawValue>>,
}
impl SavedNativeParameters {
    /// Parse a legacy parameter object. The preparation entry chooses its
    /// source-specific key and value law. Source lexemes survive
    /// until ordinary canonical decoding; duplicate literal keys cannot vanish.
    pub fn parse(owner: NodeId, text: &str, limits: SavedParameterLimits) -> Result<Self> {
        if text.len() > limits.bytes.get() {
            return Err(SavedParameterError::Bytes {
                owner,
                required: SavedParameterBytes::new(text.len()),
                limit: limits.bytes,
            });
        }
        let mut failure = None;
        let mut deserializer = serde_json::Deserializer::from_str(text);
        let seed = ParameterMapSeed {
            owner,
            limit: limits.entries,
            failure: &mut failure,
        };
        let decoded = seed.deserialize(&mut deserializer);
        let entries = match decoded {
            Ok(entries) => entries,
            Err(source) => {
                return Err(failure.unwrap_or(SavedParameterError::Json { owner, source }));
            }
        };
        deserializer
            .end()
            .map_err(|source| SavedParameterError::Json { owner, source })?;
        Ok(Self { entries })
    }
}
struct ParameterMapSeed<'a> {
    owner: NodeId,
    limit: SavedParameterCount,
    failure: &'a mut Option<SavedParameterError>,
}
impl<'de> DeserializeSeed<'de> for ParameterMapSeed<'_> {
    type Value = BTreeMap<String, Box<RawValue>>;
    fn deserialize<D: de::Deserializer<'de>>(
        self,
        deserializer: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        deserializer.deserialize_map(self)
    }
}
impl<'de> Visitor<'de> for ParameterMapSeed<'_> {
    type Value = BTreeMap<String, Box<RawValue>>;
    fn expecting(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("a legacy parameter object")
    }
    fn visit_map<A: MapAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut entries = BTreeMap::new();
        while let Some(key) = access.next_key::<String>()? {
            if entries.contains_key(&key) {
                *self.failure = Some(SavedParameterError::Duplicate {
                    owner: self.owner,
                    key,
                });
                return Err(de::Error::custom("duplicate literal parameter key"));
            }
            let required = SavedParameterCount::new(
                entries
                    .len()
                    .checked_add(1)
                    .ok_or_else(|| de::Error::custom("parameter count overflow"))?,
            );
            if required > self.limit {
                *self.failure = Some(SavedParameterError::Entries {
                    owner: self.owner,
                    required,
                    limit: self.limit,
                });
                return Err(de::Error::custom("parameter entry capacity exceeded"));
            }
            entries.insert(key, access.next_value()?);
        }
        Ok(entries)
    }
}
/// A draft retains authored values even when the V1 effective state differs.
/// It is not an admitted conversion or publication capability.
#[derive(Debug, Clone)]
#[must_use]
pub struct SavedNativeParameterDraft {
    owner: NodeId,
    module: ModuleType,
    definition: NodeDefinition,
    resolutions: Vec<SavedParameterResolution>,
    defaulted: Vec<String>,
}
impl SavedNativeParameterDraft {
    pub const fn definition(&self) -> &NodeDefinition {
        &self.definition
    }
    pub fn resolutions(&self) -> &[SavedParameterResolution] {
        &self.resolutions
    }
    pub fn defaulted_fields(&self) -> &[String] {
        &self.defaulted
    }
    /// The host supplies a complete snapshot from its actual private V1 load.
    /// Only exact canonical agreement returns an admitted value boundary.
    pub fn admit(&self, effective: &[Param]) -> Result<AdmittedSavedNativeParameters> {
        let effective = convert_native_parameters(self.owner, self.module, effective)?;
        self.check_definition(effective)?;
        Ok(AdmittedSavedNativeParameters(self.clone()))
    }
    fn check_definition(&self, effective: NodeDefinition) -> Result<()> {
        let authored =
            serde_json::to_value(&self.definition).map_err(|source| SavedParameterError::Json {
                owner: self.owner,
                source,
            })?;
        let effective =
            serde_json::to_value(effective).map_err(|source| SavedParameterError::Json {
                owner: self.owner,
                source,
            })?;
        let mut differences = Vec::new();
        differences_at(self.owner, "", &authored, &effective, &mut differences)?;
        if !differences.is_empty() {
            return Err(SavedParameterError::Fidelity {
                owner: self.owner,
                differences,
            });
        }
        Ok(())
    }
}
#[derive(Debug)]
#[must_use]
pub struct AdmittedSavedNativeParameters(SavedNativeParameterDraft);
impl AdmittedSavedNativeParameters {
    pub const fn definition(&self) -> &NodeDefinition {
        self.0.definition()
    }
    pub fn resolutions(&self) -> &[SavedParameterResolution] {
        self.0.resolutions()
    }
    pub fn defaulted_fields(&self) -> &[String] {
        self.0.defaulted_fields()
    }
    pub fn into_definition(self) -> NodeDefinition {
        self.0.definition
    }
}
fn differences_at(
    owner: NodeId,
    path: &str,
    authored: &Value,
    effective: &Value,
    differences: &mut Vec<NativeParameterDifference>,
) -> Result<()> {
    match (authored, effective) {
        (Value::Object(left), Value::Object(right)) if left.keys().eq(right.keys()) => {
            for (key, value) in left {
                let other = right
                    .get(key)
                    .ok_or_else(|| input(owner, path, "effective configuration shape differs"))?;
                differences_at(owner, &format!("{path}/{key}"), value, other, differences)?;
            }
        }
        (Value::Array(left), Value::Array(right)) if left.len() == right.len() => {
            for (index, (value, other)) in left.iter().zip(right).enumerate() {
                differences_at(owner, &format!("{path}/{index}"), value, other, differences)?;
            }
        }
        _ => {
            let left = serde_json::to_string(authored)
                .map_err(|source| SavedParameterError::Json { owner, source })?;
            let right = serde_json::to_string(effective)
                .map_err(|source| SavedParameterError::Json { owner, source })?;
            if left != right {
                differences.push(NativeParameterDifference {
                    field: path.to_owned(),
                    authored: left,
                    effective: right,
                });
            }
        }
    }
    Ok(())
}
#[derive(Debug)]
enum RawTree {
    Leaf(Box<RawValue>),
    Array(Vec<Self>),
    Object(BTreeMap<String, Self>),
}
impl RawTree {
    fn from_value(owner: NodeId, value: Value) -> Result<Self> {
        Ok(match value {
            Value::Array(values) => Self::Array(
                values
                    .into_iter()
                    .map(|value| Self::from_value(owner, value))
                    .collect::<Result<_>>()?,
            ),
            Value::Object(values) => Self::Object(
                values
                    .into_iter()
                    .map(|(key, value)| Ok((key, Self::from_value(owner, value)?)))
                    .collect::<Result<_>>()?,
            ),
            value => Self::Leaf(
                serde_json::value::to_raw_value(&value)
                    .map_err(|source| SavedParameterError::Json { owner, source })?,
            ),
        })
    }
    fn pointer_mut(&mut self, path: &str) -> Option<&mut Self> {
        let mut current = self;
        for token in path.strip_prefix('/')?.split('/') {
            current = match current {
                Self::Object(values) => values.get_mut(token)?,
                Self::Array(values) => values.get_mut(token.parse::<usize>().ok()?)?,
                Self::Leaf(_) => return None,
            };
        }
        Some(current)
    }
}
impl Serialize for RawTree {
    fn serialize<S: Serializer>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Self::Leaf(value) => value.serialize(serializer),
            Self::Array(values) => {
                let mut out = serializer.serialize_seq(Some(values.len()))?;
                for value in values {
                    out.serialize_element(value)?;
                }
                out.end()
            }
            Self::Object(values) => {
                let mut out = serializer.serialize_map(Some(values.len()))?;
                for (key, value) in values {
                    out.serialize_entry(key, value)?;
                }
                out.end()
            }
        }
    }
}
fn decode(owner: NodeId, tree: &RawTree) -> Result<NodeDefinition> {
    let text = serde_json::to_string(tree)
        .map_err(|source| SavedParameterError::Json { owner, source })?;
    let mut deserializer = serde_json::Deserializer::from_str(&text);
    let definition = serde_path_to_error::deserialize(&mut deserializer).map_err(|error| {
        SavedParameterError::Canonical {
            owner,
            field: error.path().to_string(),
            source: error.into_inner(),
        }
    })?;
    deserializer
        .end()
        .map_err(|source| SavedParameterError::Json { owner, source })?;
    Ok(definition)
}
fn raw(owner: NodeId, text: String) -> Result<Box<RawValue>> {
    RawValue::from_string(text).map_err(|source| SavedParameterError::Json { owner, source })
}
fn numeric(owner: NodeId, key: &str, value: &RawValue) -> Result<f32> {
    parse_legacy_parameter_scalar(value.get())
        .map_err(|_| input(owner, key, "expected a finite representable numeric value"))
}
/// Exact mathematical integrality before a choice index can narrow to f32.
fn integral_token(text: &str) -> bool {
    let unsigned = text.strip_prefix('-').unwrap_or(text);
    let (mantissa, exponent) = unsigned.split_once(['e', 'E']).unwrap_or((unsigned, "0"));
    if mantissa.bytes().all(|byte| matches!(byte, b'0' | b'.')) {
        return true;
    }
    let Ok(exponent) = exponent.parse::<i128>() else {
        return false;
    };
    let fraction = mantissa
        .split_once('.')
        .map_or(0, |(_, fraction)| fraction.len());
    let Ok(fraction) = i128::try_from(fraction) else {
        return false;
    };
    let Some(scale) = exponent.checked_sub(fraction) else {
        return false;
    };
    if scale >= 0 {
        return true;
    }
    let trailing = mantissa
        .bytes()
        .rev()
        .filter(|byte| *byte != b'.')
        .take_while(|byte| *byte == b'0')
        .count();
    let (Ok(trailing), Some(required)) = (i128::try_from(trailing), scale.checked_neg()) else {
        return false;
    };
    trailing >= required
}
fn targets(owner: NodeId, module: ModuleType, parameter: Param) -> Result<Vec<String>> {
    let parameters =
        if let (ModuleType::Delay, Param::Delay(DelayParam::Time(value))) = (module, parameter) {
            vec![
                Param::Delay(DelayParam::TimeLeft(value)),
                Param::Delay(DelayParam::TimeRight(value)),
            ]
        } else {
            vec![parameter]
        };
    parameters
        .into_iter()
        .map(|parameter| Ok(native_parameter_assignment(owner, module, parameter)?.0))
        .collect()
}
fn value(
    owner: NodeId,
    module: ModuleType,
    key: &str,
    descriptor: &ParameterDescriptor,
    source: &RawValue,
    context: ParameterContext,
) -> Result<(Box<RawValue>, SavedValueEncoding)> {
    match descriptor.id.kind() {
        ParamKind::Continuous => {
            context.numeric(owner, key, source)?;
            Ok((source.to_owned(), SavedValueEncoding::Numeric))
        }
        ParamKind::Bool => {
            if matches!(source.get(), "true" | "false") {
                return Ok((source.to_owned(), SavedValueEncoding::Boolean));
            }
            let boolean = context.numeric(owner, key, source)? > 0.5;
            Ok((
                raw(owner, boolean.to_string())?,
                SavedValueEncoding::LegacyNumericBoolean,
            ))
        }
        ParamKind::Integer => {
            context.numeric(owner, key, source)?;
            let token = source.get();
            if !token.contains(['.', 'e', 'E']) && token != "-0" {
                return Ok((source.to_owned(), SavedValueEncoding::Numeric));
            }
            let rounded = context.numeric(owner, key, source)?.round();
            let token = if rounded == 0.0 {
                "0".to_owned()
            } else {
                format!("{rounded:.0}")
            };
            Ok((raw(owner, token)?, SavedValueEncoding::LegacyNumericInteger))
        }
        ParamKind::Enum => {
            let choices = descriptor
                .choices
                .as_ref()
                .ok_or_else(|| input(owner, key, "missing source choice declaration"))?;
            let (index, encoding) = if source.get().starts_with('"') {
                let text: String = serde_json::from_str(source.get())
                    .map_err(|source| SavedParameterError::Json { owner, source })?;
                (
                    choices
                        .iter()
                        .position(|choice| choice.id == text)
                        .ok_or_else(|| input(owner, key, "unknown choice ID"))?,
                    SavedValueEncoding::Choice,
                )
            } else {
                let number = context.numeric(owner, key, source)?;
                if number < 0.0 || !integral_token(source.get()) {
                    return Err(input(
                        owner,
                        key,
                        "legacy choice index must be nonnegative and integral",
                    ));
                }
                let index = if number == 0.0 {
                    0
                } else {
                    format!("{number:.0}")
                        .parse::<usize>()
                        .map_err(|_| input(owner, key, "choice index is unrepresentable"))?
                };
                if index >= choices.len() {
                    return Err(input(
                        owner,
                        key,
                        "choice index is outside the declared choices",
                    ));
                }
                (index, SavedValueEncoding::LegacyNumericChoice)
            };
            let ordinal = u16::try_from(index)
                .map_err(|_| input(owner, key, "choice count is unrepresentable"))?;
            let (_, encoded) = native_parameter_assignment(
                owner,
                module,
                descriptor.id.with_f32(f32::from(ordinal)),
            )?;
            Ok((
                serde_json::value::to_raw_value(&encoded)
                    .map_err(|source| SavedParameterError::Json { owner, source })?,
                encoding,
            ))
        }
        ParamKind::Reference => Err(input(
            owner,
            key,
            "reference parameter needs explicit binding",
        )),
    }
}
/// Prepare authored parameters without replacing them by a saturated V1 state.
/// The caller must separately admit against its actual complete V1 load result.
pub fn prepare_saved_native_parameters(
    owner: NodeId,
    module: ModuleType,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
    lookup: LegacyParameterLookup,
) -> Result<SavedNativeParameterDraft> {
    if lookup == LegacyParameterLookup::GlobalEffect && !module.is_effect() {
        return Err(input(owner, "module", "global entry is not an effect"));
    }
    let definition = convert_native_parameters(owner, module, constructor)?;
    prepare_definition(
        owner,
        module,
        constructor,
        descriptor,
        saved,
        match lookup {
            LegacyParameterLookup::Patch => ParameterContext::Patch,
            LegacyParameterLookup::GlobalEffect => ParameterContext::GlobalEffect,
        },
        definition,
    )
}
/// Prepare a saved Mod Grid voice module's numeric, exact-type-id parameters.
/// Unqualified kinds and discrete encodings refuse; this does not reconstruct
/// a grid, resolve its host seed or qualify any runtime routing. The caller must
/// separately admit against the complete actual V1 load result.
pub fn prepare_saved_mod_grid_parameters(
    owner: NodeId,
    module: ModuleType,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
) -> Result<SavedNativeParameterDraft> {
    if module.is_effect() {
        return Err(input(
            owner,
            "module",
            "Mod Grid entry is not a voice module",
        ));
    }
    for (key, source) in &saved.entries {
        ParameterContext::ModGrid.numeric(owner, key, source)?;
    }
    let definition = convert_native_parameters(owner, module, constructor)?;
    prepare_definition(
        owner,
        module,
        constructor,
        descriptor,
        saved,
        ParameterContext::ModGrid,
        definition,
    )
}
fn prepare_definition(
    owner: NodeId,
    module: ModuleType,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
    lookup: ParameterContext,
    definition: NodeDefinition,
) -> Result<SavedNativeParameterDraft> {
    let initial = serde_json::to_value(&definition)
        .map_err(|source| SavedParameterError::Json { owner, source })?;
    // An externally tagged NodeDefinition has exactly one structural variant.
    let variant = initial
        .as_object()
        .filter(|fields| fields.len() == 1)
        .and_then(|fields| fields.keys().next())
        .cloned()
        .ok_or_else(|| {
            input(
                owner,
                "module",
                "canonical configuration has no unique variant",
            )
        })?;
    let mut tree = RawTree::from_value(owner, initial)?;
    let mut defaulted = constructor
        .iter()
        .map(|parameter| Ok(native_parameter_assignment(owner, module, *parameter)?.0))
        .collect::<Result<BTreeSet<_>>>()?;
    let mut last = BTreeMap::<String, usize>::new();
    let mut resolutions = Vec::<SavedParameterResolution>::new();
    for (key, source) in &saved.entries {
        let declaration = match lookup {
            ParameterContext::Patch => descriptor.find_parameter(key),
            ParameterContext::GlobalEffect | ParameterContext::ModGrid => descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.type_id == *key),
        }
        .ok_or_else(|| {
            input(
                owner,
                key,
                "unknown saved parameter key in this lookup context",
            )
        })?;
        let paths = targets(owner, module, declaration.id)?;
        let (replacement, encoding) = value(owner, module, key, declaration, source, lookup)?;
        for path in &paths {
            let complete = format!("/{variant}{path}");
            let target = tree
                .pointer_mut(&complete)
                .ok_or_else(|| input(owner, key, "canonical target field is absent"))?;
            *target = RawTree::Leaf(replacement.clone());
        }
        // Validate every source update, including one later shadowed by an alias.
        // Keep raw tokens in the tree so exact decimal boundaries remain visible.
        let _validated_candidate = decode(owner, &tree)?;
        if declaration.id.kind() == ParamKind::Continuous {
            // Original lexemes have passed native domain checks above. Only now
            // apply this source context's actual f32 decoder, retaining raw receipts.
            let projected = lookup.numeric(owner, key, source)?;
            let encoded = serde_json::to_string(&projected)
                .map_err(|source| SavedParameterError::Json { owner, source })?;
            let replacement = raw(owner, encoded)?;
            for path in &paths {
                let complete = format!("/{variant}{path}");
                let target = tree
                    .pointer_mut(&complete)
                    .ok_or_else(|| input(owner, key, "canonical target field is absent"))?;
                *target = RawTree::Leaf(replacement.clone());
            }
        }
        for path in &paths {
            let was_defaulted = defaulted.remove(path);
            if !was_defaulted && !last.contains_key(path) {
                return Err(input(
                    owner,
                    key,
                    "target lacks a constructor value or earlier update",
                ));
            }
            if let Some(previous) = last.insert(path.clone(), resolutions.len()) {
                resolutions
                    .get_mut(previous)
                    .ok_or_else(|| input(owner, key, "inconsistent source update ledger"))?
                    .shadowed_paths
                    .push(path.clone());
            }
        }
        resolutions.push(SavedParameterResolution {
            key: key.clone(),
            raw: source.get().to_owned(),
            paths,
            shadowed_paths: Vec::new(),
            encoding,
        });
    }
    Ok(SavedNativeParameterDraft {
        owner,
        module,
        definition: decode(owner, &tree)?,
        resolutions,
        defaulted: defaulted.into_iter().collect(),
    })
}
