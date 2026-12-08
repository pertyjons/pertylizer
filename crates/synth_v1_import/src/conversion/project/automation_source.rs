//! Bounded raw automation capture, before target admission or native allocation.
use super::{ProjectRecordKind, ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount};
use crate::conversion::source::SourceDocument;
use crate::conversion::source::{JsonPointer, SourceArrayError, bounded_array};
use std::sync::Arc;

macro_rules! count {
    ($name:ident) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
count!(SourceAutomationLaneCount);
count!(SourceAutomationPointCount);

#[derive(Debug, Clone, Copy)]
pub struct SourceAutomationLimits {
    pub fields: SourceRecordFieldCount,
    pub lanes: SourceAutomationLaneCount,
    pub lanes_per_pattern: SourceAutomationLaneCount,
    pub points: SourceAutomationPointCount,
    pub points_per_lane: SourceAutomationPointCount,
}

/// Shared across all patterns of one conversion; failed capture consumes nothing.
#[derive(Debug)]
#[must_use]
pub struct SourceAutomationBudget {
    limits: SourceAutomationLimits,
    lanes: SourceAutomationLaneCount,
    points: SourceAutomationPointCount,
    source: Option<Arc<SourceDocument>>,
}
impl SourceAutomationBudget {
    pub const fn new(limits: SourceAutomationLimits) -> Self {
        Self {
            limits,
            lanes: SourceAutomationLaneCount::new(0),
            points: SourceAutomationPointCount::new(0),
            source: None,
        }
    }
    pub const fn lanes(&self) -> SourceAutomationLaneCount {
        self.lanes
    }
    pub const fn points(&self) -> SourceAutomationPointCount {
        self.points
    }
}

/// Missing and invalid containers remain distinct until a projection declares
/// its default and records the original source disposition.
#[derive(Debug)]
pub enum SourceAutomationArray<T> {
    Missing,
    Invalid(JsonPointer),
    Present { path: JsonPointer, entries: Vec<T> },
}
#[derive(Debug)]
pub struct SourceAutomationPoint {
    path: JsonPointer,
    record: Option<ProjectSourceRecord>,
}
impl SourceAutomationPoint {
    pub const fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn record(&self) -> Option<&ProjectSourceRecord> {
        self.record.as_ref()
    }
}
#[derive(Debug)]
pub struct SourceAutomationLane {
    path: JsonPointer,
    record: Option<ProjectSourceRecord>,
    points: SourceAutomationArray<SourceAutomationPoint>,
    fields: SourceRecordFieldCount,
}
impl SourceAutomationLane {
    pub const fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn record(&self) -> Option<&ProjectSourceRecord> {
        self.record.as_ref()
    }
    pub const fn points(&self) -> &SourceAutomationArray<SourceAutomationPoint> {
        &self.points
    }
    pub const fn field_limit(&self) -> SourceRecordFieldCount {
        self.fields
    }
}
#[derive(Debug, thiserror::Error)]
pub enum SourceAutomationError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("raw automation exceeds its trusted lane or point limit")]
    Limit,
    #[error("automation input does not match its captured source or record context")]
    Context,
}

fn charge(used: usize, added: usize, limit: usize) -> Result<usize, SourceAutomationError> {
    used.checked_add(added)
        .filter(|total| *total <= limit)
        .ok_or(SourceAutomationError::Limit)
}

/// Preserve scalar-invalid records, order, duplicates and exact source anchors.
/// This function neither chooses target owners nor applies point defaults.
pub fn capture_pattern_automation(
    pattern: &ProjectSourceRecord,
    budget: &mut SourceAutomationBudget,
) -> Result<SourceAutomationArray<SourceAutomationLane>, SourceAutomationError> {
    if budget
        .source
        .as_ref()
        .is_some_and(|source| !Arc::ptr_eq(source, pattern.source()))
    {
        return Err(SourceAutomationError::Context);
    }
    let captured = capture_checked(pattern, budget)?;
    if budget.source.is_none() {
        budget.source = Some(pattern.source().clone());
    }
    Ok(captured)
}

