//! Source-qualified scalar instrument controls. References and patch settings are
//! separate construction stages; these values confer no owner-retention authority.
use super::{
    ProjectOwnerKey, ProjectOwnerResolution, ProjectRecordKind, ProjectReservationError,
    ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution, ReservedProjectOwner,
    ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount,
    metadata::{Transfer, field_path, text},
};
use crate::conversion::{
    parameters::decimal_changed,
    report::{
        CapabilityId, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
        ReportDestination, ReportError, ReportOwner, SnapshotFieldPath,
    },
    source::{JsonPointer, SourceDocument},
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::sync::Arc;
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_core::{BipolarValue, MidiChannel, MidiNote, NormalizedValue};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{
        AllocationMode, ChannelMix, InstrumentCategory, InstrumentInstance, MidiChannelSelection,
        Oversampling, StealingStrategy,
    },
    sampling::{KeyRange, UnitValue},
    values::{AuthoredCents, Pan, ProjectColor, Transpose, VoiceLimit},
};

/// Checked boundary data. This deliberately excludes tuning, preview octave,
/// glide and sidechain; their separate source owners must supply those fields.
#[derive(Debug, Clone, PartialEq)]
pub struct InstrumentControls {
    pub name: String,
    pub description: String,
    pub category: InstrumentCategory,
    pub color: Option<ProjectColor>,
    pub mix: ChannelMix,
    pub midi_channel: MidiChannelSelection,
    pub key_range: KeyRange,
    pub transpose: Transpose,
    pub max_voices: VoiceLimit,
    pub allocation_mode: AllocationMode,
    pub stealing_strategy: StealingStrategy,
    pub oversampling: Oversampling,
    pub unison_detune: AuthoredCents,
    pub unison_spread: UnitValue,
    pub velocity_amp_sensitivity: UnitValue,
    pub velocity_filter_sensitivity: UnitValue,
}
impl InstrumentControls {
    fn capture(instrument: &InstrumentInstance) -> Self {
        let p = &instrument.performance;
        Self {
            name: instrument.name.clone(),
            description: instrument.description.clone(),
            category: instrument.category,
            color: instrument.color,
            mix: instrument.channel.mix.clone(),
            midi_channel: p.midi_channel,
            key_range: p.key_range,
            transpose: p.transpose,
            max_voices: p.max_voices,
            allocation_mode: p.allocation_mode,
            stealing_strategy: p.stealing_strategy,
            oversampling: p.oversampling,
            unison_detune: p.unison_detune,
            unison_spread: p.unison_spread,
            velocity_amp_sensitivity: p.velocity_amp_sensitivity,
            velocity_filter_sensitivity: p.velocity_filter_sensitivity,
        }
    }
}
#[derive(Debug, thiserror::Error)]
pub enum InstrumentControlsError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("source instrument has no unique reserved owner")]
    OwnerUnavailable,
    #[error("instrument controls do not match the reserved native instrument/channel")]
    Destination,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedInstrumentControls {
    source: Arc<SourceDocument>,
    owner: ReservedInstrumentOwner,
    values: InstrumentControls,
    transfers: Vec<Transfer>,
    native_zero: Vec<(JsonPointer, String)>,
    ignored: Vec<JsonPointer>,
    capabilities: Vec<(JsonPointer, &'static str)>,
}
impl ConvertedInstrumentControls {
    pub const fn values(&self) -> &InstrumentControls {
        &self.values
    }
    pub const fn owner(&self) -> ReservedInstrumentOwner {
        self.owner
    }
    /// Update only this component's fields in an unpublished owner. Reference,
    /// patch/settings and trim values are the other constructors' responsibility.
    pub fn apply_to(
        &self,
        instrument: &mut InstrumentInstance,
    ) -> Result<(), InstrumentControlsError> {
        if instrument.id != self.owner.instrument() || instrument.channel.id != self.owner.channel()
        {
            return Err(InstrumentControlsError::Destination);
        }
        let v = &self.values;
        instrument.name.clone_from(&v.name);
        instrument.description.clone_from(&v.description);
        instrument.category = v.category;
        instrument.color = v.color;
        instrument.channel.mix = v.mix.clone();
        let p = &mut instrument.performance;
        p.midi_channel = v.midi_channel;
        p.key_range = v.key_range;
        p.transpose = v.transpose;
        p.max_voices = v.max_voices;
        p.allocation_mode = v.allocation_mode;
        p.stealing_strategy = v.stealing_strategy;
        p.oversampling = v.oversampling;
        p.unison_detune = v.unison_detune;
        p.unison_spread = v.unison_spread;
        p.velocity_amp_sensitivity = v.velocity_amp_sensitivity;
        p.velocity_filter_sensitivity = v.velocity_filter_sensitivity;
        Ok(())
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let (index, native) = report
            .candidate()?
            .data()
            .instruments
            .iter()
            .enumerate()
            .find(|(_, instrument)| instrument.id == self.owner.instrument())
            .ok_or(ReportError::Destination)?;
        if native.channel.id != self.owner.channel()
            || InstrumentControls::capture(native) != self.values
        {
            return Err(ReportError::Destination);
        }
        for transfer in &self.transfers {
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse(format!(
                    "/instruments/{index}{}",
                    transfer.destination
                ))?,
            };
            let action = match transfer.normalization {
                None => ReportAction::Exact { destination },
                Some(reason) => ReportAction::Normalized {
                    destination,
                    reason,
                    policy: PolicyId::new(
                        if reason == Normalization::SourceType
                            && self.native_zero.iter().any(|(path, field)| {
                                path == &transfer.source && field == &transfer.destination
                            })
                        {
                            "native_zero_canonicalization_v1"
                        } else {
                            "frozen_v1_instrument_controls_v1"
                        }
                        .to_owned(),
                    )?,
                    evidence: None,
                },
            };
            transfer.emit(report, action)?;
        }
        for path in &self.ignored {
            report.omit_interpreted_value(path.clone(), Omission::SourceIgnored)?;
        }
        for (path, capability) in &self.capabilities {
            report.record(
                path.clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.owner.instrument()),
                    capability: CapabilityId::new((*capability).to_owned())?,
                },
            )?;
        }
        Ok(())
    }
}
#[derive(Clone, Copy)]
enum NumericLaw {
    Gain,
    Pan,
    Unit,
    Transpose,
    Cents,
}
struct Reader {
    record: ProjectSourceRecord,
    transfers: Vec<Transfer>,
    native_zero: Vec<(JsonPointer, String)>,
    capabilities: Vec<(JsonPointer, &'static str)>,
}
impl Reader {
    fn row(
        &mut self,
        key: &str,
        destination: &str,
        normalization: Option<Normalization>,
    ) -> Result<(), InstrumentControlsError> {
        self.transfers.push(Transfer {
            origin: super::metadata::TransferOrigin::field(&self.record, key)?,
            source: field_path(&self.record, key)?,
            destination: destination.to_owned(),
            normalization,
        });
        Ok(())
    }
    fn mapped<S: DeserializeOwned, T>(
        &mut self,
        key: &str,
        destination: &str,
        default: &str,
        source_default: bool,
        mapping: fn(S) -> T,
    ) -> Result<T, InstrumentControlsError> {
        let field = self.record.field(key)?;
        let parsed = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<S>(field.raw()).ok());
        let rejected = field.is_some() && parsed.is_none();
        let normalization = if parsed.is_some() {
            Normalization::SourceType
        } else if field.is_none() && source_default {
            Normalization::SourceDefault
        } else {
            Normalization::NativeDefault
        };
        let unit_payload = if parsed.is_some() {
            field
                .as_ref()
                .and_then(|field| field.unit_variant_path::<S>())
        } else {
            None
        };
        let value = match parsed {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        self.row(key, destination, Some(normalization))?;
        if rejected {
            self.transfers
                .last_mut()
                .ok_or(InstrumentControlsError::Destination)?
                .origin = super::metadata::TransferOrigin::RejectedSource;
        }
        if let Some(source) = unit_payload {
            self.transfers.push(Transfer {
                origin: super::metadata::TransferOrigin::ProjectProjection,
                source,
                destination: destination.to_owned(),
                normalization: Some(Normalization::SourceType),
            });
        }
        Ok(mapping(value))
    }
    fn scalar<T: DeserializeOwned + Serialize>(
        &mut self,
        key: &str,
        destination: &str,
        default: &str,
        source_default: bool,
        law: NumericLaw,
    ) -> Result<T, InstrumentControlsError> {
        let field = self.record.field(key)?;
        let raw = field.as_ref().map(|field| field.raw());
        let source_scalar = raw.and_then(|raw| serde_json::from_str::<f32>(raw).ok());
        let authored = raw.and_then(|raw| crate::legacy_json::parse_legacy_value::<T>(raw).ok());
        let mut setter = false;
        let typed = source_scalar.map(|value| match law {
            NumericLaw::Pan => BipolarValue::new(value).as_f32(),
            NumericLaw::Unit => NormalizedValue::new(value).as_f32(),
            NumericLaw::Transpose if !value.is_finite() => {
                setter = true;
                value.clamp(-24.0, 24.0)
            }
            _ => value,
        });
        let fallback = match typed.filter(|value| value.is_finite()) {
            Some(value) => serde_json::from_str::<T>(&serde_json::to_string(&value)?).ok(),
            None => None,
        };
        let selected = authored.or(fallback);
        let defaulted = selected.is_none();
        let value: T = match selected {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        let encoded = serde_json::to_string(&value)?;
        let final_scalar: f32 = serde_json::from_str(&encoded)?;
        let numeric = raw
            .zip(source_scalar)
            .is_some_and(|(raw, scalar)| decimal_changed(raw, scalar));
        let missing = raw.is_none();
        let rejected = defaulted && raw.is_some();
        if numeric {
            self.row(key, destination, Some(Normalization::SourceNumeric))?;
        }
        if defaulted {
            self.row(
                key,
                destination,
                Some(if missing && source_default {
                    Normalization::SourceDefault
                } else {
                    Normalization::NativeDefault
                }),
            )?;
        } else if setter {
            self.row(key, destination, Some(Normalization::SourceSetter))?;
        } else if source_scalar.is_some_and(|before| before.to_bits() != final_scalar.to_bits()) {
            self.row(key, destination, Some(Normalization::SourceType))?;
            if source_scalar.is_some_and(|before| before == 0.0 && final_scalar == 0.0) {
                // Report V4 already uses SourceType plus this named policy for
                // native positive-zero canonicalization, independently of V1.
                self.native_zero
                    .push((field_path(&self.record, key)?, destination.to_owned()));
            }
        } else if !numeric {
            self.row(key, destination, None)?;
        }
        if rejected {
            self.transfers
                .last_mut()
                .ok_or(InstrumentControlsError::Destination)?
                .origin = super::metadata::TransferOrigin::RejectedSource;
        }
        if matches!(law, NumericLaw::Transpose) && final_scalar.abs() > 24.0 {
            self.capabilities.push((
                field_path(&self.record, key)?,
                "v1_instrument_transpose_setter_difference",
            ));
        }
        Ok(value)
    }
    fn exact<T: DeserializeOwned>(
        &mut self,
        key: &str,
        destination: &str,
        default: &str,
        source_default: bool,
    ) -> Result<T, InstrumentControlsError> {
        let field = self.record.field(key)?;
        let parsed = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<T>(field.raw()).ok());
        let rejected = field.is_some() && parsed.is_none();
        let reason = if parsed.is_some() {
            None
        } else {
            Some(if field.is_none() && source_default {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            })
        };
        let value = match parsed {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        self.row(key, destination, reason)?;
        if rejected {
            self.transfers
                .last_mut()
                .ok_or(InstrumentControlsError::Destination)?
                .origin = super::metadata::TransferOrigin::RejectedSource;
        }
        Ok(value)
    }
}
#[derive(Deserialize)]
enum SourceAllocation {
    Polyphonic,
    Mono,
    Legato,
    Unison,
}
#[derive(Deserialize)]
enum SourceStealing {
    None,
    Oldest,
    Quietest,
    LowestPriority,
    SameNote,
}
fn category(code: u8) -> InstrumentCategory {
    match code {
        1 => InstrumentCategory::Drums,
        2 => InstrumentCategory::Bass,
        3 => InstrumentCategory::Pad,
        4 => InstrumentCategory::Lead,
        5 => InstrumentCategory::Arp,
        6 => InstrumentCategory::Keys,
        7 => InstrumentCategory::Fx,
        _ => InstrumentCategory::Uncategorized,
    }
}
/// Stage only source-owned scalar controls. No source cursor, display order or
/// unvalidated source identity can select a native owner or allocation authority.
pub fn convert_instrument_controls(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    source_id: LegacyInstrumentId,
    limit: SourceRecordFieldCount,
) -> Result<ConvertedInstrumentControls, InstrumentControlsError> {
    let source = owners.census().source();
    let key = ProjectOwnerKey::Instrument(source_id);
    let owner = match owners.resolve(source, allocation, authority, key)? {
        ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) => *owner,
        ReservedOwnerResolution::Reserved(_) => {
            return Err(ProjectReservationError::Invariant.into());
        }
        _ => return Err(InstrumentControlsError::OwnerUnavailable),
    };
    let ProjectOwnerResolution::Unique(path) = owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(ProjectReservationError::Invariant.into());
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        limit,
    )?;
    let mut reader = Reader {
        record,
        transfers: Vec::new(),
        native_zero: Vec::new(),
        capabilities: Vec::new(),
    };
    let name = text(
        Some(&reader.record),
        reader.record.path(),
        "name",
        "/name",
        "",
        false,
        &mut reader.transfers,
    )?;
    let description = text(
        Some(&reader.record),
        reader.record.path(),
        "description",
        "/description",
        "",
        true,
        &mut reader.transfers,
    )?;
    let category = reader.mapped("category", "/category", "0", true, category)?;
    let color = super::patch_metadata::color(&reader.record, &mut reader.transfers)?;
    let midi_channel = reader.mapped(
        "channel",
        "/performance/midi_channel",
        "0",
        false,
        |value: u8| {
            if value == 0 {
                Ok(MidiChannelSelection::Omni {})
            } else {
                let clamped = MidiChannel::new(value).as_u8();
                synth_core_v2::MidiChannel::new(clamped)
                    .map(MidiChannelSelection::Channel)
                    .map_err(|_| InstrumentControlsError::Destination)
            }
        },
    )??;
    let raw_range: [u8; 2] =
        reader.exact("key_range", "/performance/key_range", "[0,127]", true)?;
    // Source tuple order is normalized by the actual KeyRange constructor.
    let a = synth_core_v2::MidiNote::new(MidiNote::new(raw_range[0]).as_u8())
        .map_err(|_| InstrumentControlsError::Destination)?;
    let b = synth_core_v2::MidiNote::new(MidiNote::new(raw_range[1]).as_u8())
        .map_err(|_| InstrumentControlsError::Destination)?;
    let (low, high) = if a <= b { (a, b) } else { (b, a) };
    let key_range = KeyRange::new(low, high).map_err(|_| InstrumentControlsError::Destination)?;
    // The source tuple becomes a named native range even when its values agree.
    if reader.record.field("key_range")?.is_some()
        && let Some(row) = reader.transfers.last_mut()
        && row.normalization.is_none()
    {
        row.normalization = Some(Normalization::SourceType);
    }
    if let Some(field) = reader.record.field("key_range")?
        && serde_json::from_str::<[u8; 2]>(field.raw()).is_ok()
    {
        let names = if a <= b {
            ["low", "high"]
        } else {
            ["high", "low"]
        };
        for (index, name) in names.into_iter().enumerate() {
            reader.transfers.push(Transfer {
                origin: super::metadata::TransferOrigin::ProjectProjection,
                source: field.path().member(&index.to_string()),
                destination: format!("/performance/key_range/{name}"),
                normalization: Some(Normalization::SourceType),
            });
        }
    }
    let transpose = reader.scalar(
        "transpose",
        "/performance/transpose",
        "0.0",
        true,
        NumericLaw::Transpose,
    )?;
    let mut voices = reader.exact::<u8>("max_voices", "/performance/max_voices", "8", true)?;
    if voices == 0 {
        voices = 1;
        if let Some(row) = reader.transfers.last_mut() {
            row.normalization = Some(Normalization::SourceType);
        }
    }
    if voices > 128 {
        reader.capabilities.push((
            field_path(&reader.record, "max_voices")?,
            "v1_instrument_voice_count_type_difference",
        ));
    }
    let max_voices = VoiceLimit::try_from(u32::from(voices))
        .map_err(|_| InstrumentControlsError::Destination)?;
    let allocation_mode = reader.mapped(
        "allocation_mode",
        "/performance/allocation_mode",
        "\"Polyphonic\"",
        true,
        |mode| match mode {
            SourceAllocation::Polyphonic => AllocationMode::Polyphonic,
            SourceAllocation::Mono => AllocationMode::Mono,
            SourceAllocation::Legato => AllocationMode::Legato,
            SourceAllocation::Unison => AllocationMode::Unison,
        },
    )?;
    let stealing_strategy = reader.mapped(
        "stealing_strategy",
        "/performance/stealing_strategy",
        "\"Oldest\"",
        true,
        |mode| match mode {
            SourceStealing::None => StealingStrategy::None,
            SourceStealing::Oldest => StealingStrategy::Oldest,
            SourceStealing::Quietest => StealingStrategy::Quietest,
            SourceStealing::LowestPriority => StealingStrategy::LowestPriority,
            SourceStealing::SameNote => StealingStrategy::SameNote,
        },
    )?;
    let oversampling = reader.mapped(
        "oversampling",
        "/performance/oversampling",
        "1",
        true,
        |code: u8| match code {
            2 => Oversampling::Two,
            4 => Oversampling::Four,
            _ => Oversampling::One,
        },
    )?;
    let unison_detune = reader.scalar(
        "unison_detune",
        "/performance/unison_detune",
        "10.0",
        true,
        NumericLaw::Cents,
    )?;
    let unison_spread = reader.scalar(
        "unison_spread",
        "/performance/unison_spread",
        "0.0",
        true,
        NumericLaw::Unit,
    )?;
    let velocity_amp_sensitivity = reader.scalar(
        "velocity_amp_sensitivity",
        "/performance/velocity_amp_sensitivity",
        "1.0",
        true,
        NumericLaw::Unit,
    )?;
    let velocity_filter_sensitivity: UnitValue = reader.scalar(
        "velocity_filter_sensitivity",
        "/performance/velocity_filter_sensitivity",
        "0.0",
        true,
        NumericLaw::Unit,
    )?;
    if velocity_filter_sensitivity.as_normalized().as_f32() != 0.0 {
        reader.capabilities.push((
            field_path(&reader.record, "velocity_filter_sensitivity")?,
            "native_velocity_filter_cutoff_difference",
        ));
    }
    let volume = reader.scalar(
        "volume",
        "/channel/mix/volume",
        "1.0",
        false,
        NumericLaw::Gain,
    )?;
    let pan: Pan = reader.scalar("pan", "/channel/mix/pan", "0.0", false, NumericLaw::Pan)?;
    let mute = reader.exact("muted", "/channel/mix/mute", "false", false)?;
    let ignored = reader
        .record
        .field("solo")?
        .map(|field| vec![field.path().clone()])
        .unwrap_or_default();
    Ok(ConvertedInstrumentControls {
        source: source.clone(),
        owner,
        values: InstrumentControls {
            name,
            description,
            category,
            color,
            mix: ChannelMix { volume, pan, mute },
            midi_channel,
            key_range,
            transpose,
            max_voices,
            allocation_mode,
            stealing_strategy,
            oversampling,
            unison_detune,
            unison_spread,
            velocity_amp_sensitivity,
            velocity_filter_sensitivity,
        },
        transfers: reader.transfers,
        native_zero: reader.native_zero,
        ignored,
        capabilities: reader.capabilities,
    })
}
