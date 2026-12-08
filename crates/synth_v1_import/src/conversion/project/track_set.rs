//! Assemble retained event-bearing tracks before sends and derived automation.
use super::*;
use crate::conversion::{
    report::{Omission, ReportBuilder, ReportError},
    source::{JsonPointer, SourceDocument},
};
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{InstrumentInstance, InstrumentTrack, Track},
    identity::{EntityOrdinal, InstrumentId, PersistentId, TrackId},
};
#[derive(Debug, thiserror::Error)]
pub enum TrackSetError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Controls(#[from] ProjectTrackControlsError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("track census and reservations disagree")]
    Context,
    #[error("reserve pattern-local note owners before preparing project tracks")]
    NotesNotReserved,
}
#[derive(Debug)]
#[must_use]
pub struct PreparedTrackSet {
    pub tracks: Vec<Track>,
    pub trace: TrackSetTrace,
}
#[derive(Debug)]
#[must_use]
pub struct TrackSetTrace {
    source: Arc<SourceDocument>,
    retained: BTreeSet<TrackId>,
    order: Vec<TrackId>,
    source_reserved: BTreeSet<EntityOrdinal>,
    instruments: BTreeMap<InstrumentId, ReservedInstrumentOwner>,
    controls: Vec<ConvertedProjectTrackControls>,
    omitted: Vec<(JsonPointer, Omission)>,
    empty: Option<pool_defaults::EmptyPoolProjection>,
}
impl TrackSetTrace {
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
        if native.instruments.len() != self.instruments.len()
            || native.instruments.iter().any(|instrument| {
                self.instruments
                    .get(&instrument.id)
                    .is_none_or(|owner| !super::track_controls::matches_owner(instrument, *owner))
            })
        {
            return Err(ReportError::Destination);
        }
        let mut retained = BTreeSet::new();
        let mut all = BTreeSet::new();
        for track in &native.tracks {
            if !all.insert(track.id()) {
                return Err(ReportError::Destination);
            }
            match track {
                Track::Instrument(track) => {
                    retained.insert(track.id);
                }
                Track::Automation(track) => {
                    if self.source_reserved.contains(&track.id.ordinal()) {
                        return Err(ReportError::Destination);
                    }
                }
            }
        }
        let order = native.tracks.iter().filter_map(|track| match track {
            Track::Instrument(track) => Some(track.id),
            Track::Automation(_) => None,
        });
        if order.ne(self.order.iter().copied()) || retained != self.retained {
            return Err(ReportError::Destination);
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::Tracks)?;
        }
        for (path, reason) in self.omitted {
            // Each trace entry discarded the entire source track, not merely
            // its execution capability. Retained tracks emit their own fields.
            report.omit_interpreted_value(path, reason)?;
        }
        for controls in self.controls {
            controls.emit_report(report)?;
        }
        Ok(())
    }
}
/// Original root/note reservations and complete instrument construction precede this
/// operation. No source row number can become a native owner identity.
pub fn prepare_project_tracks(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    instruments: &[InstrumentInstance],
    fields: SourceRecordFieldCount,
) -> Result<PreparedTrackSet, TrackSetError> {
    owners.check_allocation(allocation, authority)?;
    if owners.note_owners().is_none() {
        return Err(TrackSetError::NotesNotReserved);
    }
    let retained_instruments =
        super::track_controls::retained_instruments(owners, allocation, authority, instruments)?;
    let source = owners.census().source();
    let pool = owners
        .census()
        .pools()
        .find_map(|(kind, pool)| (kind == ProjectOwnerKind::Track).then_some(pool))
        .ok_or(TrackSetError::Context)?;
    let empty = pool_defaults::empty_pool_projection(source, pool, fields)?;
    let mut tracks = Vec::new();
    let mut controls = Vec::new();
    let mut omitted = Vec::new();
    let source_reserved = owners.reserved_ordinals(allocation, authority)?;
    for entry in pool.entries() {
        if entry.disposition() != ProjectOwnerDisposition::Unique {
            omitted.push((
                entry.path().clone(),
                if entry.disposition() == ProjectOwnerDisposition::InvalidOwner {
                    Omission::InvalidTopology
                } else {
                    Omission::InvalidIdentity
                },
            ));
            continue;
        }
        let Some(ProjectOwnerKey::Track(source_id)) = entry.key() else {
            return Err(TrackSetError::Context);
        };
        let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Track(_)) = owners.resolve(
            source,
            allocation,
            authority,
            ProjectOwnerKey::Track(source_id),
        )?
        else {
            return Err(TrackSetError::Context);
        };
        let converted = match convert_project_track_controls(ProjectTrackControlsContext {
            owners,
            allocation,
            authority,
            source_id,
            instruments,
            fields,
        }) {
            Ok(converted) => converted,
            Err(ProjectTrackControlsError::InvalidMode) => {
                omitted.push((entry.path().clone(), Omission::InvalidTopology));
                continue;
            }
            Err(error) => return Err(error.into()),
        };
        let value = converted.values();
        tracks.push(Track::Instrument(InstrumentTrack {
            id: converted.track(),
            metadata: value.metadata.clone(),
            instrument: value.instrument,
            mix: value.mix.clone(),
            sends: Vec::new(),
            automation: Vec::new(),
        }));
        controls.push(converted);
    }
    Ok(PreparedTrackSet {
        trace: TrackSetTrace {
            source: source.clone(),
            order: tracks.iter().map(Track::id).collect(),
            retained: tracks.iter().map(Track::id).collect(),
            source_reserved,
            instruments: retained_instruments,
            controls,
            omitted,
            empty,
        },
        tracks,
    })
}
