//! Best-effort track metadata, faders and retained instrument identity binding.
//! Sends and automation belong to subsequent project-construction stages.
use super::{
    ProjectOwnerKey, ProjectOwnerKind, ProjectOwnerResolution, ProjectRecordKind,
    ProjectReservationError, ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution,
    ReservedProjectOwner, ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount,
    metadata::{Transfer, field_path},
    mixer_controls::{MixerControlError, MixerControlFields as Fields, MixerSourceKind},
};
use crate::{
    authoring::copy::legacy_modules::library::instruments::mixer::LegacyTrackKey,
    conversion::{
        report::{
            Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceDocument},
    },
};
use serde::Deserialize;
use std::{collections::BTreeMap, sync::Arc};
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{InstrumentInstance, InstrumentTrack, Track, TrackMetadata, TrackPerformanceMix},
    identity::{InstrumentId, TrackId},
};

#[derive(Debug, Clone, PartialEq)]
pub struct ProjectTrackControls {
    pub metadata: TrackMetadata,
    pub mix: TrackPerformanceMix,
    pub instrument: Option<InstrumentId>,
}
impl ProjectTrackControls {
    fn capture(track: &InstrumentTrack) -> Self {
        Self {
            metadata: track.metadata.clone(),
            mix: track.mix.clone(),
            instrument: track.instrument,
        }
    }
}
#[derive(Debug, thiserror::Error)]
pub enum ProjectTrackControlsError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(
        "track or constructed instrument identities differ from their original source reservations"
    )]
    Context,
    #[error("required source track mode is missing or invalid; omit its owning track")]
    InvalidMode,
}
#[derive(Debug)]
pub struct ProjectTrackControlsContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub allocation: &'a AllocationBatch,
    pub authority: &'a AllocationAuthority,
    pub source_id: LegacyTrackKey,
    pub instruments: &'a [InstrumentInstance],
    pub fields: SourceRecordFieldCount,
}
#[derive(Debug)]
#[must_use]
pub struct ConvertedProjectTrackControls {
    source: Arc<SourceDocument>,
    track: TrackId,
    identity: JsonPointer,
    values: ProjectTrackControls,
    retained: BTreeMap<InstrumentId, ReservedInstrumentOwner>,
    transfers: Vec<Transfer>,
    native_zero: Vec<(JsonPointer, String)>,
    omitted: Vec<(JsonPointer, Omission)>,
}
impl ConvertedProjectTrackControls {
    pub const fn track(&self) -> TrackId {
        self.track
    }
    pub const fn values(&self) -> &ProjectTrackControls {
        &self.values
    }
    pub fn apply_to(&self, track: &mut InstrumentTrack) -> Result<(), ProjectTrackControlsError> {
        if track.id != self.track {
            return Err(ProjectTrackControlsError::Context);
        }
        track.metadata.clone_from(&self.values.metadata);
        track.mix.clone_from(&self.values.mix);
        track.instrument = self.values.instrument;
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
        let native = report.candidate()?.data();
        if native.instruments.len() != self.retained.len()
            || native.instruments.iter().any(|instrument| {
                self.retained
                    .get(&instrument.id)
                    .is_none_or(|owner| !matches_owner(instrument, *owner))
            })
        {
            return Err(ReportError::Destination);
        }
        let (index, Track::Instrument(track)) = native
            .tracks
            .iter()
            .enumerate()
            .find(|(_, track)| track.id() == self.track)
            .ok_or(ReportError::Destination)?
        else {
            return Err(ReportError::Destination);
        };
        if ProjectTrackControls::capture(track) != self.values {
            return Err(ReportError::Destination);
        }
        report.record_interpreted(
            self.identity,
            ReportAction::Exact {
                destination: ReportDestination::entity(self.track),
            },
        )?;
        for transfer in self.transfers {
            let destination = ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse(format!(
                    "/tracks/{index}/instrument{}",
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
                            "v1_project_track_controls_v1"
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
pub(super) fn matches_owner(
    instrument: &InstrumentInstance,
    owner: ReservedInstrumentOwner,
) -> bool {
    instrument.id == owner.instrument()
        && instrument.patch.id == owner.patch()
        && instrument.channel.id == owner.channel()
        && instrument.patch.graph.id == owner.graphs().voice()
        && instrument.channel.inserts.id == owner.graphs().effects()
}
pub(super) fn retained_instruments(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    instruments: &[InstrumentInstance],
) -> Result<BTreeMap<InstrumentId, ReservedInstrumentOwner>, ProjectTrackControlsError> {
    let mut reserved = BTreeMap::new();
    let source = owners.census().source();
    for (kind, pool) in owners.census().pools() {
        if kind != ProjectOwnerKind::Instrument {
            continue;
        }
        for entry in pool.entries() {
            let Some(key) = entry.key() else {
                continue;
            };
            if let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) =
                owners.resolve(source, allocation, authority, key)?
            {
                let _previous = reserved.insert(owner.instrument(), *owner);
            }
        }
    }
    let mut retained = BTreeMap::new();
    for instrument in instruments {
        let owner = *reserved
            .get(&instrument.id)
            .ok_or(ProjectTrackControlsError::Context)?;
        if !matches_owner(instrument, owner) || retained.insert(instrument.id, owner).is_some() {
            return Err(ProjectTrackControlsError::Context);
        }
    }
    Ok(retained)
}
#[derive(Deserialize)]
enum SourceTrackMode {
    Polyphonic,
}
/// Interpret controls against actual constructed instruments, preserving shared
/// references. Invalid required mode is a recoverable owning-track omission for
/// the future project producer, never an invented instrument-allocation policy.
pub fn convert_project_track_controls(
    context: ProjectTrackControlsContext<'_>,
) -> Result<ConvertedProjectTrackControls, ProjectTrackControlsError> {
    let source = context.owners.census().source();
    let key = ProjectOwnerKey::Track(context.source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(track)) = context
        .owners
        .resolve(source, context.allocation, context.authority, key)?
    else {
        return Err(ProjectTrackControlsError::Context);
    };
    let ProjectOwnerResolution::Unique(path) = context
        .owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(ProjectTrackControlsError::Context);
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Track,
        context.fields,
    )?;
    let retained = retained_instruments(
        context.owners,
        context.allocation,
        context.authority,
        context.instruments,
    )?;
    if !record
        .field("mode")?
        .is_some_and(|field| serde_json::from_str::<SourceTrackMode>(field.raw()).is_ok())
    {
        return Err(ProjectTrackControlsError::InvalidMode);
    }
    let mut fields = Fields::new(record, MixerSourceKind::Track);
    let metadata = fields.metadata()?;
    let mix = fields.mix()?;
    let instrument = fields.bind_instrument(&context, &retained)?;
    // V1's only TrackMode is represented by the native event-bearing track
    // structure. It never changes instance voice-allocation mode.
    fields.row("mode", "", Some(Normalization::SourceType))?;
    if let Some(field) = fields.record.field("mode")?
        && field.raw().starts_with('{')
    {
        // The checked externally tagged unit form also owns its null payload.
        fields.transfers.push(Transfer {
            origin: super::metadata::TransferOrigin::ProjectProjection,
            source: field.path().member("Polyphonic"),
            destination: String::new(),
            normalization: Some(Normalization::SourceType),
        });
    }
    if fields.record.field("solo")?.is_some() {
        fields
            .omitted
            .push((field_path(&fields.record, "solo")?, Omission::SourceIgnored));
    }
    for path in fields.record.unknown_fields() {
        fields.omitted.push((path.clone(), Omission::UnknownField));
    }
    Ok(ConvertedProjectTrackControls {
        source: source.clone(),
        track: *track,
        identity: field_path(&fields.record, "id")?,
        retained,
        values: ProjectTrackControls {
            metadata,
            mix,
            instrument,
        },
        transfers: fields.transfers,
        native_zero: fields.native_zero,
        omitted: fields.omitted,
    })
}

impl Fields {
    fn bind_instrument(
        &mut self,
        context: &ProjectTrackControlsContext<'_>,
        retained: &BTreeMap<InstrumentId, ReservedInstrumentOwner>,
    ) -> Result<Option<InstrumentId>, ProjectTrackControlsError> {
        let source = context.owners.census().source();
        let instrument_field = self.record.field("instrument")?;
        let missing_instrument = instrument_field.is_none();
        let source_id = match instrument_field.as_ref() {
            None => Some(LegacyInstrumentId::new(0)),
            Some(field) => serde_json::from_str::<LegacyInstrumentId>(field.raw()).ok(),
        };
        let mut instrument = None;
        let mut omission = None;
        if let Some(source_id) = source_id {
            match context.owners.resolve(
                source,
                context.allocation,
                context.authority,
                ProjectOwnerKey::Instrument(source_id),
            )? {
                ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) => {
                    if retained.contains_key(&owner.instrument()) {
                        instrument = Some(owner.instrument());
                    } else {
                        omission = Some(Omission::DependentOmission);
                    }
                }
                ReservedOwnerResolution::Ambiguous(_) | ReservedOwnerResolution::Undeclared => {
                    omission = Some(Omission::InvalidIdentity)
                }
                ReservedOwnerResolution::AbsentPool(_)
                | ReservedOwnerResolution::UnavailablePool(_) => {
                    omission = Some(Omission::DependentOmission)
                }
                _ => return Err(ProjectTrackControlsError::Context),
            }
        } else {
            omission = Some(Omission::InvalidValue);
        }
        if missing_instrument {
            self.row(
                "instrument",
                "/instrument",
                Some(Normalization::SourceDefault),
            )?;
        }
        if instrument.is_none() {
            self.row(
                "instrument",
                "/instrument",
                Some(Normalization::NativeAbsence),
            )?;
        } else if !missing_instrument {
            self.row("instrument", "/instrument", None)?;
        }
        if let Some(reason) = omission {
            self.omitted
                .push((field_path(&self.record, "instrument")?, reason));
        }
        Ok(instrument)
    }
}

impl From<MixerControlError> for ProjectTrackControlsError {
    fn from(error: MixerControlError) -> Self {
        match error {
            MixerControlError::Record(error) => Self::Record(error),
            MixerControlError::Json(error) => Self::Json(error),
        }
    }
}
