//! Embedded project-patch settings and captured voice/channel partitions.
//! Standalone envelopes and native effect audio/publication are separate.
use super::{LegacyModuleIdentityError, LegacyModuleIdentityPlan};
use crate::{
    authoring::{
        revision::{DocumentRevisionOwner, ProjectSnapshot},
        saved_modules::{
            OptionalField, SavedModuleError, SavedModuleSourceKey, SavedNativeModuleContext,
        },
    },
    identity::{InstrumentId, NodeId},
    values::{PreviewOctave, parse_scalar},
};
use serde::{
    Deserialize, Deserializer,
    de::{self, DeserializeSeed, SeqAccess, Visitor},
};
use serde_json::value::RawValue;
use std::{collections::BTreeSet, fmt, sync::Arc};
use thiserror::Error;
#[derive(Debug, Error)]
pub enum LegacyEffectSettingsError {
    #[error("instrument {instrument}: {field}: {reason}")]
    Input {
        instrument: InstrumentId,
        field: String,
        reason: &'static str,
    },
    #[error("instrument {instrument}: settings need {required:?} bytes, limit {limit:?}")]
    Bytes {
        instrument: InstrumentId,
        required: EmbeddedSettingsBytes,
        limit: EmbeddedSettingsBytes,
    },
    #[error("instrument {instrument}: order needs {required:?} entries, limit {limit:?}")]
    OrderCount {
        instrument: InstrumentId,
        required: LegacyEffectOrderCount,
        limit: LegacyEffectOrderCount,
    },
    #[error("instrument {instrument}: settings at {field}: {source}")]
    Json {
        instrument: InstrumentId,
        field: String,
        #[source]
        source: serde_json::Error,
    },
    #[error(transparent)]
    Identity(#[from] LegacyModuleIdentityError),
    #[error(transparent)]
    Source(#[from] SavedModuleError),
}
type Result<T> = std::result::Result<T, LegacyEffectSettingsError>;
fn input(
    instrument: InstrumentId,
    field: impl Into<String>,
    reason: &'static str,
) -> LegacyEffectSettingsError {
    LegacyEffectSettingsError::Input {
        instrument,
        field: field.into(),
        reason,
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
quantity!(EmbeddedSettingsBytes);
quantity!(LegacyEffectOrderCount);
#[derive(Debug, Clone, Copy)]
pub struct EmbeddedSettingsLimits {
    pub bytes: EmbeddedSettingsBytes,
    pub order: LegacyEffectOrderCount,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedSettingField {
    MasterVolume,
    Bpm,
    OctaveOffset,
    GlideTime,
    CanvasSize,
    EffectChainOrder,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EmbeddedSettingDisposition {
    RemovedProjectConstant,
    RemovedCanvasHint,
    PreviewOctave,
    EffectOrder,
}
#[derive(Debug)]
#[must_use]
pub struct EmbeddedSettingResolution {
    field: EmbeddedSettingField,
    raw: String,
    defaulted: bool,
    disposition: EmbeddedSettingDisposition,
}
impl EmbeddedSettingResolution {
    pub const fn field(&self) -> EmbeddedSettingField {
        self.field
    }
    pub fn raw(&self) -> &str {
        &self.raw
    }
    pub const fn defaulted(&self) -> bool {
        self.defaulted
    }
    pub const fn disposition(&self) -> EmbeddedSettingDisposition {
        self.disposition
    }
    pub const fn removal_authority(&self) -> Option<&'static str> {
        match self.field {
            EmbeddedSettingField::Bpm => Some("STATE-0034"),
            EmbeddedSettingField::MasterVolume | EmbeddedSettingField::GlideTime => {
                Some("STATE-0035")
            }
            EmbeddedSettingField::CanvasSize => Some("ADR-0018/0B-19"),
            _ => None,
        }
    }
}
#[derive(Debug)]
#[must_use]
pub struct SavedEmbeddedPatchSettings {
    instrument: InstrumentId,
    preview: PreviewOctave,
    order: Vec<SavedModuleSourceKey>,
    report: Vec<EmbeddedSettingResolution>,
    whole_defaulted: bool,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawSettings {
    #[serde(default)]
    master_volume: OptionalField<Box<RawValue>>,
    #[serde(default)]
    bpm: OptionalField<Box<RawValue>>,
    #[serde(default)]
    octave_offset: OptionalField<Box<RawValue>>,
    #[serde(default)]
    glide_time: OptionalField<Box<RawValue>>,
    #[serde(default)]
    canvas_size: OptionalField<Box<RawValue>>,
    #[serde(default)]
    effect_chain_order: OptionalField<Box<RawValue>>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCanvas {
    width: Box<RawValue>,
    height: Box<RawValue>,
}
fn scalar(instrument: InstrumentId, field: &str, text: &str) -> Result<()> {
    parse_scalar(text).map(|_| ()).map_err(|_| {
        input(
            instrument,
            field,
            "expected finite representable legacy scalar",
        )
    })
}
fn decode<T: serde::de::DeserializeOwned>(
    instrument: InstrumentId,
    text: &str,
    field: &str,
) -> Result<T> {
    let mut de = serde_json::Deserializer::from_str(text);
    let value = serde_path_to_error::deserialize(&mut de).map_err(|error| {
        LegacyEffectSettingsError::Json {
            instrument,
            field: format!("{field}.{}", error.path()),
            source: error.into_inner(),
        }
    })?;
    de.end().map_err(|source| LegacyEffectSettingsError::Json {
        instrument,
        field: field.into(),
        source,
    })?;
    Ok(value)
}
fn object<T: serde::de::DeserializeOwned>(
    instrument: InstrumentId,
    text: &str,
    field: &str,
) -> Result<T> {
    if !text.trim_start().starts_with('{') {
        return Err(input(instrument, field, "expected a JSON object"));
    }
    decode(instrument, text, field)
}
impl SavedEmbeddedPatchSettings {
    /// None means an absent whole object, not explicit JSON null. This reader
    /// implements only embedded project-patch ownership/removal dispositions.
    pub fn parse(
        instrument: InstrumentId,
        text: Option<&str>,
        limits: EmbeddedSettingsLimits,
    ) -> Result<Self> {
        if let Some(text) = text
            && text.len() > limits.bytes.get()
        {
            return Err(LegacyEffectSettingsError::Bytes {
                instrument,
                required: EmbeddedSettingsBytes::new(text.len()),
                limit: limits.bytes,
            });
        }
        let raw: RawSettings = object(instrument, text.unwrap_or("{}"), "settings")?;
        let fields = [
            (
                EmbeddedSettingField::MasterVolume,
                raw.master_volume,
                "0.8",
                EmbeddedSettingDisposition::RemovedProjectConstant,
            ),
            (
                EmbeddedSettingField::Bpm,
                raw.bpm,
                if text.is_none() { "120.0" } else { "null" },
                EmbeddedSettingDisposition::RemovedProjectConstant,
            ),
            (
                EmbeddedSettingField::OctaveOffset,
                raw.octave_offset,
                "0",
                EmbeddedSettingDisposition::PreviewOctave,
            ),
            (
                EmbeddedSettingField::GlideTime,
                raw.glide_time,
                "0.0",
                EmbeddedSettingDisposition::RemovedProjectConstant,
            ),
            (
                EmbeddedSettingField::CanvasSize,
                raw.canvas_size,
                "null",
                EmbeddedSettingDisposition::RemovedCanvasHint,
            ),
            (
                EmbeddedSettingField::EffectChainOrder,
                raw.effect_chain_order,
                "[]",
                EmbeddedSettingDisposition::EffectOrder,
            ),
        ];
        let mut report = Vec::new();
        let mut preview = PreviewOctave::new(0);
        let mut order = Vec::new();
        for (field, value, default, disposition) in fields {
            let (defaulted, raw) = match value {
                OptionalField::Absent => (true, default.to_owned()),
                OptionalField::Value(value) => (false, value.get().to_owned()),
            };
            match field {
                EmbeddedSettingField::MasterVolume => scalar(instrument, "master_volume", &raw)?,
                EmbeddedSettingField::Bpm => {
                    if raw != "null" {
                        scalar(instrument, "bpm", &raw)?;
                    }
                }
                EmbeddedSettingField::GlideTime => scalar(instrument, "glide_time", &raw)?,
                EmbeddedSettingField::OctaveOffset => {
                    preview = PreviewOctave::new(decode::<i32>(instrument, &raw, "octave_offset")?)
                }
                EmbeddedSettingField::CanvasSize => {
                    if raw != "null" {
                        let canvas: RawCanvas = object(instrument, &raw, "canvas_size")?;
                        scalar(instrument, "canvas_size.width", canvas.width.get())?;
                        scalar(instrument, "canvas_size.height", canvas.height.get())?;
                    }
                }
                EmbeddedSettingField::EffectChainOrder => {
                    let mut failure = None;
                    let mut de = serde_json::Deserializer::from_str(&raw);
                    let decoded = OrderSeed {
                        instrument,
                        limit: limits.order,
                        failure: &mut failure,
                    }
                    .deserialize(&mut de);
                    order = decoded.map_err(|source| {
                        failure.unwrap_or(LegacyEffectSettingsError::Json {
                            instrument,
                            field: "effect_chain_order".into(),
                            source,
                        })
                    })?;
                    de.end().map_err(|source| LegacyEffectSettingsError::Json {
                        instrument,
                        field: "effect_chain_order".into(),
                        source,
                    })?;
                }
            }
            report.push(EmbeddedSettingResolution {
                field,
                raw,
                defaulted,
                disposition,
            });
        }
        Ok(Self {
            instrument,
            preview,
            order,
            report,
            whole_defaulted: text.is_none(),
        })
    }
    pub const fn instrument(&self) -> InstrumentId {
        self.instrument
    }
    pub const fn preview_octave(&self) -> PreviewOctave {
        self.preview
    }
    pub const fn whole_defaulted(&self) -> bool {
        self.whole_defaulted
    }
    pub fn resolutions(&self) -> &[EmbeddedSettingResolution] {
        &self.report
    }
    pub fn requested_order(&self) -> &[SavedModuleSourceKey] {
        &self.order
    }
}
struct OrderSeed<'a> {
    instrument: InstrumentId,
    limit: LegacyEffectOrderCount,
    failure: &'a mut Option<LegacyEffectSettingsError>,
}
impl<'de> DeserializeSeed<'de> for OrderSeed<'_> {
    type Value = Vec<SavedModuleSourceKey>;
    fn deserialize<D: Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        de.deserialize_seq(self)
    }
}
impl<'de> Visitor<'de> for OrderSeed<'_> {
    type Value = Vec<SavedModuleSourceKey>;
    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an embedded effect-order array")
    }
    fn visit_seq<A: SeqAccess<'de>>(
        self,
        mut access: A,
    ) -> std::result::Result<Self::Value, A::Error> {
        let mut keys = Vec::new();
        loop {
            let seed = KeySeed {
                instrument: self.instrument,
                limit: self.limit,
                count: keys.len(),
                failure: self.failure,
            };
            let Some(key) = access.next_element_seed(seed)? else {
                break;
            };
            keys.push(key);
        }
        Ok(keys)
    }
}
struct KeySeed<'a> {
    instrument: InstrumentId,
    limit: LegacyEffectOrderCount,
    count: usize,
    failure: &'a mut Option<LegacyEffectSettingsError>,
}
impl<'de> DeserializeSeed<'de> for KeySeed<'_> {
    type Value = SavedModuleSourceKey;
    fn deserialize<D: Deserializer<'de>>(
        self,
        de: D,
    ) -> std::result::Result<Self::Value, D::Error> {
        let required = LegacyEffectOrderCount::new(
            self.count
                .checked_add(1)
                .ok_or_else(|| de::Error::custom("order count overflow"))?,
        );
        if required > self.limit {
            *self.failure = Some(LegacyEffectSettingsError::OrderCount {
                instrument: self.instrument,
                required,
                limit: self.limit,
            });
            return Err(de::Error::custom("order capacity exceeded"));
        }
        let value = String::deserialize(de)?;
        SavedModuleSourceKey::try_from(value).map_err(de::Error::custom)
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyInstrumentModulePartitions {
    instrument: InstrumentId,
    voice: LegacyModuleIdentityPlan,
    effects: LegacyModuleIdentityPlan,
}
impl LegacyInstrumentModulePartitions {
    pub const fn instrument(&self) -> InstrumentId {
        self.instrument
    }
    pub const fn voice(&self) -> &LegacyModuleIdentityPlan {
        &self.voice
    }
    pub const fn effects(&self) -> &LegacyModuleIdentityPlan {
        &self.effects
    }
}
impl LegacyModuleIdentityPlan {
    pub fn partition_instrument_modules(
        &self,
        instrument: InstrumentId,
    ) -> Result<LegacyInstrumentModulePartitions> {
        let instance = self
            .destination
            .document()
            .data()
            .instruments
            .iter()
            .find(|instance| instance.id == instrument)
            .ok_or_else(|| input(instrument, "instrument", "destination instance is absent"))?;
        if instance.patch.graph.id != self.graph() {
            return Err(input(
                instrument,
                "patch.graph",
                "identity plan targets another graph",
            ));
        }
        for binding in self.bindings.values() {
            if !binding.address.kind().is_voice_module() && !binding.address.kind().is_effect() {
                return Err(input(
                    instrument,
                    binding.source.as_str(),
                    "module scope requires explicit conversion",
                ));
            }
        }
        let build = |graph, voice: bool| -> Result<LegacyModuleIdentityPlan> {
            let source = self
                .source
                .filtered(graph, |kind| kind.is_voice_module() == voice)?;
            let bindings = self
                .bindings
                .iter()
                .filter(|(address, _)| address.kind().is_voice_module() == voice)
                .map(|(address, binding)| (*address, binding.clone()))
                .collect();
            Ok(LegacyModuleIdentityPlan {
                source,
                destination: self.destination.clone(),
                bindings,
                allocation: self.allocation.clone(),
                token: Arc::new(()),
            })
        };
        Ok(LegacyInstrumentModulePartitions {
            instrument,
            voice: build(instance.patch.graph.id, true)?,
            effects: build(instance.channel.inserts.id, false)?,
        })
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyEffectOrderDisposition {
    Placed,
    Duplicate,
}
#[derive(Debug, Clone)]
#[must_use]
pub struct LegacyEffectOrderResolution {
    source: SavedModuleSourceKey,
    node: NodeId,
    disposition: LegacyEffectOrderDisposition,
}
impl LegacyEffectOrderResolution {
    pub fn source(&self) -> &SavedModuleSourceKey {
        &self.source
    }
    pub const fn node(&self) -> NodeId {
        self.node
    }
    pub const fn disposition(&self) -> LegacyEffectOrderDisposition {
        self.disposition
    }
}
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyEffectOrder {
    instrument: InstrumentId,
    order: Vec<NodeId>,
    rows: Vec<LegacyEffectOrderResolution>,
    appended: Vec<NodeId>,
    source_token: Arc<()>,
    destination: ProjectSnapshot,
}
impl PreparedLegacyEffectOrder {
    pub const fn instrument(&self) -> InstrumentId {
        self.instrument
    }
    pub fn order(&self) -> &[NodeId] {
        &self.order
    }
    pub fn resolutions(&self) -> &[LegacyEffectOrderResolution] {
        &self.rows
    }
    pub fn appended_unlisted(&self) -> &[NodeId] {
        &self.appended
    }
    pub fn check_source(&self, plan: &LegacyModuleIdentityPlan) -> Result<()> {
        if !Arc::ptr_eq(&self.source_token, &plan.token) {
            return Err(LegacyModuleIdentityError::ForeignSourceToken.into());
        }
        Ok(())
    }
    pub fn check_destination(&self, owner: &DocumentRevisionOwner) -> Result<()> {
        if !owner.is_current(&self.destination) {
            return Err(LegacyModuleIdentityError::DestinationNotCurrent.into());
        }
        Ok(())
    }
}
impl LegacyModuleIdentityPlan {
    pub fn prepare_embedded_effect_order(
        &self,
        settings: &SavedEmbeddedPatchSettings,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<PreparedLegacyEffectOrder> {
        let instrument = settings.instrument;
        let instance = self
            .destination
            .document()
            .data()
            .instruments
            .iter()
            .find(|instance| instance.id == instrument)
            .ok_or_else(|| input(instrument, "instrument", "destination instance is absent"))?;
        if instance.channel.inserts.id != self.graph() {
            return Err(input(
                instrument,
                "channel.inserts",
                "effect plan targets another instance or graph",
            ));
        }
        let _values = self.prepare_modules(contexts)?;
        for binding in self.bindings.values() {
            if !binding.address.kind().is_effect() {
                return Err(input(
                    instrument,
                    binding.source.as_str(),
                    "order projection needs only effect declarations",
                ));
            }
        }
        let projected = self.project_effect_order(&settings.order)?;
        Ok(PreparedLegacyEffectOrder {
            instrument,
            order: projected.order,
            rows: projected.rows,
            appended: projected.appended,
            source_token: Arc::clone(&self.token),
            destination: self.destination.clone(),
        })
    }
}

#[derive(Debug)]
#[must_use]
pub(super) struct ProjectedEffectOrder {
    pub(super) order: Vec<NodeId>,
    pub(super) rows: Vec<LegacyEffectOrderResolution>,
    pub(super) appended: Vec<NodeId>,
}
impl LegacyModuleIdentityPlan {
    pub(super) fn project_effect_order(
        &self,
        requested: &[SavedModuleSourceKey],
    ) -> std::result::Result<ProjectedEffectOrder, LegacyModuleIdentityError> {
        let mut order = Vec::new();
        let mut seen = BTreeSet::new();
        let mut rows = Vec::new();
        for source in requested {
            let node = self.remap(&self.qualify(source)?)?;
            let first = seen.insert(node);
            if first {
                order.push(node);
            }
            rows.push(LegacyEffectOrderResolution {
                source: source.clone(),
                node,
                disposition: if first {
                    LegacyEffectOrderDisposition::Placed
                } else {
                    LegacyEffectOrderDisposition::Duplicate
                },
            });
        }
        let mut appended = Vec::new();
        for (source, _) in self.source.declarations()? {
            let node = self.remap(&self.qualify(&source)?)?;
            if seen.insert(node) {
                order.push(node);
                appended.push(node);
            }
        }
        Ok(ProjectedEffectOrder {
            order,
            rows,
            appended,
        })
    }
}
