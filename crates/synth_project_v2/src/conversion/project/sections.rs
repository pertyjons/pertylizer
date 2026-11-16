//! Reserved arrangement sections with canonical start order and immutable evidence.
mod fields;
use super::*;
use crate::{
    authoring::{AllocationAuthority, AllocationBatch},
    automation::SongTick,
    conversion::{
        report::{
            Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceDocument},
    },
    identity::SectionId,
    transport::{Section, SectionKind, SectionLength},
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, thiserror::Error)]
pub enum ProjectSectionsError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("section census and reservations disagree")]
    Context,
}
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectSections {
    pub sections: Vec<Section>,
    pub trace: ProjectSectionsTrace,
}
#[derive(Debug)]
enum Row {
    Mapped(JsonPointer, SectionId),
    Field(metadata::Transfer),
    Omitted(JsonPointer, Omission),
}
#[derive(Debug)]
#[must_use]
pub struct ProjectSectionsTrace {
    source: Arc<SourceDocument>,
    expected: Vec<Section>,
    rows: Vec<Row>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
}
impl ProjectSectionsTrace {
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
        if report.candidate()?.data().transport.sections != self.expected {
            return Err(ReportError::Destination);
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::Sections)?;
        }
        for row in self.rows {
            let (path, action) = match row {
                Row::Mapped(path, id) => (
                    path,
                    ReportAction::Exact {
                        destination: ReportDestination::entity(id),
                    },
                ),
                Row::Omitted(path, reason) => {
                    if report.is_complete_project() {
                        report.omit_interpreted_value(path, reason)?;
                        continue;
                    }
                    (path, ReportAction::Omitted { reason })
                }
                Row::Field(transfer) => {
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(transfer.destination.clone())?,
                    };
                    let action = match transfer.normalization {
                        None => ReportAction::Exact { destination },
                        Some(reason) => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new("v1_section_authored_fields_v1".into())?,
                            evidence: None,
                        },
                    };
                    transfer.emit(report, action)?;
                    continue;
                }
            };
            report.record(path, action)?;
        }
        Ok(())
    }
}
struct Draft {
    record: ProjectSourceRecord,
    id: SectionId,
    kind: SectionKind,
    start: SongTick,
    length: SectionLength,
}
fn bounded_records(
    source: &Arc<SourceDocument>,
    pool: &ProjectOwnerPool,
    fields: SourceRecordFieldCount,
) -> Result<BTreeMap<JsonPointer, ProjectSourceRecord>, SourceRecordError> {
    let mut result = BTreeMap::new();
    for entry in pool.entries() {
        if !source
            .value(entry.path())
            .is_some_and(|raw| raw.starts_with(['{', '[']))
        {
            continue;
        }
        let record = ProjectSourceRecord::capture(
            source.clone(),
            entry.path().clone(),
            ProjectRecordKind::Section,
            fields,
        )?;
        if let Some(color) = record.field("color")?
            && source
                .value(color.path())
                .is_some_and(|raw| raw.starts_with(['{', '[']))
        {
            let _bounded_color = ProjectSourceRecord::capture(
                source.clone(),
                color.path().clone(),
                ProjectRecordKind::SectionColor,
                fields,
            )?;
        }
        result.insert(entry.path().clone(), record);
    }
    Ok(result)
}
fn draft(
    record: ProjectSourceRecord,
    id: SectionId,
) -> Result<Result<Draft, Omission>, SourceRecordError> {
    let kind = fields::read::<SectionKind>(&record, "kind")?;
    let start = fields::read::<SongTick>(&record, "start")?;
    let raw_length = fields::read::<u32>(&record, "length")?;
    let (Some(kind), Some(start), Some(raw_length)) = (kind, start, raw_length) else {
        return Ok(Err(Omission::InvalidValue));
    };
    let Ok(length) = SectionLength::try_from(u64::from(raw_length)) else {
        return Ok(Err(Omission::InvalidTopology));
    };
    if start.as_u64().checked_add(length.as_u64()).is_none() {
        return Ok(Err(Omission::InvalidTopology));
    }
    Ok(Ok(Draft {
        record,
        id,
        kind,
        start,
        length,
    }))
}
/// Census limits bound raw owner count before this per-record field preflight.
/// No allocation is committed, and the input batch is never replaced.
pub fn prepare_project_sections(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    fields: SourceRecordFieldCount,
) -> Result<PreparedProjectSections, ProjectSectionsError> {
    owners.check_allocation(allocation, authority)?;
    let source = owners.census().source();
    let pool = owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::Section).then_some(pool))
        .ok_or(ProjectSectionsError::Context)?;
    let empty = pool_defaults::empty_pool_projection(source, pool, fields)?;
    let mut records = bounded_records(source, pool, fields)?;
    let mut drafts = Vec::new();
    let mut rows = Vec::new();
    if !pool.entries().is_empty() {
        rows.push(Row::Field(metadata::Transfer {
            origin: metadata::TransferOrigin::Source,
            source: pool.path().clone(),
            destination: "/transport/sections".into(),
            normalization: Some(Normalization::SourceType),
        }));
    }
    for entry in pool.entries() {
        if entry.disposition() != ProjectOwnerDisposition::Unique {
            rows.push(Row::Omitted(
                entry.path().clone(),
                if entry.disposition() == ProjectOwnerDisposition::InvalidOwner {
                    Omission::InvalidTopology
                } else {
                    Omission::InvalidIdentity
                },
            ));
            continue;
        }
        let Some(ProjectOwnerKey::Section(source_id)) = entry.key() else {
            return Err(ProjectSectionsError::Context);
        };
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Section(id)) = owners.resolve(
            source,
            allocation,
            authority,
            ProjectOwnerKey::Section(source_id),
        )?
        else {
            return Err(ProjectSectionsError::Context);
        };
        let record = records
            .remove(entry.path())
            .ok_or(ProjectSectionsError::Context)?;
        match draft(record, *id)? {
            Ok(draft) => drafts.push(draft),
            Err(reason) => rows.push(Row::Omitted(entry.path().clone(), reason)),
        }
    }
    // Stable sort preserves author order for concurrent/equal-start sections.
    drafts.sort_by_key(|draft| draft.start);
    let mut sections = Vec::with_capacity(drafts.len());
    for (index, draft) in drafts.into_iter().enumerate() {
        sections.push(fields::materialize(
            source, draft, index, fields, &mut rows,
        )?);
    }
    Ok(PreparedProjectSections {
        trace: ProjectSectionsTrace {
            source: source.clone(),
            expected: sections.clone(),
            rows,
            empty,
        },
        sections,
    })
}
