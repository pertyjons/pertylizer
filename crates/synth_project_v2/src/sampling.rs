//! Authored sample metadata and ordered zone maps; no prepared audio objects.

mod portability;
pub(crate) use portability::{redact_source_provenance, source_redaction_count};
#[path = "snapshot_storage/sampling.rs"]
mod snapshot_backing;
pub use portability::{
    PortableProjectError, PreparedPortableProject, ProvenanceRedaction, SourceProvenancePolicy,
    prepare_portable_project,
};

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Deserializer, Serialize, Serializer, de};
use synth_core_v2::{Cents, Gain, MidiNote, NormalizedValue};
use thiserror::Error;

use crate::{
    assets::{AssetEncoding, AssetError, AssetId, CanonicalAssets, SourceFrameCount},
    identity::{AllocationState, EntityOrdinal, PersistentId, SampleId, SampleMapId, SampleZoneId},
    identity_table::{EntityDeclaration, IdentityTable, IdentityTableError},
};

#[derive(Debug, Error)]
pub enum SamplingError {
    #[error("sample regions must have an exclusive end after their start")]
    EmptyRegion,
    #[error("loop region leaves its playback/crop region")]
    LoopOutsideRegion,
    #[error("sample region exceeds its canonical source frame count")]
    RegionOutsideSource,
    #[error("a normalized authored value must be finite and within 0..=1")]
    InvalidUnitValue,
    #[error("authored gain must be finite")]
    NonFiniteGain,
    #[error("authored fine tuning must be finite")]
    NonFiniteFineTune,
    #[error("inclusive selection ranges must not be inverted")]
    InvertedRange,
    #[error("entity ordinal {0} is declared more than once in sampling data")]
    DuplicateIdentity(EntityOrdinal),
    #[error("sample reference {0} has no sample entity")]
    MissingSample(SampleId),
    #[error("sampling identity validation failed: {0}")]
    Identity(#[from] IdentityTableError),
    #[error("sampling asset validation failed: {0}")]
    Asset(#[from] AssetError),
}

fn required_option<'de, D: Deserializer<'de>, T: Deserialize<'de>>(
    deserializer: D,
) -> Result<Option<T>, D::Error> {
    Option::deserialize(deserializer)
}

/// Offset in source frames, never an engine/session sample timestamp.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct SampleFrame(u64);

impl SampleFrame {
    pub const fn new(frame: u64) -> Self {
        Self(frame)
    }
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

/// Duration in source frames; zero is meaningful for loop crossfading.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct SampleFrameLength(u64);

impl SampleFrameLength {
    pub const fn new(frames: u64) -> Self {
        Self(frames)
    }
    pub const fn as_u64(self) -> u64 {
        self.0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "RegionFields")]
#[must_use]
pub struct SampleRegion {
    start: SampleFrame,
    end: SampleFrame,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RegionFields {
    start: SampleFrame,
    end: SampleFrame,
}

impl TryFrom<RegionFields> for SampleRegion {
    type Error = SamplingError;
    fn try_from(value: RegionFields) -> Result<Self, Self::Error> {
        Self::new(value.start, value.end)
    }
}

impl SampleRegion {
    pub fn new(start: SampleFrame, end: SampleFrame) -> Result<Self, SamplingError> {
        if start >= end {
            return Err(SamplingError::EmptyRegion);
        }
        Ok(Self { start, end })
    }
    pub const fn start(self) -> SampleFrame {
        self.start
    }
    pub const fn end(self) -> SampleFrame {
        self.end
    }
    pub const fn length(self) -> SampleFrameLength {
        SampleFrameLength(self.end.0 - self.start.0)
    }
    pub const fn contains(self, other: Self) -> bool {
        self.start.0 <= other.start.0 && self.end.0 >= other.end.0
    }
    pub fn validate_source(self, frames: SourceFrameCount) -> Result<(), SamplingError> {
        if self.end.as_u64() > frames.as_u64() {
            return Err(SamplingError::RegionOutsideSource);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[must_use]
pub struct SampleLoop {
    region: SampleRegion,
    crossfade: SampleFrameLength,
}

impl SampleLoop {
    /// Retain authored duration even beyond the loop length. Duration is not
    /// a source read offset. A rendering consumer must qualify its crossfade
    /// law before enabling nonzero zone crossfades; V1 stores but does not read
    /// this metadata, so conversion must not silently activate a new effect.
    pub const fn new(region: SampleRegion, crossfade: SampleFrameLength) -> Self {
        Self { region, crossfade }
    }
    pub const fn region(self) -> SampleRegion {
        self.region
    }
    pub const fn crossfade(self) -> SampleFrameLength {
        self.crossfade
    }
}

/// Strict authored normalized magnitude with canonical positive zero. Native
/// JSON decimal bounds are checked exactly before floating-point conversion;
/// nonzero values that underflow to binary32 zero refuse. Ordinary in-range
/// binary32 rounding is allowed. Deserialization uses native JSON number text.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct UnitValue(NormalizedValue);

impl Serialize for UnitValue {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f32(self.0.as_f32())
    }
}

impl TryFrom<f32> for UnitValue {
    type Error = SamplingError;
    fn try_from(raw: f32) -> Result<Self, Self::Error> {
        if !raw.is_finite() || !(0.0..=1.0).contains(&raw) {
            return Err(SamplingError::InvalidUnitValue);
        }
        // Signed zero has one authored unit-value representation. This is a
        // declared unit-value policy, separate from bit-preserving PCM storage.
        let canonical = if raw == 0.0 { 0.0 } else { raw };
        NormalizedValue::new(canonical)
            .map(Self)
            .map_err(|_| SamplingError::InvalidUnitValue)
    }
}

impl UnitValue {
    pub const MIN: Self = Self(NormalizedValue::MIN);
    pub const MAX: Self = Self(NormalizedValue::MAX);
    pub const fn as_normalized(self) -> NormalizedValue {
        self.0
    }
}

impl<'de> Deserialize<'de> for UnitValue {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = Box::<serde_json::value::RawValue>::deserialize(deserializer)?;
        let text = raw.get().trim();
        match classify_unit_decimal(text).map_err(de::Error::custom)? {
            UnitDecimal::Zero => return Ok(Self::MIN),
            UnitDecimal::One => return Ok(Self::MAX),
            UnitDecimal::Interior => {}
        }
        let narrowed: f32 = text
            .parse()
            .map_err(|_| de::Error::custom(SamplingError::InvalidUnitValue))?;
        if narrowed == 0.0 {
            return Err(de::Error::custom(SamplingError::InvalidUnitValue));
        }
        Self::try_from(narrowed).map_err(de::Error::custom)
    }
}

enum UnitDecimal {
    Zero,
    One,
    Interior,
}

/// Classify a validated JSON number lexeme against exact decimal zero and one.
/// Coefficient/exponent inspection needs no big-number allocation. Saturating
/// i128 exponents dominate any possible in-memory mantissa length, so enormous
/// exponents cannot wrap into a different classification.
fn classify_unit_decimal(text: &str) -> Result<UnitDecimal, SamplingError> {
    let (negative, unsigned) = if let Some(rest) = text.strip_prefix('-') {
        (true, rest)
    } else {
        (false, text)
    };
    if !unsigned.as_bytes().first().is_some_and(u8::is_ascii_digit) {
        return Err(SamplingError::InvalidUnitValue);
    }
    let (mantissa, exponent) = unsigned
        .split_once('e')
        .or_else(|| unsigned.split_once('E'))
        .unwrap_or((unsigned, "0"));
    let integer_digits = i128::try_from(mantissa.find('.').unwrap_or(mantissa.len()))
        .map_err(|_| SamplingError::InvalidUnitValue)?;
    let mut leading_zeroes = 0_i128;
    let mut first = None;
    let mut nonzero_tail = false;
    for byte in mantissa.bytes() {
        if byte == b'.' {
            continue;
        }
        if !byte.is_ascii_digit() {
            return Err(SamplingError::InvalidUnitValue);
        }
        if first.is_none() {
            // A string's in-memory length is far below i128::MAX.
            if byte == b'0' {
                leading_zeroes += 1;
            } else {
                first = Some(byte);
            }
        } else if byte != b'0' {
            nonzero_tail = true;
        }
    }
    let Some(first) = first else {
        return Ok(UnitDecimal::Zero);
    };
    if negative {
        return Err(SamplingError::InvalidUnitValue);
    }
    let (negative_exponent, digits) = if let Some(rest) = exponent.strip_prefix('-') {
        (true, rest)
    } else {
        (false, exponent.strip_prefix('+').unwrap_or(exponent))
    };
    let mut power = 0_i128;
    for byte in digits.bytes() {
        if !byte.is_ascii_digit() {
            return Err(SamplingError::InvalidUnitValue);
        }
        power = power
            .saturating_mul(10)
            .saturating_add(i128::from(byte - b'0'));
    }
    if negative_exponent {
        power = -power;
    }
    let leading_power = power
        .saturating_add(integer_digits)
        .saturating_sub(leading_zeroes)
        .saturating_sub(1);
    if leading_power < 0 {
        return Ok(UnitDecimal::Interior);
    }
    if leading_power == 0 && first == b'1' && !nonzero_tail {
        return Ok(UnitDecimal::One);
    }
    Err(SamplingError::InvalidUnitValue)
}

/// Velocity magnitude, distinct from arbitrary normalized authoring controls.
///
/// ```compile_fail
/// use synth_core_v2::MidiNote;
/// use synth_project_v2::{identity::SampleMapId, sampling::{SampleMap, UnitValue, ZoneSelection}};
/// let map = SampleMap::new(SampleMapId::try_from(1).unwrap(), String::new(), ZoneSelection::FirstMatch, vec![]).unwrap();
/// map.select_zone(MidiNote::C4, UnitValue::MAX);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(transparent)]
#[must_use]
pub struct SampleVelocity(UnitValue);

impl SampleVelocity {
    pub const MIN: Self = Self(UnitValue::MIN);
    pub const MAX: Self = Self(UnitValue::MAX);
    pub const fn new(value: UnitValue) -> Self {
        Self(value)
    }
    pub const fn as_unit(self) -> UnitValue {
        self.0
    }
}

/// Finite authored gain retaining its binary32 sign, including zero.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct ZoneGain(Gain);

impl Serialize for ZoneGain {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f32(self.0.as_f32())
    }
}

impl PartialEq for ZoneGain {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_f32().to_bits() == other.0.as_f32().to_bits()
    }
}

impl Eq for ZoneGain {}

impl TryFrom<Gain> for ZoneGain {
    type Error = SamplingError;
    fn try_from(value: Gain) -> Result<Self, Self::Error> {
        if !value.as_f32().is_finite() {
            return Err(SamplingError::NonFiniteGain);
        }
        Ok(Self(value))
    }
}

impl ZoneGain {
    pub const fn as_gain(self) -> Gain {
        self.0
    }
}

impl<'de> Deserialize<'de> for ZoneGain {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = f32::deserialize(deserializer)?;
        let gain = Gain::new(raw).map_err(|_| de::Error::custom(SamplingError::NonFiniteGain))?;
        Self::try_from(gain).map_err(de::Error::custom)
    }
}

/// Finite authored cents retaining its binary32 sign, including zero.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct ZoneFineTune(Cents);

impl Serialize for ZoneFineTune {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_f32(self.0.as_f32())
    }
}

