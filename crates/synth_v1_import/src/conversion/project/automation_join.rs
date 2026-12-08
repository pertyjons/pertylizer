//! Final automation join. Its trace binds the complete final native candidate.
mod occurrences;
mod reporting;
use super::*;
use crate::conversion::{
    report::*,
    source::{JsonPointer, SourceDocument},
};
use std::sync::Arc;
use synth_project_v2::{
    authoring::AllocationBatch,
    automation::{AbsoluteTarget, SongTick},
    document::{AutomationTrack, ProjectCandidate, Track, TrackMetadata},
    identity::{ClipId, PersistentId, PlacementId, TrackId},
    identity_table::EntityIdentity,
    notes::TickSpan,
    timeline::{
        AutomationClip, AutomationPlacement, ClipLane, LoopMode, Placement, RelativeTarget,
    },
    values::ProjectColor,
};

#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct ProjectAutomationDerivedCount(usize);
impl ProjectAutomationDerivedCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}
#[derive(Debug, Clone, Copy)]
pub struct ProjectAutomationJoinLimits {
    pub arrangement: ProjectArrangementLimits,
    pub clips: ProjectAutomationDerivedCount,
    pub tracks: ProjectAutomationDerivedCount,
    pub placements: ProjectAutomationDerivedCount,
}
pub struct ProjectAutomationJoinContext<'a> {
    pub targets: ProjectAutomationTargetContext<'a>,
    pub limits: ProjectAutomationJoinLimits,
    pub assets: &'a synth_project_v2::assets::CanonicalAssets,
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectAutomationJoinError {
    #[error(transparent)]
    Target(#[from] ProjectAutomationTargetError),
    #[error(transparent)]
    Arrangement(#[from] ProjectArrangementError),
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Allocation(#[from] synth_project_v2::identity::AllocationError),
    #[error(transparent)]
    Document(#[from] synth_project_v2::document::DocumentError),
    #[error(transparent)]
    Format(#[from] synth_project_v2::format::FormatError),
    #[error("derived automation exceeds its trusted entity or placement limit")]
    Limit,
    #[error("automation join inputs do not match their original source, allocation or patterns")]
    Context,
}
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectAutomation {
    pub clips: Vec<AutomationClip>,
    pub tracks: Vec<Track>,
    pub placements: Vec<Placement>,
    pub trace: ProjectAutomationTrace,
}
#[derive(Debug)]
#[must_use]
pub struct ProjectAutomationTrace {
    source: Arc<SourceDocument>,
    lineage: Arc<()>,
    expected: synth_project_v2::format::SemanticProjectDigest,
    rows: Vec<Row>,
}
impl ProjectAutomationTrace {
    pub(super) fn binds(&self, source: &Arc<SourceDocument>, lineage: &Arc<()>) -> bool {
        Arc::ptr_eq(source, &self.source) && Arc::ptr_eq(lineage, &self.lineage)
    }
}
#[derive(Debug, Clone)]
enum Destination {
    Clip(ClipId, String),
    Track(TrackId, String),
    Placement(PlacementId, String),
}
#[derive(Debug)]
enum Row {
    Field {
        origin: metadata::TransferOrigin,
        source: JsonPointer,
        destination: Destination,
        reason: Option<Normalization>,
        policy: &'static str,
    },
    Omitted(JsonPointer, Omission),
    OmittedValue(JsonPointer, Omission),
    Capability(JsonPointer, EntityIdentity, &'static str),
}
struct Lane {
    index: usize,
    target: RelativeTarget,
    owner: Option<AbsoluteTarget>,
    occurrences: Vec<occurrences::Occurrence>,
    capabilities: Vec<&'static str>,
}
fn bounded(
    value: usize,
    limit: ProjectAutomationDerivedCount,
) -> Result<(), ProjectAutomationJoinError> {
    if value > limit.get() {
        Err(ProjectAutomationJoinError::Limit)
    } else {
        Ok(())
    }
}

/// Run after all other candidate construction. Install every returned pool and
/// attach the trace with ProjectPatternsTrace::with_automation. Subsequent native
/// edits, including allocation changes, invalidate this final-candidate witness.
pub fn prepare_project_automation(
    context: ProjectAutomationJoinContext<'_>,
    plans: ProjectPatternAutomationPlans,
    allocation: &mut AllocationBatch,
) -> Result<PreparedProjectAutomation, ProjectAutomationJoinError> {
    let owners = context.targets.owners;
    owners.check_allocation(allocation, context.targets.authority)?;
    if !plans.binds_allocation(allocation) || !Arc::ptr_eq(plans.source(), owners.census().source())
    {
        return Err(ProjectAutomationJoinError::Context);
    }
    let mut input = context.targets.candidate.clone();
    input.allocation = allocation.candidate_snapshot(context.targets.authority)?;
    let input = input.validate(context.assets)?;
    let identities = input.identity_table()?;
    if identities.identities().any(|entity| {
        plans
            .lanes()
            .iter()
            .any(|plan| entity.ordinal() == plan.id().ordinal())
    }) {
        return Err(ProjectAutomationJoinError::Context);
    }
    let raw = super::arrangement::raw_pool(plans.source(), context.limits.arrangement)?;
    let mut rows = Vec::new();
    let mut lanes = Vec::new();
    let mut owner_tracks = 0_usize;
    for (index, plan) in plans.lanes().iter().enumerate() {
        if !context
            .targets
            .candidate
            .patterns
            .iter()
            .any(|pattern| pattern.id == plan.pattern() && pattern.length == plan.length())
        {
            return Err(ProjectAutomationJoinError::Context);
        }
        if let Some(relative) = plan.relative() {
            bounded(
                lanes
                    .len()
                    .checked_add(1)
                    .ok_or(ProjectAutomationJoinError::Limit)?,
                context.limits.clips,
            )?;
            lanes.push(Lane {
                index,
                target: relative.clone(),
                owner: None,
                occurrences: Vec::new(),
                capabilities: Vec::new(),
            });
            continue;
        }
        let projected = prepare_project_automation_target(
            ProjectAutomationTargetContext {
                owners,
                authority: context.targets.authority,
                candidate: context.targets.candidate,
                bindings: context.targets.bindings,
            },
            allocation,
            &plans,
            plan.id(),
        )?;
        rows.extend(
            projected
                .unknown_fields()
                .iter()
                .cloned()
                .map(|path| Row::OmittedValue(path, Omission::UnknownField)),
        );
        if let Some(target) = projected.target() {
            bounded(
                lanes
                    .len()
                    .checked_add(1)
                    .ok_or(ProjectAutomationJoinError::Limit)?,
                context.limits.clips,
            )?;
            owner_tracks = owner_tracks
                .checked_add(1)
                .ok_or(ProjectAutomationJoinError::Limit)?;
            bounded(owner_tracks, context.limits.tracks)?;
            lanes.push(Lane {
                index,
                target: RelativeTarget::ThisTarget(target.parameter.clone()),
                owner: Some(target.clone()),
                occurrences: Vec::new(),
                capabilities: projected.capabilities().to_vec(),
            });
        } else {
            rows.push(Row::OmittedValue(
                plan.source().path().clone(),
                projected
                    .omission()
                    .ok_or(ProjectAutomationJoinError::Context)?,
            ));
            let source = plan
                .source()
                .path()
                .parent()
                .and_then(|path| path.parent())
                .ok_or(ProjectAutomationJoinError::Context)?;
            for capability in projected.capabilities() {
                rows.push(Row::Capability(
                    source.clone(),
                    EntityIdentity::of(plan.pattern()),
                    capability,
                ));
            }
        }
    }
    occurrences::join(
        &context,
        &plans,
        allocation,
        &raw.records,
        &mut lanes,
        &mut rows,
    )?;
    bounded(lanes.len(), context.limits.clips)?;
    bounded(
        lanes.iter().filter(|lane| lane.owner.is_some()).count(),
        context.limits.tracks,
    )?;
    let count = lanes.iter().try_fold(0_usize, |count, lane| {
        count
            .checked_add(
                lane.occurrences
                    .len()
                    .max(usize::from(lane.owner.is_some())),
            )
            .ok_or(ProjectAutomationJoinError::Limit)
    })?;
    bounded(count, context.limits.placements)?;
    build(context, plans, allocation, lanes, rows)
}

fn build(
    context: ProjectAutomationJoinContext<'_>,
    plans: ProjectPatternAutomationPlans,
    allocation: &mut AllocationBatch,
    lanes: Vec<Lane>,
    mut rows: Vec<Row>,
) -> Result<PreparedProjectAutomation, ProjectAutomationJoinError> {
    let mut clips = Vec::new();
    let mut tracks = Vec::new();
    let mut placements = Vec::new();
    for lane in lanes {
        let plan = &plans.lanes()[lane.index];
        let clip: ClipId = allocation.allocate()?;
        let track = if let Some(target) = &lane.owner {
            let id: TrackId = allocation.allocate()?;
            tracks.push(Track::Automation(AutomationTrack {
                id,
                metadata: TrackMetadata {
                    name: "Automation".into(),
                    description: String::new(),
                    color: ProjectColor::new([128, 128, 128, 255]),
                },
                enabled: true,
                target: Some(target.owner.clone()),
                automation: Vec::new(),
            }));
            reporting::track_rows(plan, id, &target.owner, &mut rows)?;
            Some(id)
        } else {
            None
        };
        reporting::clip_rows(plan, clip, &lane.target, &mut rows)?;
        clips.push(AutomationClip {
            id: clip,
            name: "Automation".into(),
            description: String::new(),
            length: plan.length(),
            node_slots: Vec::new(),
            lanes: vec![ClipLane {
                id: plan.id(),
                target: lane.target,
                points: plan.points().points().to_vec(),
            }],
        });
        for capability in lane.capabilities {
            rows.push(Row::Capability(
                plan.source().path().clone(),
                EntityIdentity::of(plan.id()),
                capability,
            ));
        }
        let mut occurrences = lane.occurrences;
        if occurrences.is_empty() && track.is_some() {
            occurrences.push(occurrences::Occurrence::generated(
                plan.source().path().clone(),
            ));
        }
        for occurrence in occurrences {
            let id: PlacementId = allocation.allocate()?;
            let host = track
                .or(occurrence.host)
                .ok_or(ProjectAutomationJoinError::Context)?;
            let placement = AutomationPlacement {
                id,
                clip,
                track: host,
                start: occurrence.start,
                length_override: occurrence.length_override,
                loop_mode: occurrence.loop_mode,
                node_bindings: Vec::new(),
            };
            occurrences::rows(&occurrence, id, &mut rows);
            reporting::placement_bindings(plan, &occurrence, id, track.is_some(), &mut rows)?;
            placements.push((
                occurrence.order,
                plan.id(),
                Placement::Automation(placement),
            ));
        }
    }
    placements.sort_by_key(|(order, lane, _)| (*order, *lane));
    let placements: Vec<_> = placements
        .into_iter()
        .map(|(_, _, placement)| placement)
        .collect();
    let mut expected = context.targets.candidate.clone();
    expected.automation_clips.extend(clips.clone());
    expected.tracks.extend(tracks.clone());
    expected.placements.extend(placements.clone());
    expected.allocation = allocation.candidate_snapshot(context.targets.authority)?;
    expected.canonicalize();
    let expected = expected.validate(context.assets)?;
    let expected = synth_project_v2::format::SemanticProjectDigest::of(&expected)?;
    Ok(PreparedProjectAutomation {
        clips,
        tracks,
        placements,
        trace: ProjectAutomationTrace {
            source: plans.source().clone(),
            lineage: plans.lineage().clone(),
            expected,
            rows,
        },
    })
}
