//! Best-effort project credit and song text, independent of graph construction.
use super::{
    ProjectRecordKind, ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount,
    SourceRecordShape,
};
use crate::{
    conversion::{
        report::{
            Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceDocument},
    },
    document::{Author, ProjectMetadata},
};
use std::sync::Arc;

#[derive(Debug, thiserror::Error)]
pub enum ProjectMetadataError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
}
#[derive(Debug, Clone, Copy)]
pub(super) enum TransferOrigin {
    /// A partial component trace has not established project source ownership.
    Unproven,
    Source,
    RejectedSource,
    DefaultAnchor,
    ProjectProjection,
}
impl TransferOrigin {
    pub(super) fn field(
        record: &ProjectSourceRecord,
        name: &str,
    ) -> Result<Self, SourceRecordError> {
        Ok(if record.field(name)?.is_some() {
            Self::Source
        } else {
            Self::DefaultAnchor
        })
    }
}
#[derive(Debug)]
pub(super) struct Transfer {
    pub(super) origin: TransferOrigin,
    pub(super) source: JsonPointer,
    pub(super) destination: String,
    pub(super) normalization: Option<Normalization>,
}
impl Transfer {
    pub(super) fn emit(
        &self,
        report: &mut ReportBuilder<'_>,
        action: ReportAction,
    ) -> Result<(), ReportError> {
        self.origin.emit(&self.source, report, action)
    }
}
impl TransferOrigin {
    pub(super) fn emit(
        self,
        source: &JsonPointer,
        report: &mut ReportBuilder<'_>,
        action: ReportAction,
    ) -> Result<(), ReportError> {
        if matches!(self, Self::RejectedSource) && report.is_complete_project() {
            report.omit_interpreted_value(source.clone(), Omission::InvalidValue)?;
        }
        match self {
            Self::Unproven | Self::DefaultAnchor => report.record(source.clone(), action),
            Self::ProjectProjection if !report.is_complete_project() => Ok(()),
            Self::Source | Self::RejectedSource | Self::ProjectProjection => {
                report.record_interpreted(source.clone(), action)
            }
        }
    }
}
/// The trace is tied to the source allocation and the complete resulting metadata.
/// Empty text repairs invalid required text; absent optional credit remains absent.
#[derive(Debug)]
#[must_use]
pub struct ConvertedProjectMetadata {
    source: Arc<SourceDocument>,
    metadata: ProjectMetadata,
    transfers: Vec<Transfer>,
    unknown: Vec<JsonPointer>,
}
impl ConvertedProjectMetadata {
    pub const fn metadata(&self) -> &ProjectMetadata {
        &self.metadata
    }
    /// Emit only after final candidate construction. Any mismatch/failure poisons
    /// the report; equal text from a separately captured source is insufficient.
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self.emit_checked(report);
        result.map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        if report.candidate()?.data().metadata != self.metadata {
            return Err(ReportError::Destination);
        }
        for transfer in &self.transfers {
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse(transfer.destination.to_owned())?,
            };
            let action = match transfer.normalization {
                None => ReportAction::Exact { destination },
                Some(reason) => ReportAction::Normalized {
                    destination,
                    reason,
                    policy: PolicyId::new("v1_project_metadata_text_and_credit_v1".to_owned())?,
                    evidence: None,
                },
            };
            transfer.emit(report, action)?;
        }
        for path in &self.unknown {
            report.omit_interpreted_value(path.clone(), Omission::UnknownField)?;
        }
        Ok(())
    }
}
/// All limits are trusted operation inputs. This component consumes only Song's
/// three text fields and Project.author; other root/owner fields remain for their
/// respective converters. Invalid/absent Song supplies explicit native empty text,
/// never a claim that a complete source Song was admitted.
pub fn convert_project_metadata(
    source: Arc<SourceDocument>,
    limit: SourceRecordFieldCount,
) -> Result<ConvertedProjectMetadata, ProjectMetadataError> {
    let root = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Project,
        limit,
    )?;
    let song_field = root.field("song")?;
    let song = match song_field.as_ref() {
        Some(field) => optional_record(&source, field.path(), ProjectRecordKind::Song, limit)?,
        None => None,
    };
    let song_anchor = song_field
        .as_ref()
        .map_or_else(|| root.path().member("song"), |field| field.path().clone());
    let mut transfers = Vec::new();
    let name = text(
        song.as_ref(),
        &song_anchor,
        "name",
        "/metadata/name",
        "",
        false,
        &mut transfers,
    )?;
    let song_author = text(
        song.as_ref(),
        &song_anchor,
        "author",
        "/metadata/song_author",
        "",
        false,
        &mut transfers,
    )?;
    let description = text(
        song.as_ref(),
        &song_anchor,
        "description",
        "/metadata/description",
        "",
        true,
        &mut transfers,
    )?;
    let mut unknown = Vec::new();
    let author = author(
        &root,
        "/metadata/author",
        limit,
        &mut transfers,
        &mut unknown,
    )?;
    Ok(ConvertedProjectMetadata {
        source,
        metadata: ProjectMetadata {
            name,
            description,
            song_author,
            author,
        },
        transfers,
        unknown,
    })
}
pub(super) fn optional_record(
    source: &Arc<SourceDocument>,
    path: &JsonPointer,
    kind: ProjectRecordKind,
    limit: SourceRecordFieldCount,
) -> Result<Option<ProjectSourceRecord>, SourceRecordError> {
    match ProjectSourceRecord::capture(source.clone(), path.clone(), kind, limit) {
        Ok(record) => Ok(Some(record)),
        Err(SourceRecordError::Shape) => Ok(None),
        Err(error) => Err(error),
    }
}
pub(super) fn text(
    record: Option<&ProjectSourceRecord>,
    anchor: &JsonPointer,
    name: &str,
    destination: &str,
    default: &str,
    source_default: bool,
    transfers: &mut Vec<Transfer>,
) -> Result<String, SourceRecordError> {
    let field = record
        .map(|record| record.field(name))
        .transpose()?
        .flatten();
    let parsed = field
        .as_ref()
        .and_then(|field| serde_json::from_str::<String>(field.raw()).ok());
    let normalization = if parsed.is_some() {
        None
    } else if record.is_some() && field.is_none() && source_default {
        Some(Normalization::SourceDefault)
    } else {
        Some(Normalization::NativeDefault)
    };
    transfers.push(Transfer {
        origin: if field.is_some() && parsed.is_none() {
            TransferOrigin::RejectedSource
        } else if field.is_some() {
            TransferOrigin::Source
        } else {
            TransferOrigin::DefaultAnchor
        },
        source: field.as_ref().map_or_else(
            || match record {
                Some(record) if record.shape() == SourceRecordShape::Object => {
                    record.path().member(name)
                }
                _ => anchor.clone(),
            },
            |field| field.path().clone(),
        ),
        destination: destination.to_owned(),
        normalization,
    });
    if let Some(record) = record
        && record.is_empty()
    {
        transfers.push(Transfer {
            origin: TransferOrigin::ProjectProjection,
            source: record.path().clone(),
            destination: destination.to_owned(),
            normalization,
        });
    }
    Ok(parsed.unwrap_or_else(|| default.to_owned()))
}