impl PartialEq for ZoneFineTune {
    fn eq(&self, other: &Self) -> bool {
        self.0.as_f32().to_bits() == other.0.as_f32().to_bits()
    }
}

impl Eq for ZoneFineTune {}

impl TryFrom<Cents> for ZoneFineTune {
    type Error = SamplingError;
    fn try_from(value: Cents) -> Result<Self, Self::Error> {
        if !value.as_f32().is_finite() {
            return Err(SamplingError::NonFiniteFineTune);
        }
        Ok(Self(value))
    }
}

impl ZoneFineTune {
    pub const fn as_cents(self) -> Cents {
        self.0
    }
}

impl<'de> Deserialize<'de> for ZoneFineTune {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let raw = f32::deserialize(deserializer)?;
        let cents =
            Cents::new(raw).map_err(|_| de::Error::custom(SamplingError::NonFiniteFineTune))?;
        Self::try_from(cents).map_err(de::Error::custom)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "KeyRangeFields")]
#[must_use]
pub struct KeyRange {
    #[serde(with = "crate::units_serde::midi_note")]
    low: MidiNote,
    #[serde(with = "crate::units_serde::midi_note")]
    high: MidiNote,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct KeyRangeFields {
    #[serde(with = "crate::units_serde::midi_note")]
    low: MidiNote,
    #[serde(with = "crate::units_serde::midi_note")]
    high: MidiNote,
}

impl TryFrom<KeyRangeFields> for KeyRange {
    type Error = SamplingError;
    fn try_from(value: KeyRangeFields) -> Result<Self, Self::Error> {
        Self::new(value.low, value.high)
    }
}

impl KeyRange {
    pub const FULL: Self = Self {
        low: MidiNote::MIN,
        high: MidiNote::MAX,
    };
    pub fn new(low: MidiNote, high: MidiNote) -> Result<Self, SamplingError> {
        if low > high {
            return Err(SamplingError::InvertedRange);
        }
        Ok(Self { low, high })
    }
    pub const fn low(self) -> MidiNote {
        self.low
    }
    pub const fn high(self) -> MidiNote {
        self.high
    }
    pub fn holds(self, key: MidiNote) -> bool {
        key >= self.low && key <= self.high
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "VelocityFields")]
#[must_use]
pub struct VelocityRange {
    low: SampleVelocity,
    high: SampleVelocity,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct VelocityFields {
    low: SampleVelocity,
    high: SampleVelocity,
}

impl TryFrom<VelocityFields> for VelocityRange {
    type Error = SamplingError;
    fn try_from(value: VelocityFields) -> Result<Self, Self::Error> {
        Self::new(value.low, value.high)
    }
}

impl VelocityRange {
    pub const FULL: Self = Self {
        low: SampleVelocity::MIN,
        high: SampleVelocity::MAX,
    };
    pub fn new(low: SampleVelocity, high: SampleVelocity) -> Result<Self, SamplingError> {
        if low.as_unit().as_normalized().as_f32() > high.as_unit().as_normalized().as_f32() {
            return Err(SamplingError::InvertedRange);
        }
        Ok(Self { low, high })
    }
    pub const fn low(self) -> SampleVelocity {
        self.low
    }
    pub const fn high(self) -> SampleVelocity {
        self.high
    }
    pub fn holds(self, velocity: SampleVelocity) -> bool {
        let raw = velocity.as_unit().as_normalized().as_f32();
        raw >= self.low.as_unit().as_normalized().as_f32()
            && raw <= self.high.as_unit().as_normalized().as_f32()
    }
}

/// Library defaults are retained authoring intent. A zone records its own
/// explicit settings; editing defaults does not silently rewrite existing zones.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(try_from = "DefaultsFields")]
#[must_use]
pub struct SampleDefaults {
    #[serde(with = "crate::units_serde::opt_midi_note")]
    root_key: Option<MidiNote>,
    crop: Option<SampleRegion>,
    loop_region: Option<SampleLoop>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct DefaultsFields {
    #[serde(with = "crate::units_serde::opt_midi_note")]
    root_key: Option<MidiNote>,
    #[serde(deserialize_with = "required_option")]
    crop: Option<SampleRegion>,
    #[serde(deserialize_with = "required_option")]
    loop_region: Option<SampleLoop>,
}

impl TryFrom<DefaultsFields> for SampleDefaults {
    type Error = SamplingError;
    fn try_from(value: DefaultsFields) -> Result<Self, Self::Error> {
        Self::new(value.root_key, value.crop, value.loop_region)
    }
}

impl SampleDefaults {
    pub fn new(
        root_key: Option<MidiNote>,
        crop: Option<SampleRegion>,
        loop_region: Option<SampleLoop>,
    ) -> Result<Self, SamplingError> {
        if let (Some(crop), Some(loop_region)) = (crop, loop_region)
            && !crop.contains(loop_region.region())
        {
            return Err(SamplingError::LoopOutsideRegion);
        }
        Ok(Self {
            root_key,
            crop,
            loop_region,
        })
    }
    pub const fn root_key(self) -> Option<MidiNote> {
        self.root_key
    }
    pub const fn crop(self) -> Option<SampleRegion> {
        self.crop
    }
    pub const fn loop_region(self) -> Option<SampleLoop> {
        self.loop_region
    }
    fn validate_source(self, frames: SourceFrameCount) -> Result<(), SamplingError> {
        if let Some(crop) = self.crop {
            crop.validate_source(frames)?;
        }
        if let Some(loop_region) = self.loop_region {
            loop_region.region().validate_source(frames)?;
        }
        Ok(())
    }
}

/// Imported path text is an inert hint, never authority to relink or open a path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SampleOrigin {
    Recorded {},
    Imported {
        #[serde(deserialize_with = "required_option")]
        path_hint: Option<String>,
    },
    Generated {},
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SampleSource {
    origin: SampleOrigin,
    #[serde(deserialize_with = "required_option")]
    original_bytes: Option<AssetId>,
}

impl SampleSource {
    pub const fn new(origin: SampleOrigin, original_bytes: Option<AssetId>) -> Self {
        Self {
            origin,
            original_bytes,
        }
    }
    pub const fn origin(&self) -> &SampleOrigin {
        &self.origin
    }
    pub const fn original_bytes(&self) -> Option<AssetId> {
        self.original_bytes
    }
}

/// Sample entity metadata and source references. Asset closure/shape validation
/// happens against CanonicalAssets before publication, not by trusting metadata.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[must_use]
pub struct SampleAsset {
    id: SampleId,
    name: String,
    description: String,
    pcm: AssetId,
    defaults: SampleDefaults,
    source: SampleSource,
}

impl SampleAsset {
    pub(crate) fn copied_with_identity(&self, copied_id: SampleId) -> Self {
        let Self {
            id: _,
            name,
            description,
            pcm,
            defaults,
            source,
        } = self;
        let SampleDefaults {
            root_key: _,
            crop: _,
            loop_region: _,
        } = defaults;
        let SampleSource {
            origin,
            original_bytes: _,
        } = source;
        match origin {
            SampleOrigin::Recorded {} | SampleOrigin::Generated {} => {}
            SampleOrigin::Imported { path_hint: _ } => {}
        }
        Self {
            id: copied_id,
            name: name.clone(),
            description: description.clone(),
            pcm: *pcm,
            defaults: *defaults,
            source: source.clone(),
        }
    }
    pub fn new(
        id: SampleId,
        name: String,
        description: String,
        pcm: AssetId,
        defaults: SampleDefaults,
        source: SampleSource,
    ) -> Self {
        Self {
            id,
            name,
            description,
            pcm,
            defaults,
            source,
        }
    }
    pub const fn id(&self) -> SampleId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub fn description(&self) -> &str {
        &self.description
    }
    pub const fn pcm(&self) -> AssetId {
        self.pcm
    }
    pub const fn defaults(&self) -> SampleDefaults {
        self.defaults
    }
    pub const fn source(&self) -> &SampleSource {
        &self.source
    }
    pub fn asset_references(&self) -> impl Iterator<Item = (AssetId, AssetEncoding)> {
        std::iter::once((self.pcm, AssetEncoding::PcmF32LeV1)).chain(
            self.source
                .original_bytes
                .map(|id| (id, AssetEncoding::SourceBytesV1)),
        )
    }
    fn validate_assets(&self, assets: &CanonicalAssets) -> Result<SourceFrameCount, SamplingError> {
        let pcm = assets.get(self.pcm, AssetEncoding::PcmF32LeV1)?;
        // CanonicalAsset construction guarantees this shape for PCM encoding.
        let frames = pcm.pcm_shape().ok_or(AssetError::InvalidHeader)?.frames();
        self.defaults.validate_source(frames)?;
        if let Some(id) = self.source.original_bytes {
            assets.get(id, AssetEncoding::SourceBytesV1)?;
        }
        Ok(frames)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "ZoneSettingsFields")]
#[must_use]
pub struct SampleZoneSettings {
    keys: KeyRange,
    velocities: VelocityRange,
    #[serde(with = "crate::units_serde::midi_note")]
    root_key: MidiNote,
    fine_tune: ZoneFineTune,
    region: SampleRegion,
    loop_region: Option<SampleLoop>,
    gain: ZoneGain,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ZoneSettingsFields {
    keys: KeyRange,
    velocities: VelocityRange,
    #[serde(with = "crate::units_serde::midi_note")]
    root_key: MidiNote,
    fine_tune: ZoneFineTune,
    region: SampleRegion,
    #[serde(deserialize_with = "required_option")]
    loop_region: Option<SampleLoop>,
    gain: ZoneGain,
}

impl TryFrom<ZoneSettingsFields> for SampleZoneSettings {
    type Error = SamplingError;
    fn try_from(value: ZoneSettingsFields) -> Result<Self, Self::Error> {
        Self::new(
            value.keys,
            value.velocities,
            value.root_key,
            value.fine_tune,
            value.region,
            value.loop_region,
            value.gain,
        )
    }
}

impl SampleZoneSettings {
    pub fn new(
        keys: KeyRange,
        velocities: VelocityRange,
        root_key: MidiNote,
        fine_tune: ZoneFineTune,
        region: SampleRegion,
        loop_region: Option<SampleLoop>,
        gain: ZoneGain,
    ) -> Result<Self, SamplingError> {
        if let Some(loop_region) = loop_region
            && !region.contains(loop_region.region())
        {
            return Err(SamplingError::LoopOutsideRegion);
        }
        Ok(Self {
            keys,
            velocities,
            root_key,
            fine_tune,
            region,
            loop_region,
            gain,
        })
    }
    pub const fn keys(self) -> KeyRange {
        self.keys
    }
    pub const fn velocities(self) -> VelocityRange {
        self.velocities
    }
    pub const fn root_key(self) -> MidiNote {
        self.root_key
    }
    pub const fn fine_tune(self) -> ZoneFineTune {
        self.fine_tune
    }
    pub const fn region(self) -> SampleRegion {
        self.region
    }
    pub const fn loop_region(self) -> Option<SampleLoop> {
        self.loop_region
    }
    pub const fn gain(self) -> ZoneGain {
        self.gain
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
#[must_use]
pub struct SampleZone {
    id: SampleZoneId,
    sample: SampleId,
    settings: SampleZoneSettings,
}

impl SampleZone {
    pub(crate) fn copied_with_references(
        self,
        copied_id: SampleZoneId,
        copied_sample: SampleId,
    ) -> Self {
        let Self {
            id: _,
            sample: _,
            settings,
        } = self;
        let SampleZoneSettings {
            keys: _,
            velocities: _,
            root_key: _,
            fine_tune: _,
            region: _,
            loop_region: _,
            gain: _,
        } = settings;
        Self {
            id: copied_id,
            sample: copied_sample,
            settings,
        }
    }
    pub const fn new(id: SampleZoneId, sample: SampleId, settings: SampleZoneSettings) -> Self {
        Self {
            id,
            sample,
            settings,
        }
    }
    pub const fn id(self) -> SampleZoneId {
        self.id
    }
    pub const fn sample(self) -> SampleId {
        self.sample
    }
    pub const fn settings(self) -> SampleZoneSettings {
        self.settings
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ZoneSelection {
    FirstMatch,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "MapFields")]
#[must_use]
pub struct SampleMap {
    id: SampleMapId,
    name: String,
    selection: ZoneSelection,
    zones: Vec<SampleZone>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct MapFields {
    id: SampleMapId,
    name: String,
    selection: ZoneSelection,
    zones: Vec<SampleZone>,
}

impl TryFrom<MapFields> for SampleMap {
    type Error = SamplingError;
    fn try_from(value: MapFields) -> Result<Self, Self::Error> {
        Self::new(value.id, value.name, value.selection, value.zones)
    }
}

impl SampleMap {
    pub(crate) fn copied_with_zones(
        &self,
        copied_id: SampleMapId,
        copied_zones: Vec<SampleZone>,
    ) -> Result<Self, SamplingError> {
        let Self {
            id: _,
            name,
            selection,
            zones: _,
        } = self;
        Self::new(copied_id, name.clone(), *selection, copied_zones)
    }
    pub fn new(
        id: SampleMapId,
        name: String,
        selection: ZoneSelection,
        zones: Vec<SampleZone>,
    ) -> Result<Self, SamplingError> {
        if zones.len() <= 1 {
            if let Some(zone) = zones.first()
                && zone.id.ordinal() == id.ordinal()
            {
                return Err(SamplingError::DuplicateIdentity(zone.id.ordinal()));
            }
        } else {
            let mut seen = BTreeSet::from([id.ordinal()]);
            for zone in &zones {
                if !seen.insert(zone.id.ordinal()) {
                    return Err(SamplingError::DuplicateIdentity(zone.id.ordinal()));
                }
            }
        }
        Ok(Self {
            id,
            name,
            selection,
            zones,
        })
    }
    pub const fn id(&self) -> SampleMapId {
        self.id
    }
    pub fn name(&self) -> &str {
        &self.name
    }
    pub const fn selection(&self) -> ZoneSelection {
        self.selection
    }
    pub fn zones(&self) -> &[SampleZone] {
        &self.zones
    }
    /// Authoring/conformance selection; this is not an admitted audio kernel.
    pub fn select_zone(&self, key: MidiNote, velocity: SampleVelocity) -> Option<&SampleZone> {
        match self.selection {
            ZoneSelection::FirstMatch => self.zones.iter().find(|zone| {
                zone.settings.keys.holds(key) && zone.settings.velocities.holds(velocity)
            }),
        }
    }
    pub fn identity_declarations(&self) -> impl Iterator<Item = EntityDeclaration> + '_ {
        std::iter::once(EntityDeclaration::root(self.id)).chain(
            self.zones
                .iter()
                .map(|zone| EntityDeclaration::owned(zone.id, self.id)),
        )
    }
}

/// Canonical sampling section candidate. Pools are unordered and stored by ID;
/// each map's authored zone order is retained. Complete document validation must
/// include every section's identities and this section's canonical asset checks.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(try_from = "SamplingFields")]
#[must_use]
pub struct SamplingData {
    samples: Vec<SampleAsset>,
    maps: Vec<SampleMap>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct SamplingFields {
    samples: Vec<SampleAsset>,
    maps: Vec<SampleMap>,
}

impl TryFrom<SamplingFields> for SamplingData {
    type Error = SamplingError;
    fn try_from(value: SamplingFields) -> Result<Self, Self::Error> {
        Self::new(value.samples, value.maps)
    }
}

impl SamplingData {
    /// Exhaustive section classification for the off-thread copy traversal.
    pub(crate) fn copy_sections(&self) -> (&[SampleAsset], &[SampleMap]) {
        let Self { samples, maps } = self;
        (samples, maps)
    }
    pub fn new(
        mut samples: Vec<SampleAsset>,
        mut maps: Vec<SampleMap>,
    ) -> Result<Self, SamplingError> {
        samples.sort_by_key(SampleAsset::id);
        maps.sort_by_key(SampleMap::id);
        let data = Self { samples, maps };
        let mut seen = BTreeSet::new();
        for identity in
            data.samples
                .iter()
                .map(|sample| sample.id.ordinal())
                .chain(data.maps.iter().flat_map(|map| {
                    std::iter::once(map.id.ordinal())
                        .chain(map.zones.iter().map(|zone| zone.id.ordinal()))
                }))
        {
            if !seen.insert(identity) {
                return Err(SamplingError::DuplicateIdentity(identity));
            }
        }
        Ok(data)
    }
    pub fn samples(&self) -> &[SampleAsset] {
        &self.samples
    }
    pub fn maps(&self) -> &[SampleMap] {
        &self.maps
    }
    pub fn identity_declarations(&self) -> impl Iterator<Item = EntityDeclaration> + '_ {
        self.samples
            .iter()
            .map(|sample| EntityDeclaration::root(sample.id))
            .chain(self.maps.iter().flat_map(SampleMap::identity_declarations))
    }
    pub fn asset_references(&self) -> impl Iterator<Item = (AssetId, AssetEncoding)> + '_ {
        self.samples.iter().flat_map(SampleAsset::asset_references)
    }
    /// Check section identity bounds and verified source bytes before publication.
    /// Root validation must additionally include identities from every other section.
    pub fn validate(
        &self,
        allocation: &AllocationState,
        assets: &CanonicalAssets,
    ) -> Result<(), SamplingError> {
        let identities = IdentityTable::validate(allocation, self.identity_declarations())?;
        let mut frames = BTreeMap::new();
        for sample in &self.samples {
            frames.insert(sample.id, sample.validate_assets(assets)?);
        }
        for zone in self.maps.iter().flat_map(|map| &map.zones) {
            identities.require(zone.sample)?;
            let count = frames
                .get(&zone.sample)
                .ok_or(SamplingError::MissingSample(zone.sample))?;
            zone.settings.region.validate_source(*count)?;
        }
        Ok(())
    }
}
