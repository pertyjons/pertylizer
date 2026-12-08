//! Clip-relative point projection; target ownership and occurrence joins are separate.
use super::{
    ProjectRecordKind, ProjectSourceRecord, SourceAutomationArray, SourceAutomationError,
    SourceAutomationLane, SourceRecordFieldCount, SourceRecordShape, metadata::field_path,
};
use crate::conversion::{
    parameters::decimal_changed,
    report::{Normalization, Omission},
    source::JsonPointer,
};
use synth_project_v2::{
    automation::{AutomationCurve, CurveStrength},
    notes::ClipTick,
    sampling::UnitValue,
    timeline::ClipPoint,
};

#[derive(Debug, Clone, Copy)]
pub enum AutomationPointField {
    Points,
    Time,
    Value,
    Curve,
    CurveStrength,
}
/// Provenance of the input that produced one deferred point disposition.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub enum AutomationPointOrigin {
    Source,
    DefaultAnchor,
    ProjectProjection,
}
impl AutomationPointOrigin {
    pub(super) const fn transfer_origin(self) -> super::metadata::TransferOrigin {
        match self {
            Self::Source => super::metadata::TransferOrigin::Source,
            Self::DefaultAnchor => super::metadata::TransferOrigin::DefaultAnchor,
            Self::ProjectProjection => super::metadata::TransferOrigin::ProjectProjection,
        }
    }
}
/// Deferred field addresses are resolved only after the owning lane has its
/// final native identity and position. A point index is never persistent identity.
#[derive(Debug)]
pub enum AutomationPointDisposition {
    Transfer {
        origin: AutomationPointOrigin,
        source: JsonPointer,
        point: Option<usize>,
        field: AutomationPointField,
        reason: Option<Normalization>,
        policy: &'static str,
    },
    Omitted {
        source: JsonPointer,
        reason: Omission,
    },
}
#[derive(Debug)]
#[must_use]
pub struct PreparedAutomationPoints {
    points: Vec<ClipPoint>,
    dispositions: Vec<AutomationPointDisposition>,
}
impl PreparedAutomationPoints {
    pub fn points(&self) -> &[ClipPoint] {
        &self.points
    }
    pub fn dispositions(&self) -> &[AutomationPointDisposition] {
        &self.dispositions
    }
    pub(crate) fn into_parts(self) -> (Vec<ClipPoint>, Vec<AutomationPointDisposition>) {
        (self.points, self.dispositions)
    }
}
type Event = AutomationPointDisposition;

fn omitted(events: &mut Vec<Event>, source: JsonPointer, reason: Omission) {
    events.push(Event::Omitted { source, reason });
}
fn transfer(
    events: &mut Vec<Event>,
    origin: AutomationPointOrigin,
    source: JsonPointer,
    point: Option<usize>,
    field: AutomationPointField,
    reason: Option<Normalization>,
    policy: &'static str,
) {
    events.push(Event::Transfer {
        origin,
        source,
        point,
        field,
        reason,
        policy,
    });
}
fn empty(
    path: JsonPointer,
    origin: AutomationPointOrigin,
    reason: Option<Omission>,
) -> PreparedAutomationPoints {
    let mut dispositions = Vec::new();
    if let Some(reason) = reason {
        omitted(&mut dispositions, path.clone(), reason);
    }
    transfer(
        &mut dispositions,
        origin,
        path,
        None,
        AutomationPointField::Points,
        Some(Normalization::NativeDefault),
        "v1_automation_native_empty_points_v1",
    );
    PreparedAutomationPoints {
        points: Vec::new(),
        dispositions,
    }
}

