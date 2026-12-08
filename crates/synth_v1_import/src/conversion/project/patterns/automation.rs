//! Inline host-relative lanes and sealed plans for the later fixed-owner join.
use super::*;
use std::collections::BTreeMap;
use synth_project_v2::{
    authoring::AllocationBatchIdentity,
    identity::AutomationLaneId,
    timeline::{ClipLane, MixParameter, RelativeTarget},
};

#[derive(Debug)]
#[must_use]
pub struct ProjectPatternAutomationPlans {
    source: Arc<SourceDocument>,
    batch: AllocationBatchIdentity,
    lanes: Vec<ExtractedProjectAutomationLane>,
    lineage: Arc<()>,
}
impl ProjectPatternAutomationPlans {
    pub(in crate::conversion::project) fn lineage(&self) -> &Arc<()> {
        &self.lineage
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn binds_allocation(&self, allocation: &AllocationBatch) -> bool {
        self.batch.matches(allocation)
    }
    pub fn lanes(&self) -> &[ExtractedProjectAutomationLane] {
        &self.lanes
    }
    pub fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }
}

#[derive(Debug)]
#[must_use]
pub struct ExtractedProjectAutomationLane {
    pattern: PatternId,
    length: ClipLength,
    id: AutomationLaneId,
    source: SourceAutomationLane,
    relative: Option<RelativeTarget>,
    points: PreparedAutomationPoints,
}
impl ExtractedProjectAutomationLane {
    pub const fn pattern(&self) -> PatternId {
        self.pattern
    }
    pub const fn length(&self) -> ClipLength {
        self.length
    }
    pub const fn id(&self) -> AutomationLaneId {
        self.id
    }
    pub const fn source(&self) -> &SourceAutomationLane {
        &self.source
    }
    pub const fn relative(&self) -> Option<&RelativeTarget> {
        self.relative.as_ref()
    }
    pub const fn points(&self) -> &PreparedAutomationPoints {
        &self.points
    }
}

type Raw = BTreeMap<JsonPointer, SourceAutomationArray<SourceAutomationLane>>;
type Inline = BTreeMap<PatternId, Vec<ClipLane>>;

pub(super) fn preflight(
    state: &State,
    pool: &ProjectOwnerPool,
    limits: SourceAutomationLimits,
) -> Result<Raw, ProjectPatternsError> {
    let mut budget = SourceAutomationBudget::new(limits);
    let mut raw = BTreeMap::new();
    // Charge all source patterns, including invalid/colliding IDs or lengths.
    for entry in pool.entries() {
        if !state
            .source
            .value(entry.path())
            .is_some_and(|raw| raw.starts_with(['{', '[']))
        {
            continue;
        }
        let record = ProjectSourceRecord::capture(
            state.source.clone(),
            entry.path().clone(),
            ProjectRecordKind::Pattern,
            state.fields,
        )?;
        raw.insert(
            entry.path().clone(),
            capture_pattern_automation(&record, &mut budget)?,
        );
    }
    Ok(raw)
}

