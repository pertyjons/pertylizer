use super::*;
use crate::authoring::copy::legacy_modules::library::instruments::mixer::{
    LegacyTrackKey, song::timeline::LegacyPatternKey,
};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(super) enum Order {
    Source(usize),
    Generated,
}
#[derive(Clone)]
pub(super) struct Occurrence {
    pub source: JsonPointer,
    pub host: Option<TrackId>,
    pub start: SongTick,
    pub length_override: Option<TickSpan>,
    pub loop_mode: LoopMode,
    pub order: Order,
    fields: Vec<(
        metadata::TransferOrigin,
        JsonPointer,
        &'static str,
        Option<Normalization>,
        &'static str,
    )>,
}
impl Occurrence {
    pub(super) fn generated(source: JsonPointer) -> Self {
        Self {
            source,
            host: None,
            start: SongTick::new(0),
            length_override: Some(TickSpan::new(0)),
            loop_mode: LoopMode::Clip,
            order: Order::Generated,
            fields: Vec::new(),
        }
    }
}
fn source_track_exists(context: &ProjectAutomationJoinContext<'_>, key: LegacyTrackKey) -> bool {
    context
        .targets
        .owners
        .census()
        .pools()
        .filter(|(kind, _)| *kind == ProjectOwnerKind::Track)
        .flat_map(|(_, pool)| pool.entries())
        .any(|entry| entry.key() == Some(ProjectOwnerKey::Track(key)))
}
fn retained_host(
    context: &ProjectAutomationJoinContext<'_>,
    allocation: &AllocationBatch,
    key: LegacyTrackKey,
) -> Result<Option<TrackId>, ProjectAutomationJoinError> {
    Ok(
        match context.targets.owners.resolve(
            context.targets.owners.census().source(),
            allocation,
            context.targets.authority,
            ProjectOwnerKey::Track(key),
        )? {
            ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(id))
                if context
                    .targets
                    .candidate
                    .tracks
                    .iter()
                    .any(|track| matches!(track,Track::Instrument(track) if track.id==*id)) =>
            {
                Some(*id)
            }
            _ => None,
        },
    )
}
pub(super) fn join(
    context: &ProjectAutomationJoinContext<'_>,
    plans: &ProjectPatternAutomationPlans,
    allocation: &AllocationBatch,
    records: &[Result<ProjectSourceRecord, JsonPointer>],
    lanes: &mut [Lane],
    rows: &mut Vec<Row>,
) -> Result<(), ProjectAutomationJoinError> {
    let mut used = 0_usize;
    let mut dependency_caps = std::collections::BTreeSet::new();
    for (order, record) in records.iter().enumerate() {
        let Ok(record) = record else {
            continue;
        };
        let Some(pattern) = record
            .field("pattern_id")?
            .and_then(|field| serde_json::from_str::<LegacyPatternKey>(field.raw()).ok())
        else {
            continue;
        };
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(pattern)) =
            context.targets.owners.resolve(
                plans.source(),
                allocation,
                context.targets.authority,
                ProjectOwnerKey::Pattern(pattern),
            )?
        else {
            continue;
        };
        let Some(first) = lanes
            .iter()
            .find(|lane| plans.lanes()[lane.index].pattern() == *pattern)
        else {
            continue;
        };
        let source_host = record
            .field("track_id")?
            .and_then(|field| serde_json::from_str::<LegacyTrackKey>(field.raw()).ok());
        let Some(source_host) = source_host else {
            rows.push(Row::Omitted(
                record.path().clone(),
                Omission::InvalidIdentity,
            ));
            continue;
        };
        if !source_track_exists(context, source_host) {
            let unreadable = context
                .targets
                .owners
                .census()
                .pools()
                .find(|(kind, _)| *kind == ProjectOwnerKind::Track)
                .is_none_or(|(_, pool)| pool.disposition() != ProjectPoolDisposition::Present);
            rows.push(Row::Omitted(
                record.path().clone(),
                if unreadable {
                    Omission::DependentOmission
                } else {
                    Omission::InvalidIdentity
                },
            ));
            continue;
        }
        let host = retained_host(context, allocation, source_host)?;
        let template = window(record, plans.lanes()[first.index].length(), order, host)?;
        let mut dependent = false;
        let mut invalid = None;
        for lane in lanes
            .iter_mut()
            .filter(|lane| plans.lanes()[lane.index].pattern() == *pattern)
        {
            let plan = &plans.lanes()[lane.index];
            if lane.owner.is_none() && host.is_none() {
                dependent = true;
                if dependency_caps.insert(plan.id()) {
                    rows.push(Row::Capability(
                        plan.source().path().clone(),
                        EntityIdentity::of(plan.id()),
                        "v1_automation_host_relative_placement_dependency_unrepresented",
                    ));
                }
                continue;
            }
            match &template {
                Ok(occurrence) => {
                    let next = used
                        .checked_add(1)
                        .ok_or(ProjectAutomationJoinError::Limit)?;
                    bounded(next, context.limits.placements)?;
                    used = next;
                    lane.occurrences.push(occurrence.clone());
                }
                Err(reason) => invalid = Some(*reason),
            }
        }
        if dependent {
            rows.push(Row::Omitted(
                record.path().clone(),
                Omission::DependentOmission,
            ));
        }
        if let Some(reason) = invalid {
            rows.push(Row::Omitted(record.path().clone(), reason));
        }
    }
    Ok(())
}
fn window(
    record: &ProjectSourceRecord,
    length: synth_project_v2::patterns::ClipLength,
    order: usize,
    host: Option<TrackId>,
) -> Result<Result<Occurrence, Omission>, ProjectAutomationJoinError> {
    let window = super::super::placement_window::PlacementWindow::capture(record)?;
    let start_field = record.field("start")?;
    let start = window.start();
    let override_field = record.field("length_override")?;
    let decoded = window.decoded_length();
    let length_override = window.length_override();
    if !window.end_is_representable(length) {
        return Ok(Err(Omission::InvalidTopology));
    }
    let loop_field = record.field("loop_mode")?;
    let loop_mode = loop_field
        .as_ref()
        .and_then(|field| serde_json::from_str::<LoopMode>(field.raw()).ok());
    let loop_reason = if loop_mode.is_some() {
        None
    } else {
        Some(if loop_field.is_none() {
            Normalization::SourceDefault
        } else {
            Normalization::NativeDefault
        })
    };
    let override_reason = match &override_field {
        None => Some(Normalization::SourceDefault),
        Some(_) if decoded.is_none() => Some(Normalization::NativeAbsence),
        Some(field)
            if length_override.is_some() && serde_json::from_str::<u32>(field.raw()).is_err() =>
        {
            Some(Normalization::SourceRepair)
        }
        _ => None,
    };
    Ok(Ok(Occurrence {
        source: record.path().clone(),
        host,
        start,
        length_override,
        loop_mode: loop_mode.unwrap_or(LoopMode::Repeat),
        order: Order::Source(order),
        fields: vec![
            (
                if start_field.is_some() && window.decoded_start().is_none() {
                    metadata::TransferOrigin::RejectedSource
                } else {
                    metadata::TransferOrigin::field(record, "start")?
                },
                metadata::field_path(record, "start")?,
                "/start",
                window
                    .decoded_start()
                    .is_none()
                    .then_some(Normalization::NativeDefault),
                if window.decoded_start().is_none() {
                    "native_automation_occurrence_start_zero_v1"
                } else {
                    "v1_automation_occurrence_start_v1"
                },
            ),
            (
                if override_field.is_some() && decoded.is_none() {
                    metadata::TransferOrigin::RejectedSource
                } else {
                    metadata::TransferOrigin::field(record, "length_override")?
                },
                metadata::field_path(record, "length_override")?,
                "/length_override",
                override_reason,
                if decoded.is_none() && override_field.is_some() {
                    "native_automation_occurrence_invalid_length_absence_v1"
                } else {
                    "v1_automation_occurrence_length_v1"
                },
            ),
            (
                if loop_field.is_some() && loop_mode.is_none() {
                    metadata::TransferOrigin::RejectedSource
                } else {
                    metadata::TransferOrigin::field(record, "loop_mode")?
                },
                metadata::field_path(record, "loop_mode")?,
                "/loop_mode",
                loop_reason,
                "v1_automation_occurrence_loop_v1",
            ),
        ],
    }))
}
pub(super) fn rows(occurrence: &Occurrence, id: PlacementId, rows: &mut Vec<Row>) {
    let generated = occurrence.order == Order::Generated;
    rows.push(Row::Field {
        origin: if generated {
            metadata::TransferOrigin::DefaultAnchor
        } else {
            metadata::TransferOrigin::Source
        },
        source: occurrence.source.clone(),
        destination: Destination::Placement(id, String::new()),
        reason: Some(if generated {
            Normalization::NativeDefault
        } else {
            Normalization::SourceType
        }),
        policy: if generated {
            "v1_automation_generated_zero_length_occurrence_v1"
        } else {
            "v1_automation_derived_occurrence_v1"
        },
    });
    for (origin, source, suffix, reason, policy) in &occurrence.fields {
        rows.push(Row::Field {
            origin: *origin,
            source: source.clone(),
            destination: Destination::Placement(id, (*suffix).into()),
            reason: *reason,
            policy,
        });
    }
    if generated {
        rows.push(Row::Capability(
            occurrence.source.clone(),
            EntityIdentity::of(id),
            "native_generated_zero_length_automation_execution_not_qualified",
        ));
    }
}
