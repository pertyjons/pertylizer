//! Field-local authored selection. These defaults belong to conversion policy.
use super::*;
use serde::{Serialize, de::DeserializeOwned};
use synth_project_v2::sampling::UnitValue;

#[derive(Clone, Copy)]
pub(super) enum Wire {
    Plain,
    Float,
    U32,
    U8,
}
fn decode<T: DeserializeOwned>(raw: &str, wire: Wire) -> Option<T> {
    if matches!(wire, Wire::Float) && raw != "null" {
        // Source scalar newtypes deserialize directly as f32. Underflow is a
        // source zero; the checked native type then owns finiteness and range.
        let source = serde_json::from_str::<f32>(raw).ok()?;
        if !source.is_finite() {
            return None;
        }
        let encoded = serde_json::to_string(&source).ok()?;
        serde_json::from_str(&encoded).ok()
    } else {
        serde_json::from_str(raw).ok()
    }
}
// Serde's externally tagged unit variants accept both a string and a
// single-entry object with a null payload. Read at most that one entry.
pub(super) struct SourceVariant(pub(super) String);
impl<'de> serde::Deserialize<'de> for SourceVariant {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct VariantVisitor;
        impl<'de> serde::de::Visitor<'de> for VariantVisitor {
            type Value = SourceVariant;
            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("a unit variant string or one null-valued variant tag")
            }
            fn visit_str<E: serde::de::Error>(self, value: &str) -> Result<Self::Value, E> {
                Ok(SourceVariant(value.into()))
            }
            fn visit_map<A: serde::de::MapAccess<'de>>(
                self,
                mut map: A,
            ) -> Result<Self::Value, A::Error> {
                let Some((key, ())) = map.next_entry::<String, ()>()? else {
                    return Err(serde::de::Error::custom("missing unit variant tag"));
                };
                if map.next_key::<serde::de::IgnoredAny>()?.is_some() {
                    return Err(serde::de::Error::custom("multiple unit variant tags"));
                }
                Ok(SourceVariant(key))
            }
        }
        deserializer.deserialize_any(VariantVisitor)
    }
}
impl State {
    pub(super) fn transfer(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        reason: Option<Normalization>,
    ) -> Result<(), ProjectPatternsError> {
        let policy = policy(record.kind(), key, reason);
        self.transfer_policy(record, key, destination, reason, policy)
    }
    pub(super) fn transfer_policy(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        reason: Option<Normalization>,
        policy: String,
    ) -> Result<(), ProjectPatternsError> {
        if matches!(
            reason,
            Some(
                Normalization::NativeDefault
                    | Normalization::NativeAbsence
                    | Normalization::SourceRepair
            )
        ) {
            self.repairs += 1;
        }
        self.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::field(record, key)?,
                source: metadata::field_path(record, key)?,
                destination,
                normalization: reason,
            },
            policy,
        ));
        Ok(())
    }
    fn numeric_rows<T: Serialize>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        value: &T,
        reason: Option<Normalization>,
    ) -> Result<(), ProjectPatternsError> {
        let field = record.field(key)?;
        let source = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<f32>(field.raw()).ok());
        let numeric = field.as_ref().zip(source).is_some_and(|(field, value)| {
            crate::conversion::parameters::decimal_changed(field.raw(), value)
        });
        if numeric {
            self.transfer(
                record,
                key,
                destination.clone(),
                Some(Normalization::SourceNumeric),
            )?;
        }
        if reason.is_some() {
            self.transfer(record, key, destination, reason)?;
            return Ok(());
        }
        let final_scalar = serde_json::from_str::<f32>(&serde_json::to_string(value)?).ok();
        let changed = source
            .zip(final_scalar)
            .is_some_and(|(source, native)| source.to_bits() != native.to_bits());
        if changed {
            let zero = source
                .zip(final_scalar)
                .is_some_and(|(source, native)| source == 0.0 && native == 0.0);
            let policy = if zero {
                "native_zero_canonicalization_v1".into()
            } else {
                policy(record.kind(), key, Some(Normalization::SourceType))
            };
            self.transfer_policy(
                record,
                key,
                destination,
                Some(Normalization::SourceType),
                policy,
            )?;
        } else if !numeric {
            self.transfer(record, key, destination, None)?;
        }
        Ok(())
    }
    pub(super) fn value<T: DeserializeOwned + Serialize>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        default: &str,
        source_default: bool,
        wire: Wire,
    ) -> Result<T, ProjectPatternsError> {
        let field = record.field(key)?;
        let parsed = field
            .as_ref()
            .and_then(|field| decode::<T>(field.raw(), wire));
        let reason = match (&field, &parsed) {
            (None, _) if source_default => Some(Normalization::SourceDefault),
            (_, None) => Some(Normalization::NativeDefault),
            (Some(field), Some(_)) => match wire {
                Wire::Plain => None,
                Wire::Float => None,
                Wire::U32 if serde_json::from_str::<u32>(field.raw()).is_err() => {
                    Some(Normalization::SourceRepair)
                }
                Wire::U8 if serde_json::from_str::<u8>(field.raw()).is_err() => {
                    Some(Normalization::SourceRepair)
                }
                Wire::U32 | Wire::U8 => None,
            },
            _ => Some(Normalization::NativeDefault),
        };
        if parsed.is_none() {
            self.reject_field(record, key)?;
        }
        let value = match parsed {
            Some(value) => value,
            None => serde_json::from_str(default)?,
        };
        if matches!(wire, Wire::Float) {
            self.numeric_rows(record, key, destination, &value, reason)?;
        } else {
            self.transfer(record, key, destination, reason)?;
        }
        Ok(value)
    }
    pub(super) fn optional<T: DeserializeOwned + Serialize>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        wire: Wire,
        source_default: bool,
    ) -> Result<Option<T>, ProjectPatternsError> {
        let field = record.field(key)?;
        let parsed = field
            .as_ref()
            .and_then(|field| decode::<Option<T>>(field.raw(), wire));
        let reason = match (&field, &parsed) {
            (None, _) => Some(if source_default {
                Normalization::SourceDefault
            } else {
                Normalization::NativeAbsence
            }),
            (_, None) => Some(Normalization::NativeAbsence),
            (_, Some(None)) => None,
            (Some(field), Some(Some(_))) => match wire {
                Wire::Float => None,
                Wire::U32 if serde_json::from_str::<u32>(field.raw()).is_err() => {
                    Some(Normalization::SourceRepair)
                }
                _ => None,
            },
        };
        if parsed.is_none() {
            self.reject_field(record, key)?;
        }
        let value = parsed.flatten();
        if matches!(wire, Wire::Float) {
            self.numeric_rows(record, key, destination, &value, reason)?;
        } else {
            self.transfer(record, key, destination, reason)?;
        }
        Ok(value)
    }
    pub(super) fn unit(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        default: &str,
        source_default: bool,
        optional: bool,
    ) -> Result<Option<UnitValue>, ProjectPatternsError> {
        let field = record.field(key)?;
        let explicit_null = field.as_ref().is_some_and(|field| field.raw() == "null");
        let source = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<f32>(field.raw()).ok());
        let native = source.and_then(|value| {
            UnitValue::try_from(synth_core::NormalizedValue::new(value).as_f32()).ok()
        });
        if native.is_none() && !(explicit_null && optional) {
            self.reject_field(record, key)?;
        }
        let reason = if field.is_none() && source_default {
            Some(Normalization::SourceDefault)
        } else if explicit_null && optional {
            None
        } else if native.is_none() {
            Some(if optional {
                Normalization::NativeAbsence
            } else {
                Normalization::NativeDefault
            })
        } else if source.is_some_and(|value| !(0.0..=1.0).contains(&value)) {
            Some(Normalization::SourceSetter)
        } else {
            None
        };
        let value = if optional {
            native
        } else {
            Some(match native {
                Some(value) => value,
                None => serde_json::from_str(default)?,
            })
        };
        self.numeric_rows(record, key, destination, &value, reason)?;
        Ok(value)
    }
    pub(super) fn variant<T: DeserializeOwned>(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        default: &str,
        source_default: bool,
        variants: &[(&str, &str)],
    ) -> Result<T, ProjectPatternsError> {
        let field = record.field(key)?;
        let token = field
            .as_ref()
            .and_then(|field| serde_json::from_str::<SourceVariant>(field.raw()).ok());
        let selected = token.as_ref().and_then(|token| {
            variants
                .iter()
                .find(|(source, _)| *source == token.0)
                .map(|(_, native)| *native)
        });
        let reason = if selected.is_some() {
            Normalization::SourceType
        } else if field.is_none() && source_default {
            Normalization::SourceDefault
        } else {
            Normalization::NativeDefault
        };
        if selected.is_none() {
            self.reject_field(record, key)?;
        } else if let Some(field) = &field
            && field.raw().starts_with('{')
            && let Some(token) = &token
        {
            self.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::ProjectProjection,
                    source: field.path().member(&token.0),
                    destination: destination.clone(),
                    normalization: Some(Normalization::SourceType),
                },
                policy(record.kind(), key, Some(Normalization::SourceType)),
            ));
        }
        self.transfer(record, key, destination, Some(reason))?;
        Ok(serde_json::from_str(&serde_json::to_string(
            selected.unwrap_or(default),
        )?)?)
    }
    pub(super) fn block(
        &self,
        record: &ProjectSourceRecord,
        key: &str,
        kind: ProjectRecordKind,
    ) -> Result<Option<ProjectSourceRecord>, ProjectPatternsError> {
        let Some(field) = record.field(key)? else {
            return Ok(None);
        };
        if !field.raw().starts_with(['{', '[']) {
            return Ok(None);
        }
        Ok(Some(ProjectSourceRecord::capture(
            self.source.clone(),
            field.path().clone(),
            kind,
            self.fields,
        )?))
    }
    pub(super) fn absent_block(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
    ) -> Result<(), ProjectPatternsError> {
        let field = record.field(key)?;
        let reason = match field {
            None => Some(Normalization::SourceDefault),
            Some(field) if field.raw() == "null" => None,
            Some(_) => Some(Normalization::NativeAbsence),
        };
        if record
            .field(key)?
            .is_some_and(|field| field.raw() != "null")
        {
            self.reject_field(record, key)?;
        }
        self.transfer(record, key, destination, reason)
    }
    pub(super) fn reject_field(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
    ) -> Result<(), ProjectPatternsError> {
        if let Some(field) = record.field(key)? {
            self.rows.push(Row::RejectedValue(field.path().clone()));
        }
        Ok(())
    }
    pub(super) fn unknown(&mut self, record: &ProjectSourceRecord) {
        self.rows.extend(
            record
                .unknown_fields()
                .cloned()
                .map(|path| Row::Omitted(path, Omission::UnknownField)),
        );
    }
}

