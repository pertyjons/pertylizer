use super::*;
use crate::conversion::parameters::decimal_changed;
use serde::{Serialize, de::DeserializeOwned};
use synth_project_v2::{
    timeline::LoopMode,
    values::{LinearGain, Transpose},
};
impl State {
    fn field(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        id: PlacementId,
        field: &'static str,
        reason: Option<Normalization>,
        policy: String,
    ) -> Result<(), ProjectArrangementError> {
        self.rows.push(Row::Field {
            origin: if record.field(key)?.is_some() {
                FieldOrigin::Source
            } else {
                FieldOrigin::DefaultAnchor
            },
            source: metadata::field_path(record, key)?,
            id,
            field,
            reason,
            policy,
        });
        Ok(())
    }
    fn scalar<T: DeserializeOwned + Serialize>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &'static str,
        id: PlacementId,
        default: &str,
    ) -> Result<T, ProjectArrangementError> {
        let field = record.field(key)?;
        let raw = field.as_ref().map(|field| field.raw());
        let source = raw.and_then(|raw| serde_json::from_str::<f32>(raw).ok());
        let selected = match source.filter(|value| value.is_finite()) {
            Some(source) => serde_json::from_str::<T>(&serde_json::to_string(&source)?).ok(),
            None => None,
        };
        let defaulted = selected.is_none();
        let value = match selected {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        let native: f32 = serde_json::from_str(&serde_json::to_string(&value)?)?;
        let numeric = raw
            .zip(source)
            .is_some_and(|(raw, source)| decimal_changed(raw, source));
        if numeric {
            self.field(
                record,
                key,
                id,
                key,
                Some(Normalization::SourceNumeric),
                "v1_direct_binary32_decode_v1".into(),
            )?;
        }
        if defaulted {
            if raw.is_some() {
                self.rows
                    .push(Row::RejectedValue(metadata::field_path(record, key)?));
            }
            self.field(
                record,
                key,
                id,
                key,
                Some(Normalization::NativeDefault),
                format!("native_arrangement_{key}_default_v1"),
            )?;
        } else if source.is_some_and(|source| source.to_bits() != native.to_bits()) {
            self.field(
                record,
                key,
                id,
                key,
                Some(Normalization::SourceType),
                "native_zero_canonicalization_v1".into(),
            )?;
        } else if !numeric {
            self.field(record, key, id, key, None, String::new())?;
        }
        Ok(value)
    }
    pub(super) fn build(
        &mut self,
        record: &ProjectSourceRecord,
        pattern: PatternId,
        track: TrackId,
        length: ClipLength,
        allocation: &mut AllocationBatch,
    ) -> Result<Option<PatternPlacement>, ProjectArrangementError> {
        let window = super::super::placement_window::PlacementWindow::capture(record)?;
        let override_field = record.field("length_override")?;
        let decoded = window.decoded_length();
        let length_override = window.length_override();
        let start = window.start();
        if !window.end_is_representable(length) {
            self.rows.push(Row::OmittedValue(
                record.path().clone(),
                Omission::InvalidTopology,
            ));
            return Ok(None);
        }
        let id = allocation.allocate()?;
        self.rows.push(Row::Identity(record.path().clone(), id));
        self.rows.push(Row::Field {
            origin: FieldOrigin::DefaultAnchor,
            source: record.path().clone(),
            id,
            field: "id",
            reason: Some(Normalization::SourceType),
            policy: "v1_arrangement_fresh_occurrence_identity_v1".into(),
        });
        self.field(
            record,
            "pattern_id",
            id,
            "pattern",
            Some(Normalization::SourceType),
            "v1_arrangement_pattern_binding_v1".into(),
        )?;
        self.field(
            record,
            "track_id",
            id,
            "track",
            Some(Normalization::SourceType),
            "v1_arrangement_instrument_track_binding_v1".into(),
        )?;
        let valid_start = window.decoded_start().is_some();
        if !valid_start && record.field("start")?.is_some() {
            self.rows
                .push(Row::RejectedValue(metadata::field_path(record, "start")?));
        }
        self.field(
            record,
            "start",
            id,
            "start",
            (!valid_start).then_some(Normalization::NativeDefault),
            "native_arrangement_start_zero_v1".into(),
        )?;
        let override_reason = match (&override_field, decoded) {
            (None, _) => Some(Normalization::SourceDefault),
            (_, None) => Some(Normalization::NativeAbsence),
            (Some(field), Some(Some(_))) if serde_json::from_str::<u32>(field.raw()).is_err() => {
                Some(Normalization::SourceRepair)
            }
            _ => None,
        };
        if override_field.is_some() && decoded.is_none() {
            self.rows.push(Row::RejectedValue(metadata::field_path(
                record,
                "length_override",
            )?));
        }
        self.field(
            record,
            "length_override",
            id,
            "length_override",
            override_reason,
            match override_reason {
                Some(Normalization::SourceDefault) => {
                    "v1_arrangement_length_source_default_none_v1"
                }
                Some(Normalization::NativeAbsence) => {
                    "native_arrangement_invalid_length_absence_v1"
                }
                Some(Normalization::SourceRepair) => "v1_arrangement_length_native_width_repair_v1",
                _ => "v1_arrangement_length_exact_v1",
            }
            .into(),
        )?;
        let loop_field = record.field("loop_mode")?;
        let loop_mode = loop_field
            .as_ref()
            .and_then(|field| serde_json::from_str::<LoopMode>(field.raw()).ok());
        if let Some(source) = loop_field
            .as_ref()
            .and_then(|field| field.unit_variant_path::<LoopMode>())
        {
            self.rows.push(Row::Field {
                origin: FieldOrigin::ProjectProjection,
                source,
                id,
                field: "loop_mode",
                reason: Some(Normalization::SourceType),
                policy: "v1_arrangement_unit_loop_mode_payload_v1".into(),
            });
        }
        let loop_reason = if loop_mode.is_some() {
            None
        } else {
            Some(if loop_field.is_none() {
                Normalization::SourceDefault
            } else {
                Normalization::NativeDefault
            })
        };
        if loop_field.is_some() && loop_mode.is_none() {
            self.rows.push(Row::RejectedValue(metadata::field_path(
                record,
                "loop_mode",
            )?));
        }
        self.field(
            record,
            "loop_mode",
            id,
            "loop_mode",
            loop_reason,
            if loop_field.is_none() {
                "v1_arrangement_loop_repeat_source_default_v1"
            } else {
                "native_arrangement_loop_repeat_default_v1"
            }
            .into(),
        )?;
        let transpose = self.scalar::<Transpose>(record, "transpose", id, "0.0")?;
        let gain = self.scalar::<LinearGain>(record, "gain", id, "1.0")?;
        self.rows.extend(
            record
                .unknown_fields()
                .cloned()
                .map(|path| Row::OmittedValue(path, Omission::UnknownField)),
        );
        self.rows.push(Row::Unqualified(record.path().clone(), id));
        Ok(Some(PatternPlacement {
            id,
            pattern,
            track,
            start,
            length_override,
            loop_mode: loop_mode.unwrap_or(LoopMode::Repeat),
            transpose,
            gain,
            node_bindings: Vec::new(),
        }))
    }
}
