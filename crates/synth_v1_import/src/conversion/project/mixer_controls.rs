//! Shared checked mixer leaves; owner/reference construction remains separate.
use super::{
    ProjectSourceRecord, SourceRecordError,
    metadata::{Transfer, field_path, text},
};
use crate::conversion::{
    parameters::decimal_changed,
    report::{Normalization, Omission},
    source::JsonPointer,
};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use std::collections::BTreeMap;
use synth_core::{BipolarValue, NormalizedValue};
use synth_project_v2::{
    document::{TrackMetadata, TrackPerformanceMix},
    sampling::UnitValue,
    values::{Pan, ProjectColor},
};
#[derive(Debug, Clone, Copy)]
#[must_use]
pub(super) enum MixerSourceKind {
    Track,
    Return,
}
#[derive(Debug, thiserror::Error)]
pub(super) enum MixerControlError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Deserialize)]
struct SourceMixerColor {
    r: u8,
    g: u8,
    b: u8,
}

pub(super) struct MixerControlFields {
    kind: MixerSourceKind,
    pub(super) record: ProjectSourceRecord,
    pub(super) transfers: Vec<Transfer>,
    pub(super) native_zero: Vec<(JsonPointer, String)>,
    pub(super) omitted: Vec<(JsonPointer, Omission)>,
}
impl MixerControlFields {
    pub(super) fn row(
        &mut self,
        key: &str,
        destination: &str,
        normalization: Option<Normalization>,
    ) -> Result<(), SourceRecordError> {
        self.transfers.push(Transfer {
            origin: super::metadata::TransferOrigin::field(&self.record, key)?,
            source: field_path(&self.record, key)?,
            destination: destination.into(),
            normalization,
        });
        Ok(())
    }
    pub(super) fn scalar<T: DeserializeOwned + Serialize>(
        &mut self,
        key: &str,
        destination: &str,
        default: &str,
        normalize: fn(f32) -> f32,
    ) -> Result<T, MixerControlError> {
        let field = self.record.field(key)?;
        let raw = field.as_ref().map(|field| field.raw());
        let scalar = raw.and_then(|raw| serde_json::from_str::<f32>(raw).ok());
        let authored = raw.and_then(|raw| crate::legacy_json::parse_legacy_value::<T>(raw).ok());
        let normalized = scalar.map(normalize).filter(|value| value.is_finite());
        let fallback = match normalized {
            Some(value) => serde_json::from_str::<T>(&serde_json::to_string(&value)?).ok(),
            None => None,
        };
        let selected = authored.or(fallback);
        let defaulted = selected.is_none();
        let rejected = defaulted && raw.is_some();
        let value = match selected {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        let final_scalar: f32 = serde_json::from_str(&serde_json::to_string(&value)?)?;
        let numeric = raw
            .zip(scalar)
            .is_some_and(|(raw, value)| decimal_changed(raw, value));
        if numeric {
            self.row(key, destination, Some(Normalization::SourceNumeric))?;
        }
        if defaulted {
            self.row(key, destination, Some(Normalization::NativeDefault))?;
        } else if scalar.is_some_and(|value| value.to_bits() != final_scalar.to_bits()) {
            self.row(key, destination, Some(Normalization::SourceType))?;
            if scalar.is_some_and(|value| value == 0.0 && final_scalar == 0.0) {
                self.native_zero
                    .push((field_path(&self.record, key)?, destination.to_owned()));
            }
        } else if !numeric {
            self.row(key, destination, None)?;
        }
        if rejected {
            self.transfers
                .last_mut()
                .ok_or(SourceRecordError::Context)?
                .origin = super::metadata::TransferOrigin::RejectedSource;
        }
        Ok(value)
    }
}

impl MixerControlFields {
    pub(super) fn metadata(&mut self) -> Result<TrackMetadata, MixerControlError> {
        let path = self.record.path();
        let name = text(
            Some(&self.record),
            path,
            "name",
            "/metadata/name",
            "",
            false,
            &mut self.transfers,
        )?;
        let description = text(
            Some(&self.record),
            path,
            "description",
            "/metadata/description",
            "",
            true,
            &mut self.transfers,
        )?;
        let color_field = self.record.field("color")?;
        let color = color_field
            .as_ref()
            .and_then(|field| serde_json::from_str::<SourceMixerColor>(field.raw()).ok());
        let color_normalization = if color.is_some() {
            Normalization::SourceType
        } else if color_field.is_none() && matches!(self.kind, MixerSourceKind::Return) {
            Normalization::SourceDefault
        } else {
            Normalization::NativeDefault
        };
        let rejected_color = color_field.is_some() && color.is_none();
        if color.is_some()
            && let Some(field) = &color_field
        {
            for (name, index) in [("r", 0), ("g", 1), ("b", 2)] {
                let source = if field.raw().starts_with('[') {
                    field.path().member(&index.to_string())
                } else {
                    field.path().member(name)
                };
                self.transfers.push(Transfer {
                    origin: super::metadata::TransferOrigin::ProjectProjection,
                    source,
                    destination: format!("/metadata/color/{index}"),
                    normalization: Some(Normalization::SourceType),
                });
            }
        }
        let rgb = color.unwrap_or(SourceMixerColor {
            r: 100,
            g: 100,
            b: 255,
        });
        if let Some(field) = &color_field
            && field.raw().starts_with('{')
        {
            let members: BTreeMap<String, &serde_json::value::RawValue> =
                serde_json::from_str(field.raw())?;
            for key in members
                .keys()
                .filter(|key| !matches!(key.as_str(), "r" | "g" | "b"))
            {
                self.omitted
                    .push((field.path().member(key), Omission::UnknownField));
            }
        }
        self.row("color", "/metadata/color", Some(color_normalization))?;
        if rejected_color {
            self.transfers
                .last_mut()
                .ok_or(SourceRecordError::Context)?
                .origin = super::metadata::TransferOrigin::RejectedSource;
        }
        Ok(TrackMetadata {
            name,
            description,
            color: ProjectColor::new([rgb.r, rgb.g, rgb.b, 255]),
        })
    }
    pub(super) fn mix(&mut self) -> Result<TrackPerformanceMix, MixerControlError> {
        let volume: UnitValue = self.scalar("volume", "/mix/volume", "1.0", |value| {
            NormalizedValue::new(value).as_f32()
        })?;
        let pan: Pan = self.scalar("pan", "/mix/pan", "0.0", |value| {
            BipolarValue::new(value).as_f32()
        })?;
        let field = self.record.field("mute")?;
        let missing = field.is_none();
        let mute = field.and_then(|field| serde_json::from_str::<bool>(field.raw()).ok());
        self.row(
            "mute",
            "/mix/mute",
            mute.is_none()
                .then_some(if missing && matches!(self.kind, MixerSourceKind::Return) {
                    Normalization::SourceDefault
                } else {
                    Normalization::NativeDefault
                }),
        )?;
        if !missing && mute.is_none() {
            self.transfers
                .last_mut()
                .ok_or(SourceRecordError::Context)?
                .origin = super::metadata::TransferOrigin::RejectedSource;
        }
        Ok(TrackPerformanceMix {
            volume,
            pan,
            mute: mute.unwrap_or(false),
        })
    }
}

impl MixerControlFields {
    pub(super) fn new(record: ProjectSourceRecord, kind: MixerSourceKind) -> Self {
        Self {
            record,
            kind,
            transfers: Vec::new(),
            native_zero: Vec::new(),
            omitted: Vec::new(),
        }
    }
}