fn policy(kind: ProjectRecordKind, key: &str, reason: Option<Normalization>) -> String {
    let context = match kind {
        ProjectRecordKind::Pattern => "pattern",
        ProjectRecordKind::PatternNote => "note",
        ProjectRecordKind::NoteGlide => "note_glide",
        ProjectRecordKind::NoteGlideFrom => "note_glide_from",
        ProjectRecordKind::NoteExpression => "note_expression",
        ProjectRecordKind::NoteVibrato => "note_vibrato",
        ProjectRecordKind::NoteOrnament => "note_ornament",
        ProjectRecordKind::RackScale => "rack_scale",
        ProjectRecordKind::RackChord => "rack_chord",
        ProjectRecordKind::RackArpeggiator => "rack_arpeggiator",
        ProjectRecordKind::RackHumanize => "rack_humanize",
        ProjectRecordKind::RackRate => "rack_rate",
        ProjectRecordKind::NoteGraph => "note_graph",
        ProjectRecordKind::NoteEuclidean => "note_euclidean",
        ProjectRecordKind::NoteProbability => "note_probability",
        ProjectRecordKind::NoteLfo => "note_lfo",
        ProjectRecordKind::NoteSteps => "note_steps",
        ProjectRecordKind::NoteEnvelope => "note_envelope",
        ProjectRecordKind::NoteScript => "note_script",
        ProjectRecordKind::NoteDelay => "note_delay",
        ProjectRecordKind::NoteRatchet => "note_ratchet",
        ProjectRecordKind::NoteEdge => "note_edge",
        ProjectRecordKind::NotePosition => "note_position",
        ProjectRecordKind::NoteColor => "note_color",
        _ => "pattern_material",
    };
    let suffix = match reason {
        Some(Normalization::SourceNumeric) => return "v1_direct_binary32_decode_v1".into(),
        Some(Normalization::SourceDefault) => "source_default",
        Some(Normalization::NativeDefault) => "native_default",
        Some(Normalization::NativeAbsence) => "native_absence",
        Some(Normalization::SourceRepair) => "native_repair",
        Some(Normalization::SourceSetter) => "unit_clamp",
        Some(Normalization::SourceType) => "native_representation",
        None => return String::new(),
    };
    format!(
        "v1_import_{context}_{}_{suffix}_v1",
        key.to_ascii_lowercase()
    )
}
