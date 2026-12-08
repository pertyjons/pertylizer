//! Return bus metadata and faders, independent of its insert graph and sends.
use super::{
    ProjectOwnerKey, ProjectOwnerResolution, ProjectRecordKind, ProjectReservationError,
    ProjectSourceRecord, ReservedOwnerResolution, ReservedProjectOwner, ReservedProjectOwners,
    ReservedReturnOwner, SourceRecordError, SourceRecordFieldCount,
    metadata::{Transfer, field_path},
    mixer_controls::{MixerControlError, MixerControlFields, MixerSourceKind},
};
use crate::{
    authoring::copy::legacy_modules::library::instruments::mixer::LegacyReturnKey,
    conversion::{
        report::{
            Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceDocument},
    },
};
use std::sync::Arc;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{ReturnBus, TrackMetadata, TrackPerformanceMix},
};

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectReturnControls {
    pub metadata: TrackMetadata,
    pub mix: TrackPerformanceMix,
}
impl ProjectReturnControls {
    fn capture(bus: &ReturnBus) -> Self {
        Self {
            metadata: bus.metadata.clone(),
            mix: bus.mix.clone(),
        }
    }
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectReturnControlsError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("source return has no unique reservation or native owner roles differ")]
    Context,
}
impl From<MixerControlError> for ProjectReturnControlsError {
    fn from(error: MixerControlError) -> Self {
        match error {
            MixerControlError::Record(error) => Self::Record(error),
            MixerControlError::Json(error) => Self::Json(error),
        }
    }
}
#[derive(Debug)]
pub struct ProjectReturnControlsContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub allocation: &'a AllocationBatch,
    pub authority: &'a AllocationAuthority,
    pub source_id: LegacyReturnKey,
    pub fields: SourceRecordFieldCount,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedProjectReturnControls {
    source: Arc<SourceDocument>,
    owner: ReservedReturnOwner,
    identity: JsonPointer,
    values: ProjectReturnControls,
    transfers: Vec<Transfer>,
    native_zero: Vec<(JsonPointer, String)>,
    omitted: Vec<(JsonPointer, Omission)>,
}
impl ConvertedProjectReturnControls {
    pub const fn owner(&self) -> ReservedReturnOwner {
        self.owner
    }
    pub const fn values(&self) -> &ProjectReturnControls {
        &self.values
    }
    pub fn apply_to(&self, bus: &mut ReturnBus) -> Result<(), ProjectReturnControlsError> {
        if bus.id != self.owner.bus() || bus.effects.id != self.owner.effects() {
            return Err(ProjectReturnControlsError::Context);
        }
        bus.metadata.clone_from(&self.values.metadata);
        bus.mix.clone_from(&self.values.mix);
        Ok(())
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
        let (index, bus) = report
            .candidate()?
            .data()
            .returns
            .iter()
            .enumerate()
            .find(|(_, bus)| bus.id == self.owner.bus())
            .ok_or(ReportError::Destination)?;
        if bus.effects.id != self.owner.effects()
            || ProjectReturnControls::capture(bus) != self.values
        {
            return Err(ReportError::Destination);
        }
        report.record_interpreted(
            self.identity,
            ReportAction::Exact {
                destination: ReportDestination::entity(self.owner.bus()),
            },
        )?;
        for transfer in self.transfers {
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse(format!(
                    "/returns/{index}{}",
                    transfer.destination
                ))?,
            };
            let action = match transfer.normalization {
                None => ReportAction::Exact { destination },
                Some(reason) => ReportAction::Normalized {
                    destination,
                    reason,
                    policy: PolicyId::new(
                        if reason == Normalization::SourceType
                            && self.native_zero.iter().any(|(path, field)| {
                                path == &transfer.source && field == &transfer.destination
                            })
                        {
                            "native_zero_canonicalization_v1"
                        } else {
                            "v1_project_return_controls_v1"
                        }
                        .into(),
                    )?,
                    evidence: None,
                },
            };
            transfer.emit(report, action)?;
        }
        for (path, reason) in self.omitted {
            report.omit_interpreted_value(path, reason)?;
        }
        Ok(())
    }
}
pub fn convert_project_return_controls(
    context: ProjectReturnControlsContext<'_>,
) -> Result<ConvertedProjectReturnControls, ProjectReturnControlsError> {
    let source = context.owners.census().source();
    let key = ProjectOwnerKey::ReturnBus(context.source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::ReturnBus(owner)) = context
        .owners
        .resolve(source, context.allocation, context.authority, key)?
    else {
        return Err(ProjectReturnControlsError::Context);
    };
    let ProjectOwnerResolution::Unique(path) = context
        .owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(ProjectReturnControlsError::Context);
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::ReturnBus,
        context.fields,
    )?;
    let mut fields = MixerControlFields::new(record, MixerSourceKind::Return);
    let metadata = fields.metadata()?;
    let mix = fields.mix()?;
    if fields.record.field("solo")?.is_some() {
        fields
            .omitted
            .push((field_path(&fields.record, "solo")?, Omission::SourceIgnored));
    }
    for path in fields.record.unknown_fields() {
        fields.omitted.push((path.clone(), Omission::UnknownField));
    }
    Ok(ConvertedProjectReturnControls {
        source: source.clone(),
        owner: *owner,
        identity: field_path(&fields.record, "id")?,
        values: ProjectReturnControls { metadata, mix },
        transfers: fields.transfers,
        native_zero: fields.native_zero,
        omitted: fields.omitted,
    })
}