pub(super) fn field_path(
    record: &ProjectSourceRecord,
    name: &str,
) -> Result<JsonPointer, SourceRecordError> {
    Ok(match record.field(name)? {
        Some(field) => field.path().clone(),
        None if record.shape() == SourceRecordShape::Object => record.path().member(name),
        None => record.path().clone(),
    })
}
pub(super) fn author(
    record: &ProjectSourceRecord,
    destination: &str,
    limit: SourceRecordFieldCount,
    transfers: &mut Vec<Transfer>,
    unknown: &mut Vec<JsonPointer>,
) -> Result<Option<Author>, SourceRecordError> {
    let source = record.source();
    Ok(match record.field("author")? {
        None => {
            transfers.push(Transfer {
                origin: TransferOrigin::DefaultAnchor,
                source: field_path(record, "author")?,
                destination: destination.to_owned(),
                normalization: Some(Normalization::SourceDefault),
            });
            None
        }
        Some(field) if field.raw() == "null" => {
            transfers.push(Transfer {
                origin: TransferOrigin::Source,
                source: field.path().clone(),
                destination: destination.to_owned(),
                normalization: None,
            });
            None
        }
        Some(field) => {
            match optional_record(source, field.path(), ProjectRecordKind::Author, limit)? {
                None => {
                    transfers.push(Transfer {
                        origin: TransferOrigin::RejectedSource,
                        source: field.path().clone(),
                        destination: destination.to_owned(),
                        normalization: Some(Normalization::NativeAbsence),
                    });
                    None
                }
                Some(record) => {
                    let mut credit = |name: &str| {
                        text(
                            Some(&record),
                            record.path(),
                            name,
                            &format!("{destination}/{name}"),
                            "",
                            true,
                            transfers,
                        )
                    };
                    let author = Author {
                        name: credit("name")?,
                        email: credit("email")?,
                        website: credit("website")?,
                        license: credit("license")?,
                    };
                    unknown.extend(record.unknown_fields().cloned());
                    Some(author)
                }
            }
        }
    })
}

