//! Native reusable patterns and notes from the original root reservation book.
//! Pooled/rack and inline automation join here; extracted automation joins later.
mod automation;
mod bindings;
pub use automation::{ExtractedProjectAutomationLane, ProjectPatternAutomationPlans};
mod notes;
mod pooled;
pub use pooled::*;
mod racks;
mod values;
use super::*;
use crate::{
    authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyScopedNoteKey,
    conversion::{
        report::{
            CapabilityId, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
            ReportDestination, ReportError, ReportOwner, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceArrayError, SourceDocument, bounded_array},
    },
};
pub use racks::{ProjectPatternLimits, ProjectRackLimits};
use std::sync::Arc;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    editor::NoteLaneIntent,
    identity::{NoteId, PatternId, PersistentId},
    identity_table::EntityIdentity,
    patterns::{ClipLength, Pattern},
};

#[derive(Debug, thiserror::Error)]
pub enum ProjectPatternsError {
    #[error(transparent)]
    Automation(#[from] SourceAutomationError),
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Notes(#[from] ProjectNoteOwnerError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("project pattern or Note Grid construction inputs disagree")]
    Context,
    #[error("graph, processor-rack or automation construction is not yet joined at {0:?}")]
    RelationsPending(JsonPointer),
    #[error("processor configurations or retired racks exceed their trusted stage or array limit")]
    RackLimit,
    #[error("raw pooled Note Grid collections exceed their trusted limits")]
    GraphLimit,
    #[error(transparent)]
    Allocation(#[from] synth_project_v2::identity::AllocationError),
}
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectPatterns {
    pub patterns: Vec<Pattern>,
    pub note_lanes: Vec<NoteLaneIntent>,
    pub trace: ProjectPatternsTrace,
    pub note_graphs: Vec<synth_project_v2::note_grid::NoteGrid>,
    pub graph_layouts: Vec<synth_project_v2::editor::GraphLayout>,
    pub automation: ProjectPatternAutomationPlans,
}
#[derive(Debug)]
enum Row {
    Field(metadata::Transfer, String),
    Identity(JsonPointer, EntityIdentity),
    SourceIdentity(JsonPointer, EntityIdentity),
    RejectedValue(JsonPointer),
    Omitted(JsonPointer, Omission),
    Unqualified(JsonPointer, PatternId),
    Capability(JsonPointer, EntityIdentity, &'static str),
}
impl Row {
    fn emit(self, prefix: &str, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        match self {
            Self::Field(field, policy) => {
                let destination = ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(format!("{prefix}{}", field.destination))?,
                };
                let action = match field.normalization {
                    None => ReportAction::Exact { destination },
                    Some(reason) => ReportAction::Normalized {
                        destination,
                        reason,
                        policy: PolicyId::new(policy)?,
                        evidence: None,
                    },
                };
                field.emit(report, action)
            }
            Self::SourceIdentity(path, id) => report.record_interpreted(
                path,
                ReportAction::Exact {
                    destination: ReportDestination::Entity(id),
                },
            ),
            Self::Identity(path, id) => report.record(
                path,
                ReportAction::Exact {
                    destination: ReportDestination::Entity(id),
                },
            ),
            Self::Omitted(path, reason) => report.omit_interpreted_value(path, reason),
            Self::RejectedValue(path) => {
                if report.is_complete_project() {
                    report.omit_interpreted_value(path, Omission::InvalidValue)?;
                }
                Ok(())
            }
            Self::Capability(path, owner, capability) => report.record(
                path,
                ReportAction::Unqualified {
                    owner: ReportOwner::Entity(owner),
                    capability: CapabilityId::new(capability.into())?,
                },
            ),
            Self::Unqualified(path, id) => report.record(
                path,
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(id),
                    capability: CapabilityId::new(
                        "v1_pattern_note_execution_not_qualified".into(),
                    )?,
                },
            ),
        }
    }
}
#[derive(Debug)]
#[must_use]
pub struct ProjectPatternsTrace {
    source: Arc<SourceDocument>,
    expected: Vec<Pattern>,
    lanes: Vec<NoteLaneIntent>,
    rows: Vec<Row>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
    racks: Vec<racks::Rack>,
    namespace: synth_project_v2::identity::ProjectNamespace,
    pooled: ProjectNoteGraphsTrace,
    automation_pending: bool,
    automation_lineage: Arc<()>,
    joined_automation: Option<Box<super::automation_join::ProjectAutomationTrace>>,
}
impl ProjectPatternsTrace {
    #[cfg(test)]
    pub(super) fn replace_automation_time_with_default_anchor_for_test(
        &mut self,
        path: &JsonPointer,
    ) -> usize {
        self.rows
            .retain(|row| !matches!(row, Row::Field(field, _) if field.source == *path));
        let mut moved = 0;
        for row in &mut self.rows {
            if let Row::Field(field, _) = row
                && field.destination.ends_with("/automation/0/points/0/value")
            {
                field.source = path.clone();
                moved += 1;
            }
        }
        moved
    }
    #[cfg(test)]
    pub(super) fn remove_automation_curve_source_for_test(&mut self, path: &JsonPointer) -> usize {
        let before = self.rows.len();
        self.rows.retain(|row| {
            !matches!(row, Row::Field(field, _)
            if field.source == *path && field.destination.ends_with("/curve"))
        });
        before - self.rows.len()
    }
    pub fn with_automation(
        mut self,
        trace: super::automation_join::ProjectAutomationTrace,
    ) -> Result<Self, ReportError> {
        if !trace.binds(&self.source, &self.automation_lineage) || self.joined_automation.is_some()
        {
            return Err(ReportError::Source);
        }
        self.automation_pending = false;
        self.joined_automation = Some(Box::new(trace));
        Ok(self)
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let native = report.candidate()?.data();
        if native.allocation.namespace() != self.namespace
            || native.patterns != self.expected
            || native.editor.note_lanes != self.lanes
        {
            return Err(ReportError::Destination);
        }
        if self.automation_pending {
            return Err(ReportError::Destination);
        }
        if let Some(automation) = self.joined_automation {
            automation.emit_report(report)?;
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::Patterns)?;
        }
        self.pooled.emit_report(report)?;
        for rack in self.racks {
            rack.emit_report(report)?;
        }
        for row in self.rows {
            row.emit("", report)?;
        }
        Ok(())
    }
}
struct State {
    source: Arc<SourceDocument>,
    fields: SourceRecordFieldCount,
    rows: Vec<Row>,
    repairs: usize,
}
impl State {
    fn empty_relation(
        &mut self,
        record: &ProjectSourceRecord,
        key: &str,
        destination: String,
        source_default: bool,
    ) -> Result<(), ProjectPatternsError> {
        let field = record.field(key)?;
        let reason = match field {
            None if source_default => Some(Normalization::SourceDefault),
            None => Some(Normalization::NativeDefault),
            Some(field) => match bounded_array(field.raw(), 0) {
                Err(SourceArrayError::Limit) => {
                    return Err(ProjectPatternsError::RelationsPending(field.path().clone()));
                }
                Ok(_) if key == "processors" => Some(Normalization::SourceType),
                Ok(_) => None,
                Err(SourceArrayError::Json(_)) => {
                    self.reject_field(record, key)?;
                    Some(Normalization::NativeDefault)
                }
            },
        };
        self.transfer(record, key, destination, reason)
    }
    fn identity<I: PersistentId>(
        &mut self,
        record: &ProjectSourceRecord,
        id: I,
        destination: String,
    ) -> Result<(), ProjectPatternsError> {
        self.rows.push(Row::SourceIdentity(
            metadata::field_path(record, "id")?,
            EntityIdentity::of(id),
        ));
        self.transfer(record, "id", destination, Some(Normalization::SourceType))
    }
    fn preflight(&self, book: &ReservedProjectNoteOwners) -> Result<(), ProjectPatternsError> {
        for pool in book.pools() {
            let parent = self
                .source
                .value(pool.parent())
                .ok_or(ProjectPatternsError::Context)?;
            if parent.starts_with(['{', '[']) {
                let _bounded = ProjectSourceRecord::capture(
                    self.source.clone(),
                    pool.parent().clone(),
                    ProjectRecordKind::Pattern,
                    self.fields,
                )?;
            }
            for entry in pool.entries() {
                if !self
                    .source
                    .value(entry.path())
                    .is_some_and(|raw| raw.starts_with(['{', '[']))
                {
                    continue;
                }
                let note = ProjectSourceRecord::capture(
                    self.source.clone(),
                    entry.path().clone(),
                    ProjectRecordKind::PatternNote,
                    self.fields,
                )?;
                for (key, kind) in [
                    ("glide", ProjectRecordKind::NoteGlide),
                    ("expression", ProjectRecordKind::NoteExpression),
                    ("ornament", ProjectRecordKind::NoteOrnament),
                ] {
                    if let Some(child) = self.block(&note, key, kind)? {
                        if kind == ProjectRecordKind::NoteGlide {
                            let _bounded =
                                self.block(&child, "from", ProjectRecordKind::NoteGlideFrom)?;
                        }
                        if kind == ProjectRecordKind::NoteExpression {
                            let _bounded =
                                self.block(&child, "vibrato", ProjectRecordKind::NoteVibrato)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }
}

fn omitted(disposition: ProjectOwnerDisposition) -> Omission {
    if disposition == ProjectOwnerDisposition::InvalidOwner {
        Omission::InvalidTopology
    } else {
        Omission::InvalidIdentity
    }
}
struct Context<'a> {
    owners: &'a ReservedProjectOwners,
    allocation: &'a AllocationBatch,
    authority: &'a AllocationAuthority,
    graphs: &'a [synth_project_v2::note_grid::NoteGrid],
}
impl Context<'_> {
    fn notes(
        &self,
        state: &mut State,
        parent: &ProjectSourceRecord,
        id: PatternId,
        destination: &str,
        lanes: &mut Vec<NoteLaneIntent>,
    ) -> Result<(Vec<synth_project_v2::notes::Note>, Vec<NoteId>), ProjectPatternsError> {
        let book = self
            .owners
            .note_owners()
            .ok_or(ProjectPatternsError::Context)?;
        let pool = book
            .pools()
            .iter()
            .find(|pool| pool.parent() == parent.path())
            .ok_or(ProjectPatternsError::Context)?;
        let key = parent
            .field("id")?
            .and_then(|field| serde_json::from_str(field.raw()).ok())
            .ok_or(ProjectPatternsError::Context)?;
        let mut drafts = Vec::new();
        let mut order = Vec::new();
        for entry in pool.entries() {
            if entry.disposition() != ProjectOwnerDisposition::Unique {
                state.rows.push(Row::Omitted(
                    entry.path().clone(),
                    omitted(entry.disposition()),
                ));
                continue;
            }
            let source = LegacyScopedNoteKey {
                pattern: key,
                note: entry.key().ok_or(ProjectPatternsError::Context)?,
            };
            let ProjectNoteOwnerResolution::Reserved { pattern, note } =
                book.resolve(self.owners, self.allocation, self.authority, source)?
            else {
                return Err(ProjectPatternsError::Context);
            };
            if pattern != id {
                return Err(ProjectPatternsError::Context);
            }
            order.push(note);
            drafts.push((note, entry.path().clone()));
        }
        drafts.sort_by_key(|(note, _)| *note);
        let mut notes = Vec::new();
        for (index, (id, path)) in drafts.into_iter().enumerate() {
            let record = ProjectSourceRecord::capture(
                state.source.clone(),
                path,
                ProjectRecordKind::PatternNote,
                state.fields,
            )?;
            let native = format!("{destination}/notes/{index}");
            state.identity(&record, id, format!("{native}/id"))?;
            state.transfer(
                &record,
                "id",
                format!("/editor/note_lanes/{}/note", lanes.len()),
                Some(Normalization::SourceType),
            )?;
            let graph = self.note_binding(state, &record, id, format!("{native}/note_graph"))?;
            let (note, lane) = state.note(
                &record,
                id,
                &native,
                format!("/editor/note_lanes/{}/lane", lanes.len()),
                graph,
            )?;
            notes.push(note);
            lanes.push(NoteLaneIntent { note: id, lane });
        }
        if pool.disposition() == ProjectPoolDisposition::Invalid {
            state.reject_field(parent, "notes")?;
        }
        let present = pool.disposition() == ProjectPoolDisposition::Present;
        let reason = Some(if present {
            Normalization::SourceType
        } else {
            Normalization::NativeDefault
        });
        state.transfer_policy(
            parent,
            "notes",
            format!("{destination}/notes"),
            reason,
            if present {
                "v1_pattern_notes_canonical_storage_v1"
            } else {
                "native_pattern_notes_empty_default_v1"
            }
            .into(),
        )?;
        state.transfer_policy(
            parent,
            "notes",
            format!("{destination}/note_order"),
            reason,
            if present {
                "v1_pattern_notes_authored_tie_order_v1"
            } else {
                "native_pattern_note_order_empty_default_v1"
            }
            .into(),
        )?;
        Ok((notes, order))
    }
}

impl Context<'_> {
    fn drafts(
        &self,
        state: &mut State,
        pool: &ProjectOwnerPool,
    ) -> Result<Vec<(PatternId, ProjectSourceRecord, ClipLength)>, ProjectPatternsError> {
        let mut drafts = Vec::new();
        for entry in pool.entries() {
            if entry.disposition() != ProjectOwnerDisposition::Unique {
                state.rows.push(Row::Omitted(
                    entry.path().clone(),
                    omitted(entry.disposition()),
                ));
                continue;
            }
            let key = entry.key().ok_or(ProjectPatternsError::Context)?;
            let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Pattern(id)) = self
                .owners
                .resolve(&state.source, self.allocation, self.authority, key)?
            else {
                return Err(ProjectPatternsError::Context);
            };
            let record = ProjectSourceRecord::capture(
                state.source.clone(),
                entry.path().clone(),
                ProjectRecordKind::Pattern,
                state.fields,
            )?;
            let length = record
                .field("length")?
                .and_then(|field| serde_json::from_str::<u64>(field.raw()).ok());
            match length.and_then(|length| ClipLength::try_from(length).ok()) {
                Some(length) => drafts.push((*id, record, length)),
                None => state.rows.push(Row::Omitted(
                    entry.path().clone(),
                    if length == Some(0) {
                        Omission::InvalidTopology
                    } else {
                        Omission::InvalidValue
                    },
                )),
            }
        }
        Ok(drafts)
    }

    fn pattern(
        &self,
        state: &mut State,
        draft: (PatternId, ProjectSourceRecord, ClipLength),
        index: usize,
        lanes: &mut Vec<NoteLaneIntent>,
        rack: Option<&racks::Rack>,
        automation: Vec<synth_project_v2::timeline::ClipLane>,
    ) -> Result<Pattern, ProjectPatternsError> {
        let (id, record, length) = draft;
        let destination = format!("/patterns/{index}");
        state.identity(&record, id, format!("{destination}/id"))?;
        let name = state.value(
            &record,
            "name",
            format!("{destination}/name"),
            "\"\"",
            false,
            values::Wire::Plain,
        )?;
        let description = state.value(
            &record,
            "description",
            format!("{destination}/description"),
            "\"\"",
            true,
            values::Wire::Plain,
        )?;
        let source_width = record
            .field("length")?
            .is_some_and(|field| serde_json::from_str::<u32>(field.raw()).is_ok());
        state.transfer(
            &record,
            "length",
            format!("{destination}/length"),
            (!source_width).then_some(Normalization::SourceRepair),
        )?;
        let note_graph = self.pattern_binding(state, &record, id, &destination, rack)?;
        let (notes, note_order) = self.notes(state, &record, id, &destination, lanes)?;
        if let Some(field) = record.field("next_note_id")? {
            state
                .rows
                .push(Row::Omitted(field.path().clone(), Omission::SourceIgnored));
        }
        state.unknown(&record);
        state.rows.push(Row::Unqualified(record.path().clone(), id));
        Ok(Pattern {
            id,
            name,
            description,
            length,
            notes,
            note_order,
            node_slots: Vec::new(),
            automation,
            note_graph,
        })
    }
}

/// Generated rack and automation IDs continue the original batch. Install all
/// returned pools/layouts before reporting. Extracted automation plans require
/// the later owner/occurrence join; their pending trace cannot complete a report.
pub fn prepare_project_patterns(
    owners: &ReservedProjectOwners,
    allocation: &mut AllocationBatch,
    authority: &AllocationAuthority,
    limits: ProjectPatternLimits,
) -> Result<PreparedProjectPatterns, ProjectPatternsError> {
    owners.check_allocation(allocation, authority)?;
    let fields = limits.fields;
    let book = owners.note_owners().ok_or(ProjectPatternsError::Context)?;
    let source = owners.census().source();
    let pool = owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::Pattern).then_some(pool))
        .ok_or(ProjectPatternsError::Context)?;
    let empty = pool_defaults::empty_pool_projection(source, pool, fields)?;
    let mut state = State {
        source: source.clone(),
        fields,
        rows: Vec::new(),
        repairs: 0,
    };
    state.preflight(book)?;
    let raw_automation = automation::preflight(&state, pool, limits.automation)?;
    let raw_racks = racks::preflight(&state, book, limits.racks)?;
    let mut drafts = Context {
        owners,
        allocation,
        authority,
        graphs: &[],
    }
    .drafts(&mut state, pool)?;
    drafts.sort_by_key(|(id, _, _)| *id);
    // Pooled graph admission performs its complete raw preflight before its
    // first allocation. Automation and rack raw bounds were checked above.
    let pooled = prepare_project_note_graphs(owners, allocation, authority, limits.graphs)?;
    let (mut inline, automation) =
        automation::prepare(&mut state, &drafts, raw_automation, allocation)?;
    let prepared_racks = racks::prepare(&state, &drafts, raw_racks, allocation, limits.racks)?;
    let context = Context {
        owners,
        allocation,
        authority,
        graphs: &pooled.graphs,
    };
    let mut patterns = Vec::new();
    let mut lanes = Vec::new();
    if !pool.entries().is_empty() {
        state.rows.push(Row::Field(
            metadata::Transfer {
                origin: metadata::TransferOrigin::Unproven,
                source: pool.path().clone(),
                destination: "/patterns".into(),
                normalization: Some(Normalization::SourceType),
            },
            "v1_pattern_collection_projection_v1".into(),
        ));
    }
    for (index, (id, record, length)) in drafts.into_iter().enumerate() {
        patterns.push(context.pattern(
            &mut state,
            (id, record, length),
            index,
            &mut lanes,
            prepared_racks.get(&id),
            inline.remove(&id).unwrap_or_default(),
        )?);
    }
    let mut note_graphs: Vec<_> = prepared_racks
        .values()
        .map(|rack| rack.graph.clone())
        .collect();
    let mut graph_layouts: Vec<_> = prepared_racks
        .values()
        .map(|rack| rack.layout.clone())
        .collect();
    note_graphs.extend(pooled.graphs);
    note_graphs.sort_by_key(|graph| graph.id);
    graph_layouts.extend(pooled.layouts);
    graph_layouts.sort_by_key(|layout| layout.id);
    Ok(PreparedProjectPatterns {
        trace: ProjectPatternsTrace {
            source: source.clone(),
            expected: patterns.clone(),
            lanes: lanes.clone(),
            rows: state.rows,
            empty,
            namespace: owners.allocation().namespace(),
            racks: prepared_racks.into_values().collect(),
            pooled: pooled.trace,
            automation_pending: !automation.is_empty(),
            automation_lineage: automation.lineage().clone(),
            joined_automation: None,
        },
        patterns,
        note_lanes: lanes,
        note_graphs,
        graph_layouts,
        automation,
    })
}
