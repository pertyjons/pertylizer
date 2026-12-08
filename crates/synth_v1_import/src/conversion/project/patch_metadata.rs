//! Shared patch metadata fields with explicit project-owner or standalone provenance.
use super::{
    ProjectOwnerKey, ProjectOwnerResolution, ProjectRecordKind, ProjectReservationError,
    ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution, ReservedProjectOwner,
    ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount,
    metadata::{Transfer, author, field_path, text},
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
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::PatchMetadata,
    values::ProjectColor,
};

#[derive(Debug, Clone, Copy)]
pub struct PatchMetadataLimits {
    pub fields: SourceRecordFieldCount,
    pub tags: SavedMetadataTagCount,
}
#[derive(Debug, thiserror::Error)]
pub enum PatchMetadataError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("source must be an explicitly admitted standalone patch")]
    StandalonePatchRequired,
    #[error("source instrument has no unique reserved owner")]
    OwnerUnavailable,
    #[error("source instrument has no required patch record")]
    MissingPatch,
    #[error("source patch tags exceed the trusted tag count")]
    TagLimit,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedPatchMetadata {
    source: Arc<SourceDocument>,
    owner: ReservedInstrumentOwner,
    fields: PatchMetadataFields,
}
#[derive(Debug)]
struct PatchMetadataFields {
    metadata: PatchMetadata,
    transfers: Vec<Transfer>,
    omitted: Vec<(JsonPointer, Omission)>,
}
impl ConvertedPatchMetadata {
    pub const fn metadata(&self) -> &PatchMetadata {
        &self.fields.metadata
    }
    pub const fn owner(&self) -> ReservedInstrumentOwner {
        self.owner
    }
    /// Destination indices are derived from the final stable owner identities,
    /// never from source order. Failed emission poisons report completion.
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let (index, instrument) = report
            .candidate()?
            .data()
            .instruments
            .iter()
            .enumerate()
            .find(|(_, instrument)| instrument.id == self.owner.instrument())
            .ok_or(ReportError::Destination)?;
        if instrument.patch.id != self.owner.patch()
            || instrument.patch.metadata != self.fields.metadata
        {
            return Err(ReportError::Destination);
        }
        let prefix = format!("/instruments/{index}/patch/metadata");
        self.fields.emit_checked(report, &prefix)
    }
}
impl PatchMetadataFields {
    fn emit_checked(
        &self,
        report: &mut ReportBuilder<'_>,
        prefix: &str,
    ) -> Result<(), ReportError> {
        for transfer in &self.transfers {
            if matches!(
                transfer.normalization,
                Some(Normalization::NativeDefault | Normalization::NativeAbsence)
            ) {
                report.rejected_compound(&transfer.source, &transfer.destination)?;
            }
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse(format!("{prefix}{}", transfer.destination))?,
            };
            let action = match transfer.normalization {
                None => ReportAction::Exact { destination },
                Some(reason) => ReportAction::Normalized {
                    destination,
                    reason,
                    policy: PolicyId::new("v1_patch_metadata_leaf_repairs_v1".to_owned())?,
                    evidence: None,
                },
            };
            transfer.emit(report, action)?;
        }
        for (path, reason) in &self.omitted {
            report.omit_interpreted_value(path.clone(), *reason)?;
        }
        Ok(())
    }
}
/// The source path and all native owner IDs come from the same live reservation.
/// Invalid metadata leaves are repaired independently. A missing/scalar required
/// patch is an explicit error for the outer owner-disposition stage, not an empty
/// fabricated patch. This component does not construct graph/settings content.
pub fn convert_instrument_patch_metadata(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    source_id: LegacyInstrumentId,
    limits: PatchMetadataLimits,
) -> Result<ConvertedPatchMetadata, PatchMetadataError> {
    let source = owners.census().source();
    let key = ProjectOwnerKey::Instrument(source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) =
        owners.resolve(source, allocation, authority, key)?
    else {
        return Err(PatchMetadataError::OwnerUnavailable);
    };
    let ProjectOwnerResolution::Unique(path) = owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(ProjectReservationError::Invariant.into());
    };
    let instrument = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        limits.fields,
    )?;
    let patch = instrument
        .field("patch")?
        .ok_or(PatchMetadataError::MissingPatch)?;
    let record = ProjectSourceRecord::capture(
        source.clone(),
        patch.path().clone(),
        ProjectRecordKind::Patch,
        limits.fields,
    )?;
    Ok(ConvertedPatchMetadata {
        source: source.clone(),
        owner: *owner,
        fields: parse_patch_metadata(record, limits)?,
    })
}
/// Metadata from an actual standalone Patch root; no project owner is allocated.
#[derive(Debug)]
#[must_use]
pub struct StandalonePatchMetadata {
    source: Arc<SourceDocument>,
    fields: PatchMetadataFields,
}
impl StandalonePatchMetadata {
    pub const fn metadata(&self) -> &PatchMetadata {
        &self.fields.metadata
    }
    /// Verify the complete metadata against an actual instrument preset before
    /// emitting its package-relative destinations. Failure poisons the report.
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self.emit_checked(report);
        result.map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let metadata = report.target().standalone_patch_metadata()?;
        if metadata != &self.fields.metadata {
            return Err(ReportError::Destination);
        }
        self.fields
            .emit_checked(report, "/content/instrument/patch/metadata")
    }
}
pub fn convert_standalone_patch_metadata(
    source: Arc<SourceDocument>,
    limits: PatchMetadataLimits,
) -> Result<StandalonePatchMetadata, PatchMetadataError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::Patch) {
        return Err(PatchMetadataError::StandalonePatchRequired);
    }
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Patch,
        limits.fields,
    )?;
    Ok(StandalonePatchMetadata {
        source,
        fields: parse_patch_metadata(record, limits)?,
    })
}
fn parse_patch_metadata(
    record: ProjectSourceRecord,
    limits: PatchMetadataLimits,
) -> Result<PatchMetadataFields, PatchMetadataError> {
    let mut transfers = Vec::new();
    let mut unknown = Vec::new();
    let name = text(
        Some(&record),
        record.path(),
        "name",
        "/name",
        "",
        false,
        &mut transfers,
    )?;
    let version = text(
        Some(&record),
        record.path(),
        "version",
        "/version",
        "1.0",
        true,
        &mut transfers,
    )?;
    let description = optional_text(&record, "description", "/description", &mut transfers)?;
    let notes = optional_text(&record, "notes", "/notes", &mut transfers)?;
    let author = author(
        &record,
        "/author",
        limits.fields,
        &mut transfers,
        &mut unknown,
    )?;
    let color = color(&record, &mut transfers)?;
    let mut converted = PatchMetadataFields {
        metadata: PatchMetadata {
            name,
            version,
            description,
            notes,
            author,
            color,
            tags: Vec::new(),
        },
        transfers,
        omitted: unknown
            .into_iter()
            .map(|path| (path, Omission::UnknownField))
            .collect(),
    };
    // Unknown patch members and graph/settings fields belong to the outer patch
    // converter, which also handles module, connection and group ownership.
    let tags = super::metadata::tags(&record, limits.tags).map_err(|error| match error {
        super::metadata::MetadataTagsError::Record(error) => PatchMetadataError::Record(error),
        super::metadata::MetadataTagsError::Limit => PatchMetadataError::TagLimit,
        super::metadata::MetadataTagsError::Json(error) => PatchMetadataError::Json(error),
    })?;
    converted.metadata.tags = tags.values;
    converted.transfers.extend(tags.transfers);
    converted.omitted.extend(tags.omitted);
    Ok(converted)
}
pub(super) fn optional_text(
    record: &ProjectSourceRecord,
    name: &str,
    destination: &str,
    transfers: &mut Vec<Transfer>,
) -> Result<Option<String>, SourceRecordError> {
    let field = record.field(name)?;
    let mut origin = super::metadata::TransferOrigin::field(record, name)?;
    let (value, normalization) = match field {
        None => (None, Some(Normalization::SourceDefault)),
        Some(field) if field.raw() == "null" => (None, None),
        Some(field) => match serde_json::from_str::<String>(field.raw()) {
            Ok(value) => (Some(value), None),
            Err(_) => {
                origin = super::metadata::TransferOrigin::RejectedSource;
                (None, Some(Normalization::NativeAbsence))
            }
        },
    };
    transfers.push(Transfer {
        origin,
        source: field_path(record, name)?,
        destination: destination.to_owned(),
        normalization,
    });
    Ok(value)
}
pub(super) fn color(
    record: &ProjectSourceRecord,
    transfers: &mut Vec<Transfer>,
) -> Result<Option<ProjectColor>, SourceRecordError> {
    let field = record.field("color")?;
    let mut origin = super::metadata::TransferOrigin::field(record, "color")?;
    let (value, normalization) = match field {
        None => (None, Some(Normalization::SourceDefault)),
        Some(field) if field.raw() == "null" => (None, None),
        Some(field) => match serde_json::from_str::<String>(field.raw())
            .ok()
            .and_then(|value| crate::authoring::saved_metadata::parse_color(&value).ok())
        {
            Some(color) => (Some(color), Some(Normalization::SourceType)),
            None => {
                origin = super::metadata::TransferOrigin::RejectedSource;
                (None, Some(Normalization::NativeAbsence))
            }
        },
    };
    transfers.push(Transfer {
        origin,
        source: field_path(record, "color")?,
        destination: "/color".to_owned(),
        normalization,
    });
    Ok(value)
}
