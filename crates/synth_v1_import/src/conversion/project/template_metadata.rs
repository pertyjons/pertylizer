//! Standalone GroupTemplate text/color/tags without source-project ownership.
use super::{
    ProjectRecordKind, ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount,
    metadata::{self, MetadataTagsError, Transfer},
    patch_metadata::{color, optional_text},
};
use crate::{
    authoring::saved_metadata::SavedMetadataTagCount,
    conversion::{
        report::{
            Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, SnapshotFieldPath,
        },
        source::{ConversionSourceKind, JsonPointer, SourceDocument, StandaloneSourceKind},
    },
};
use std::sync::Arc;
use synth_project_v2::standalone::{TemplateCategory, TemplateMetadata};
#[derive(Debug, thiserror::Error)]
pub enum TemplateMetadataError {
    #[error("template metadata requires an actual standalone GroupTemplate source")]
    Source,
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("source template tags exceed the trusted row limit")]
    TagLimit,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedTemplateMetadata {
    source: Arc<SourceDocument>,
    metadata: TemplateMetadata,
    transfers: Vec<Transfer>,
    omitted: Vec<(JsonPointer, Omission)>,
}
impl ConvertedTemplateMetadata {
    pub const fn metadata(&self) -> &TemplateMetadata {
        &self.metadata
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let native = report.target().unhosted_template()?;
        if native.metadata != self.metadata
            || native.layout.groups.len() != 1
            || native.layout.groups[0].name != self.metadata.name
            || native.layout.groups[0].color != self.metadata.color
        {
            return Err(ReportError::Destination);
        }
        for transfer in &self.transfers {
            if matches!(
                transfer.normalization,
                Some(Normalization::NativeDefault | Normalization::NativeAbsence)
            ) {
                report.rejected_compound(&transfer.source, &transfer.destination)?;
            }
            let mut prefixes = vec!["/metadata"];
            if matches!(transfer.destination.as_str(), "/name" | "/color") {
                prefixes.push("/layout/groups/0");
            }
            for prefix in prefixes {
                let destination = ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(format!("{prefix}{}", transfer.destination))?,
                };
                transfer.emit(
                    report,
                    match transfer.normalization {
                        None => ReportAction::Exact { destination },
                        Some(reason) => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new(
                                "v1_unhosted_template_metadata_leaf_repairs_v1".into(),
                            )?,
                            evidence: None,
                        },
                    },
                )?;
            }
        }
        for (path, reason) in &self.omitted {
            report.omit_interpreted_value(path.clone(), *reason)?;
        }
        Ok(())
    }
}
pub fn convert_unhosted_template_metadata(
    source: Arc<SourceDocument>,
    fields: SourceRecordFieldCount,
    tags: SavedMetadataTagCount,
) -> Result<ConvertedTemplateMetadata, TemplateMetadataError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::GroupTemplate) {
        return Err(TemplateMetadataError::Source);
    }
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::GroupTemplate,
        fields,
    )?;
    let mut transfers = Vec::new();
    let name = metadata::text(
        Some(&record),
        record.path(),
        "name",
        "/name",
        "",
        false,
        &mut transfers,
    )?;
    let author_text = optional_text(&record, "author", "/author_text", &mut transfers)?;
    let description = optional_text(&record, "description", "/description", &mut transfers)?;
    let color = color(&record, &mut transfers)?;
    let field = record.field("category")?;
    let (category, normalization) = match field {
        None => (None, Some(Normalization::SourceDefault)),
        Some(field) if field.raw() == "null" => (None, None),
        Some(field) => match serde_json::from_str::<TemplateCategory>(field.raw()) {
            Ok(value) => (Some(value), None),
            Err(_) => (None, Some(Normalization::NativeAbsence)),
        },
    };
    transfers.push(Transfer {
        origin: metadata::TransferOrigin::field(&record, "category")?,
        source: metadata::field_path(&record, "category")?,
        destination: "/category".into(),
        normalization,
    });
    let tags = metadata::tags(&record, tags).map_err(|error| match error {
        MetadataTagsError::Record(error) => TemplateMetadataError::Record(error),
        MetadataTagsError::Limit => TemplateMetadataError::TagLimit,
        MetadataTagsError::Json(error) => TemplateMetadataError::Json(error),
    })?;
    transfers.extend(tags.transfers);
    Ok(ConvertedTemplateMetadata {
        source,
        metadata: TemplateMetadata {
            name,
            author_text,
            description,
            category,
            tags: tags.values,
            color,
        },
        transfers,
        omitted: tags.omitted,
    })
}