enum Target {
    Host(RelativeTarget),
    Fixed,
    Invalid(Omission),
}
#[derive(serde::Deserialize)]
enum TrackParameter {
    Volume,
    Pan,
    Mute,
    Pitch,
}
fn target(lane: &SourceAutomationLane) -> Result<Target, ProjectPatternsError> {
    let fields = lane.field_limit();
    let Some(record) = lane.record() else {
        return Ok(Target::Invalid(Omission::InvalidValue));
    };
    let Some(field) = record.field("target")? else {
        return Ok(Target::Invalid(Omission::InvalidValue));
    };
    if !field.raw().starts_with('{') {
        return Ok(Target::Invalid(Omission::InvalidValue));
    }
    let tag = ProjectSourceRecord::capture(
        record.source().clone(),
        field.path().clone(),
        ProjectRecordKind::ModTargetKind,
        fields,
    )?;
    let mut members = tag.unknown_fields().count();
    for key in ["Track", "Instrument", "Global", "Module"] {
        members += usize::from(tag.field(key)?.is_some());
    }
    if members != 1 {
        return Ok(Target::Invalid(Omission::InvalidValue));
    }
    let Some(track) = tag.field("Track")? else {
        return Ok(if tag.unknown_fields().next().is_some() {
            Target::Invalid(Omission::UnsupportedKind)
        } else {
            Target::Fixed
        });
    };
    if !track.raw().starts_with(['{', '[']) {
        return Ok(Target::Invalid(Omission::InvalidValue));
    }
    let body = ProjectSourceRecord::capture(
        record.source().clone(),
        track.path().clone(),
        ProjectRecordKind::ModTrackTarget,
        fields,
    )?;
    if let Some(track) = body.field("track")?
        && track.raw() != "null"
    {
        return Ok(Target::Fixed);
    }
    let parameter = body
        .field("param")?
        .and_then(|field| serde_json::from_str::<TrackParameter>(field.raw()).ok());
    Ok(match parameter {
        Some(TrackParameter::Volume) => Target::Host(RelativeTarget::ThisTrackPerformanceMix(
            MixParameter::Volume,
        )),
        Some(TrackParameter::Pan) => {
            Target::Host(RelativeTarget::ThisTrackPerformanceMix(MixParameter::Pan))
        }
        Some(TrackParameter::Mute) => {
            Target::Host(RelativeTarget::ThisTrackPerformanceMix(MixParameter::Mute))
        }
        Some(TrackParameter::Pitch) => Target::Host(RelativeTarget::ThisTrackPitch),
        None => Target::Invalid(Omission::InvalidValue),
    })
}

pub(super) fn prepare(
    state: &mut State,
    drafts: &[(PatternId, ProjectSourceRecord, ClipLength)],
    mut raw: Raw,
    allocation: &mut AllocationBatch,
) -> Result<(Inline, ProjectPatternAutomationPlans), ProjectPatternsError> {
    let mut plans = ProjectPatternAutomationPlans {
        source: state.source.clone(),
        batch: allocation.identity(),
        lanes: Vec::new(),
        lineage: Arc::new(()),
    };
    let mut inline = BTreeMap::new();
    for (index, (id, record, length)) in drafts.iter().enumerate() {
        let collection = raw
            .remove(record.path())
            .ok_or(ProjectPatternsError::Context)?;
        let destination = format!("/patterns/{index}/automation");
        let (entries, reason) = match collection {
            SourceAutomationArray::Missing => (Vec::new(), Some(Normalization::NativeDefault)),
            SourceAutomationArray::Invalid(path) => {
                state.rows.push(Row::Omitted(path, Omission::InvalidValue));
                (Vec::new(), Some(Normalization::NativeDefault))
            }
            SourceAutomationArray::Present { entries, .. } => {
                let reason = (!entries.is_empty()).then_some(Normalization::SourceType);
                (entries, reason)
            }
        };
        state.transfer_policy(
            record,
            "automation",
            destination.clone(),
            reason,
            "v1_pattern_automation_collection_projection_v1".into(),
        )?;
        let targets = entries.iter().map(target).collect::<Result<Vec<_>, _>>()?;
        let mut counts = BTreeMap::new();
        for target in &targets {
            if let Target::Host(target) = target {
                *counts.entry(target.clone()).or_insert(0_usize) += 1;
            }
        }
        let mut lanes = Vec::new();
        for (source, target) in entries.into_iter().zip(targets) {
            let relative = match target {
                Target::Invalid(reason) => {
                    state.rows.push(Row::Omitted(source.path().clone(), reason));
                    continue;
                }
                Target::Host(target) => Some(target),
                Target::Fixed => None,
            };
            let points = prepare_automation_points(&source)?;
            let lane_id: AutomationLaneId = allocation.allocate()?;
            if relative
                .as_ref()
                .is_none_or(|target| counts.get(target) != Some(&1))
            {
                plans.lanes.push(ExtractedProjectAutomationLane {
                    pattern: *id,
                    length: *length,
                    id: lane_id,
                    source,
                    relative,
                    points,
                });
                continue;
            }
            let target = relative.ok_or(ProjectPatternsError::Context)?;
            let path = format!("{destination}/{}", lanes.len());
            let (points, dispositions) = points.into_parts();
            inline_rows(state, &source, lane_id, &target, &path, dispositions)?;
            lanes.push(ClipLane {
                id: lane_id,
                target,
                points,
            });
        }
        inline.insert(*id, lanes);
    }
    Ok((inline, plans))
}