#[derive(Debug, thiserror::Error)]
pub(super) enum MetadataTagsError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("metadata tags exceed the trusted row limit")]
    Limit,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
pub(super) struct MetadataTags {
    pub(super) values: Vec<String>,
    pub(super) transfers: Vec<Transfer>,
    pub(super) omitted: Vec<(JsonPointer, Omission)>,
}
pub(super) fn tags(
    record: &ProjectSourceRecord,
    limit: crate::authoring::saved_metadata::SavedMetadataTagCount,
) -> Result<MetadataTags, MetadataTagsError> {
    use crate::conversion::source::{SourceArrayError, bounded_array};
    let field = record.field("tags")?;
    let rejected_container = field
        .as_ref()
        .is_some_and(|field| !field.raw().starts_with('['));
    let mut normalization = match &field {
        None => Some(Normalization::SourceDefault),
        Some(field) if !field.raw().starts_with('[') => Some(Normalization::NativeDefault),
        Some(_) => None,
    };
    let mut result = MetadataTags {
        values: Vec::new(),
        transfers: Vec::new(),
        omitted: Vec::new(),
    };
    if let Some(field) = field.filter(|_| normalization.is_none()) {
        let rows = bounded_array(field.raw(), limit.get()).map_err(|error| match error {
            SourceArrayError::Limit => MetadataTagsError::Limit,
            SourceArrayError::Json(error) => MetadataTagsError::Json(error),
        })?;
        if !rows.is_empty() {
            for (index, row) in rows.iter().enumerate() {
                let path = field.path().member(&index.to_string());
                match serde_json::from_str::<String>(row.get()) {
                    Ok(value) => {
                        result.transfers.push(Transfer {
                            origin: TransferOrigin::Source,
                            source: path,
                            destination: format!("/tags/{}", result.values.len()),
                            normalization: None,
                        });
                        result.values.push(value);
                    }
                    Err(_) => result.omitted.push((path, Omission::InvalidValue)),
                }
            }
            if !result.values.is_empty() {
                return Ok(result);
            }
            normalization = Some(Normalization::NativeDefault);
        }
    }
    result.transfers.push(Transfer {
        origin: if rejected_container {
            TransferOrigin::RejectedSource
        } else {
            TransferOrigin::field(record, "tags")?
        },
        source: field_path(record, "tags")?,
        destination: "/tags".to_owned(),
        normalization,
    });
    Ok(result)
}