fn capture_checked(
    pattern: &ProjectSourceRecord,
    budget: &mut SourceAutomationBudget,
) -> Result<SourceAutomationArray<SourceAutomationLane>, SourceAutomationError> {
    if pattern.kind() != ProjectRecordKind::Pattern {
        return Err(SourceAutomationError::Context);
    }
    let Some(field) = pattern.field("automation")? else {
        return Ok(SourceAutomationArray::Missing);
    };
    let raw = match bounded_array(field.raw(), budget.limits.lanes_per_pattern.get()) {
        Ok(raw) => raw,
        Err(SourceArrayError::Limit) => return Err(SourceAutomationError::Limit),
        Err(SourceArrayError::Json(_)) => {
            return Ok(SourceAutomationArray::Invalid(field.path().clone()));
        }
    };
    let lanes = charge(budget.lanes.get(), raw.len(), budget.limits.lanes.get())?;
    let mut points = budget.points.get();
    let mut entries = Vec::with_capacity(raw.len());
    for (index, value) in raw.iter().enumerate() {
        let path = field.path().member(&index.to_string());
        let record = if value.get().starts_with(['{', '[']) {
            Some(ProjectSourceRecord::capture(
                pattern.source().clone(),
                path.clone(),
                ProjectRecordKind::AutomationLane,
                budget.limits.fields,
            )?)
        } else {
            None
        };
        if let Some(record) = &record {
            preflight_target(record, budget.limits.fields)?;
        }
        let captured = capture_points(record.as_ref(), budget.limits, &mut points)?;
        entries.push(SourceAutomationLane {
            path,
            record,
            points: captured,
            fields: budget.limits.fields,
        });
    }
    budget.lanes = SourceAutomationLaneCount::new(lanes);
    budget.points = SourceAutomationPointCount::new(points);
    Ok(SourceAutomationArray::Present {
        path: field.path().clone(),
        entries,
    })
}

fn preflight_target(
    lane: &ProjectSourceRecord,
    fields: SourceRecordFieldCount,
) -> Result<(), SourceAutomationError> {
    let Some(target) = lane.field("target")? else {
        return Ok(());
    };
    if !target.raw().starts_with(['{', '[']) {
        return Ok(());
    }
    let tag = ProjectSourceRecord::capture(
        lane.source().clone(),
        target.path().clone(),
        ProjectRecordKind::ModTargetKind,
        fields,
    )?;
    for (key, kind) in [
        ("Track", ProjectRecordKind::ModTrackTarget),
        ("Instrument", ProjectRecordKind::ModInstrumentTarget),
        ("Module", ProjectRecordKind::ModModuleTarget),
        ("Global", ProjectRecordKind::RackUnknown),
    ] {
        if let Some(payload) = tag.field(key)?
            && payload.raw().starts_with(['{', '['])
        {
            let _bounded = ProjectSourceRecord::capture(
                lane.source().clone(),
                payload.path().clone(),
                kind,
                fields,
            )?;
        }
    }
    Ok(())
}

fn capture_points(
    lane: Option<&ProjectSourceRecord>,
    limits: SourceAutomationLimits,
    used: &mut usize,
) -> Result<SourceAutomationArray<SourceAutomationPoint>, SourceAutomationError> {
    let Some(lane) = lane else {
        return Ok(SourceAutomationArray::Missing);
    };
    let Some(field) = lane.field("points")? else {
        return Ok(SourceAutomationArray::Missing);
    };
    let raw = match bounded_array(field.raw(), limits.points_per_lane.get()) {
        Ok(raw) => raw,
        Err(SourceArrayError::Limit) => return Err(SourceAutomationError::Limit),
        Err(SourceArrayError::Json(_)) => {
            return Ok(SourceAutomationArray::Invalid(field.path().clone()));
        }
    };
    *used = charge(*used, raw.len(), limits.points.get())?;
    let mut entries = Vec::with_capacity(raw.len());
    for (index, value) in raw.iter().enumerate() {
        let path = field.path().member(&index.to_string());
        let record = if value.get().starts_with(['{', '[']) {
            let record = ProjectSourceRecord::capture(
                lane.source().clone(),
                path.clone(),
                ProjectRecordKind::AutomationPoint,
                limits.fields,
            )?;
            if let Some(curve) = record.field("curve")?
                && curve.raw().starts_with(['{', '['])
            {
                let _bounded = ProjectSourceRecord::capture(
                    lane.source().clone(),
                    curve.path().clone(),
                    ProjectRecordKind::RackUnknown,
                    limits.fields,
                )?;
            }
            Some(record)
        } else {
            None
        };
        entries.push(SourceAutomationPoint { path, record });
    }
    Ok(SourceAutomationArray::Present {
        path: field.path().clone(),
        entries,
    })
}