pub fn prepare_automation_points(
    lane: &SourceAutomationLane,
) -> Result<PreparedAutomationPoints, SourceAutomationError> {
    let record = lane.record().ok_or(SourceAutomationError::Context)?;
    let anchor = field_path(record, "points")?;
    let fields = lane.field_limit();
    let (path, entries) = match lane.points() {
        SourceAutomationArray::Missing => {
            return Ok(empty(anchor, AutomationPointOrigin::DefaultAnchor, None));
        }
        SourceAutomationArray::Invalid(path) => {
            return Ok(empty(
                path.clone(),
                AutomationPointOrigin::Source,
                Some(Omission::InvalidValue),
            ));
        }
        SourceAutomationArray::Present { path, entries } => (path, entries),
    };
    let mut dispositions = Vec::new();
    let mut timed = Vec::new();
    for entry in entries {
        let Some(record) = entry.record() else {
            omitted(
                &mut dispositions,
                entry.path().clone(),
                Omission::InvalidValue,
            );
            continue;
        };
        let tick = record
            .field("tick")?
            .and_then(|field| serde_json::from_str::<u32>(field.raw()).ok());
        if let Some(tick) = tick {
            timed.push((record, ClipTick::new(u64::from(tick))));
        } else {
            omitted(
                &mut dispositions,
                entry.path().clone(),
                Omission::InvalidValue,
            );
        }
    }
    // Check the complete remaining source order before removing collision groups.
    if timed.windows(2).any(|pair| pair[0].1 > pair[1].1) {
        let mut result = empty(
            path.clone(),
            AutomationPointOrigin::Source,
            Some(Omission::InvalidTopology),
        );
        result.dispositions.splice(0..0, dispositions);
        return Ok(result);
    }
    let mut points = Vec::new();
    for (index, (record, at)) in timed.iter().enumerate() {
        if index
            .checked_sub(1)
            .is_some_and(|before| timed[before].1 == *at)
            || timed.get(index + 1).is_some_and(|after| after.1 == *at)
        {
            omitted(
                &mut dispositions,
                record.path().clone(),
                Omission::UnsupportedKind,
            );
            continue;
        }
        let point = points.len();
        transfer(
            &mut dispositions,
            AutomationPointOrigin::Source,
            field_path(record, "tick")?,
            Some(point),
            AutomationPointField::Time,
            None,
            "v1_automation_clip_tick_v1",
        );
        let value = value(record, point, &mut dispositions)?;
        let curve = curve(record, point, fields, &mut dispositions)?;
        for path in record.unknown_fields() {
            omitted(&mut dispositions, path.clone(), Omission::UnknownField);
        }
        points.push(ClipPoint {
            at: *at,
            value,
            curve,
        });
    }
    transfer(
        &mut dispositions,
        AutomationPointOrigin::Source,
        path.clone(),
        None,
        AutomationPointField::Points,
        (!entries.is_empty()).then_some(Normalization::SourceType),
        "v1_automation_clip_points_projection_v1",
    );
    Ok(PreparedAutomationPoints {
        points,
        dispositions,
    })
}

fn value(
    record: &ProjectSourceRecord,
    point: usize,
    events: &mut Vec<Event>,
) -> Result<UnitValue, SourceAutomationError> {
    let field = record.field("value")?;
    let origin = if field.is_some() {
        AutomationPointOrigin::Source
    } else {
        AutomationPointOrigin::DefaultAnchor
    };
    let path = field_path(record, "value")?;
    let decoded = field
        .as_ref()
        .and_then(|field| serde_json::from_str::<f32>(field.raw()).ok());
    let selected = decoded.and_then(|value| UnitValue::try_from(value.clamp(0.0, 1.0)).ok());
    let Some(value) = selected else {
        if field.is_some() {
            omitted(events, path.clone(), Omission::InvalidValue);
        }
        transfer(
            events,
            origin,
            path,
            Some(point),
            AutomationPointField::Value,
            Some(Normalization::NativeDefault),
            "v1_automation_native_zero_value_v1",
        );
        return Ok(UnitValue::MIN);
    };
    let decoded = decoded.ok_or(SourceAutomationError::Context)?;
    let numeric = field
        .as_ref()
        .is_some_and(|field| decimal_changed(field.raw(), decoded));
    if numeric {
        transfer(
            events,
            origin,
            path.clone(),
            Some(point),
            AutomationPointField::Value,
            Some(Normalization::SourceNumeric),
            "v1_automation_direct_f32_decode_v1",
        );
    }
    let selected = value.as_normalized().as_f32();
    let changed = decoded.to_bits() != selected.to_bits();
    if changed || !numeric {
        transfer(
            events,
            origin,
            path,
            Some(point),
            AutomationPointField::Value,
            changed.then_some(Normalization::SourceType),
            if decoded == 0.0 && selected == 0.0 {
                "native_zero_canonicalization_v1"
            } else {
                "v1_automation_normalized_value_saturation_v1"
            },
        );
    }
    Ok(value)
}