fn inline_rows(
    state: &mut State,
    lane: &SourceAutomationLane,
    id: AutomationLaneId,
    native_target: &RelativeTarget,
    destination: &str,
    points: Vec<AutomationPointDisposition>,
) -> Result<(), ProjectPatternsError> {
    let record = lane.record().ok_or(ProjectPatternsError::Context)?;
    let fields = lane.field_limit();
    state.rows.push(Row::Field(
        metadata::Transfer {
            origin: metadata::TransferOrigin::DefaultAnchor,
            source: lane.path().clone(),
            destination: format!("{destination}/id"),
            normalization: Some(Normalization::NativeDefault),
        },
        "v1_automation_fresh_lane_identity_v1".into(),
    ));
    state.transfer_policy(
        record,
        "target",
        format!("{destination}/target"),
        Some(Normalization::SourceType),
        "v1_automation_host_relative_target_v1".into(),
    )?;
    state.unknown(record);
    let target = record
        .field("target")?
        .ok_or(ProjectPatternsError::Context)?;
    let tag = ProjectSourceRecord::capture(
        record.source().clone(),
        target.path().clone(),
        ProjectRecordKind::ModTargetKind,
        fields,
    )?;
    let track = tag.field("Track")?.ok_or(ProjectPatternsError::Context)?;
    let body = ProjectSourceRecord::capture(
        record.source().clone(),
        track.path().clone(),
        ProjectRecordKind::ModTrackTarget,
        fields,
    )?;
    state.unknown(&body);
    let parameter = match native_target {
        RelativeTarget::ThisTrackPerformanceMix(_) => {
            format!("{destination}/target/this_track_performance_mix")
        }
        RelativeTarget::ThisTrackPitch => format!("{destination}/target"),
        _ => return Err(ProjectPatternsError::Context),
    };
    for key in ["param", "track"] {
        if let Some(field) = body.field(key)? {
            let destination = if key == "param" {
                parameter.clone()
            } else {
                format!("{destination}/target")
            };
            if key == "param"
                && let Some(source) = field
                    .unit_variant_path::<crate::authoring::saved_mod_pool::LegacyModTrackParameter>(
                    )
            {
                state.rows.push(Row::Field(
                    metadata::Transfer {
                        origin: metadata::TransferOrigin::ProjectProjection,
                        source,
                        destination: destination.clone(),
                        normalization: Some(Normalization::SourceType),
                    },
                    "v1_automation_inline_target_selector_v1".into(),
                ));
            }
            state.rows.push(Row::Field(
                metadata::Transfer {
                    origin: metadata::TransferOrigin::ProjectProjection,
                    source: field.path().clone(),
                    destination,
                    normalization: Some(Normalization::SourceType),
                },
                "v1_automation_inline_target_selector_v1".into(),
            ));
        }
    }
    for event in points {
        match event {
            AutomationPointDisposition::Omitted { source, reason } => {
                state.rows.push(Row::Omitted(source, reason))
            }
            AutomationPointDisposition::Transfer {
                origin,
                source,
                point,
                field,
                reason,
                policy,
            } => {
                let suffix = match (point, field) {
                    (None, AutomationPointField::Points) => "/points".into(),
                    (Some(index), AutomationPointField::Time) => format!("/points/{index}/at"),
                    (Some(index), AutomationPointField::Value) => format!("/points/{index}/value"),
                    (Some(index), AutomationPointField::Curve) => format!("/points/{index}/curve"),
                    (Some(index), AutomationPointField::CurveStrength) => {
                        format!("/points/{index}/curve/exponential")
                    }
                    _ => return Err(ProjectPatternsError::Context),
                };
                state.rows.push(Row::Field(
                    metadata::Transfer {
                        origin: origin.transfer_origin(),
                        source,
                        destination: format!("{destination}{suffix}"),
                        normalization: reason,
                    },
                    policy.into(),
                ));
            }
        }
    }
    for capability in [
        "v1_automation_curve_evaluation_not_qualified",
        "v1_automation_parameter_denormalization_not_qualified",
        "v1_automation_endpoint_hold_not_qualified",
        "v1_automation_placement_window_not_qualified",
        "v1_automation_host_preview_gates_not_qualified",
        "v1_automation_writer_priority_and_dedup_not_qualified",
    ] {
        state.capability(lane.path().clone(), id, capability);
    }
    Ok(())
}