fn curve(
    record: &ProjectSourceRecord,
    point: usize,
    fields: SourceRecordFieldCount,
    events: &mut Vec<Event>,
) -> Result<AutomationCurve, SourceAutomationError> {
    let field = record.field("curve")?;
    let origin = if field.is_some() {
        AutomationPointOrigin::Source
    } else {
        AutomationPointOrigin::DefaultAnchor
    };
    let path = field_path(record, "curve")?;
    let raw = field.as_ref().map(|field| field.raw());
    let mut tag = raw.and_then(|raw| serde_json::from_str::<String>(raw).ok());
    let mut payload = None;
    if raw.is_some_and(|raw| raw.starts_with('{')) {
        let body = ProjectSourceRecord::capture(
            record.source().clone(),
            path.clone(),
            ProjectRecordKind::RackUnknown,
            fields,
        )?;
        if body.shape() == SourceRecordShape::Object && body.unknown_fields().count() == 1 {
            let member = body
                .unknown_fields()
                .next()
                .ok_or(SourceAutomationError::Context)?;
            // Read the admitted one-entry object's tag without interpreting its payload.
            let map = serde_json::from_str::<
                std::collections::BTreeMap<String, Box<serde_json::value::RawValue>>,
            >(raw.ok_or(SourceAutomationError::Context)?)
            .map_err(super::SourceRecordError::from)?;
            tag = map.keys().next().cloned();
            payload = Some((
                member.clone(),
                record
                    .source()
                    .value(member)
                    .ok_or(SourceAutomationError::Context)?,
            ));
        }
    }
    let mut reason = Normalization::SourceType;
    let result = match tag.as_deref() {
        Some("Exponential") => {
            let strength = payload
                .as_ref()
                .and_then(|(_, raw)| serde_json::from_str::<i8>(raw).ok())
                .and_then(|raw| CurveStrength::try_from(raw).ok());
            let defaulted = strength.is_none();
            let strength_path = payload
                .as_ref()
                .map_or_else(|| path.clone(), |(path, _)| path.clone());
            let strength = match strength {
                Some(strength) => strength,
                None => {
                    if let Some((path, _)) = &payload {
                        omitted(events, path.clone(), Omission::InvalidValue);
                    }
                    CurveStrength::try_from(0).map_err(|_| SourceAutomationError::Context)?
                }
            };
            if payload.is_none() {
                reason = Normalization::SourceRepair;
            }
            transfer(
                events,
                if payload.is_some() {
                    origin
                } else {
                    AutomationPointOrigin::DefaultAnchor
                },
                strength_path,
                Some(point),
                AutomationPointField::CurveStrength,
                defaulted.then_some(Normalization::NativeDefault),
                "v1_automation_native_zero_curve_strength_v1",
            );
            AutomationCurve::Exponential(strength)
        }
        Some("Linear" | "Step" | "SCurve") => {
            if let Some((path, raw)) = &payload
                && *raw != "null"
            {
                omitted(events, path.clone(), Omission::InvalidValue);
            }
            if let Some((path, "null")) = &payload {
                transfer(
                    events,
                    AutomationPointOrigin::ProjectProjection,
                    path.clone(),
                    Some(point),
                    AutomationPointField::Curve,
                    Some(Normalization::SourceType),
                    "v1_automation_unit_curve_payload_v1",
                );
            }
            match tag.as_deref() {
                Some("Step") => AutomationCurve::Step,
                Some("SCurve") => AutomationCurve::SCurve,
                _ => AutomationCurve::Linear,
            }
        }
        _ => {
            reason = Normalization::NativeDefault;
            if field.is_some() {
                omitted(events, path.clone(), Omission::InvalidValue);
            }
            AutomationCurve::Linear
        }
    };
    transfer(
        events,
        origin,
        path,
        Some(point),
        AutomationPointField::Curve,
        Some(reason),
        "v1_automation_curve_projection_v1",
    );
    Ok(result)
}
