//! Sidechain references bind only to the supplied constructed instrument set.
use super::{
    ProjectOwnerKey, ProjectOwnerKind, ProjectOwnerResolution, ProjectRecordKind,
    ProjectReservationError, ProjectSourceRecord, ReservedInstrumentOwner, ReservedOwnerResolution,
    ReservedProjectOwner, ReservedProjectOwners, SourceRecordError, SourceRecordFieldCount,
    metadata::{self, field_path},
};
use crate::{
    authoring::{AllocationAuthority, AllocationBatch},
    conversion::{
        report::{
            CapabilityId, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
            ReportDestination, ReportError, ReportOwner, SnapshotFieldPath,
        },
        source::{JsonPointer, SourceDocument},
    },
    document::{AudioTap, AudioTapOwner, InstrumentInstance, TapPosition},
    identity::InstrumentId,
};
use std::{collections::BTreeMap, sync::Arc};
use synth_core::InstrumentId as LegacyInstrumentId;

#[derive(Debug, thiserror::Error)]
pub enum SidechainError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error("constructed instruments do not match unique source reservations")]
    Context,
}

fn matches_owner(instrument: &InstrumentInstance, owner: ReservedInstrumentOwner) -> bool {
    instrument.id == owner.instrument()
        && instrument.patch.id == owner.patch()
        && instrument.channel.id == owner.channel()
        && instrument.patch.graph.id == owner.graphs().voice()
        && instrument.channel.inserts.id == owner.graphs().effects()
}

#[derive(Debug)]
#[must_use]
pub struct ConvertedSidechain {
    source: Arc<SourceDocument>,
    path: JsonPointer,
    origin: metadata::TransferOrigin,
    owner: ReservedInstrumentOwner,
    retained: BTreeMap<InstrumentId, ReservedInstrumentOwner>,
    tap: Option<AudioTap>,
    normalization: Option<Normalization>,
    omission: Option<Omission>,
    source_cycle_rejected: bool,
    duplicate_source_ids: bool,
}
impl ConvertedSidechain {
    /// Decision of V1's saved control snapshot, not its duplicate-ID audio state.
    pub const fn saved_control_cycle_rejected(&self) -> bool {
        self.source_cycle_rejected
    }
    pub const fn tap(&self) -> Option<AudioTap> {
        self.tap
    }
    pub fn apply_to(&self, instrument: &mut InstrumentInstance) -> Result<(), SidechainError> {
        if !matches_owner(instrument, self.owner) {
            return Err(SidechainError::Context);
        }
        instrument.performance.sidechain = self.tap;
        Ok(())
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        // An omission cannot remain justified if a later stage adds its target.
        // Check the complete retained identity relation, including all owner roles.
        let instruments = &report.candidate()?.data().instruments;
        if instruments.len() != self.retained.len()
            || instruments.iter().any(|instrument| {
                self.retained
                    .get(&instrument.id)
                    .is_none_or(|owner| !matches_owner(instrument, *owner))
            })
        {
            return Err(ReportError::Destination);
        }
        let (index, instrument) = instruments
            .iter()
            .enumerate()
            .find(|(_, instrument)| instrument.id == self.owner.instrument())
            .ok_or(ReportError::Destination)?;
        if instrument.performance.sidechain != self.tap {
            return Err(ReportError::Destination);
        }
        let destination = ReportDestination::SnapshotField {
            field: SnapshotFieldPath::parse(format!("/instruments/{index}/performance/sidechain"))?,
        };
        let action = match self.normalization {
            None => ReportAction::Exact { destination },
            Some(reason) => ReportAction::Normalized {
                destination,
                reason,
                policy: PolicyId::new("v1_sidechain_channel_binding_v1".to_owned())?,
                evidence: None,
            },
        };
        self.origin.emit(&self.path, report, action)?;
        if let Some(reason) = self.omission {
            report.omit_interpreted_value(self.path.clone(), reason)?;
        }
        if self.tap.is_some() {
            report.record(
                self.path.clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.owner.instrument()),
                    capability: CapabilityId::new(
                        if self.duplicate_source_ids {
                            "v1_sidechain_duplicate_source_installation_unqualified"
                        } else if self.source_cycle_rejected {
                            "v1_sidechain_cycle_rejected"
                        } else {
                            "v1_sidechain_previous_callback_timing"
                        }
                        .to_owned(),
                    )?,
                },
            )?;
        }
        Ok(())
    }
}

/// The supplied slice is the complete constructed instrument set, prior to
/// sidechain installation. Reservations alone cannot establish retention. Final
/// report emission rechecks this set against the immutable validated candidate.
/// Self references and cycles retain authoring intent with an execution diagnostic;
/// this operation does not install a runtime routing plan.
pub fn convert_instrument_sidechain(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    source_id: LegacyInstrumentId,
    instruments: &[InstrumentInstance],
    fields: SourceRecordFieldCount,
) -> Result<ConvertedSidechain, SidechainError> {
    let source = owners.census().source();
    let SourceContext {
        reserved,
        source_cycle_rejected,
        duplicate_source_ids,
    } = source_context(owners, allocation, authority, source_id, fields)?;
    let mut retained = BTreeMap::new();
    for instrument in instruments {
        let owner = *reserved
            .get(&instrument.id)
            .ok_or(SidechainError::Context)?;
        if !matches_owner(instrument, owner) || retained.insert(instrument.id, owner).is_some() {
            return Err(SidechainError::Context);
        }
    }
    let key = ProjectOwnerKey::Instrument(source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) =
        owners.resolve(source, allocation, authority, key)?
    else {
        return Err(SidechainError::Context);
    };
    if !retained.contains_key(&owner.instrument()) {
        return Err(SidechainError::Context);
    }
    let ProjectOwnerResolution::Unique(path) = owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(SidechainError::Context);
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        fields,
    )?;
    let field = record.field("sidechain_source_id")?;
    let mut result = ConvertedSidechain {
        source: source.clone(),
        path: field_path(&record, "sidechain_source_id")?,
        origin: metadata::TransferOrigin::field(&record, "sidechain_source_id")?,
        owner: *owner,
        retained,
        tap: None,
        normalization: None,
        omission: None,
        source_cycle_rejected,
        duplicate_source_ids,
    };
    let Some(field) = field else {
        result.normalization = Some(Normalization::SourceDefault);
        return Ok(result);
    };
    let target = match serde_json::from_str::<Option<u64>>(field.raw()) {
        Ok(None) => return Ok(result),
        Ok(Some(target)) => LegacyInstrumentId::new(target),
        Err(_) => {
            result.normalization = Some(Normalization::NativeAbsence);
            result.omission = Some(Omission::InvalidValue);
            return Ok(result);
        }
    };
    match owners.resolve(
        source,
        allocation,
        authority,
        ProjectOwnerKey::Instrument(target),
    )? {
        ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(target))
            if result.retained.contains_key(&target.instrument()) =>
        {
            result.tap = Some(AudioTap {
                owner: AudioTapOwner::Channel(target.channel()),
                position: TapPosition::PreFader,
            });
            result.normalization = Some(Normalization::SourceType);
        }
        ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(_)) => {
            result.omission = Some(Omission::DependentOmission);
        }
        ReservedOwnerResolution::Ambiguous(_) | ReservedOwnerResolution::Undeclared => {
            result.omission = Some(Omission::InvalidIdentity);
        }
        ReservedOwnerResolution::AbsentPool(_) | ReservedOwnerResolution::UnavailablePool(_) => {
            result.omission = Some(Omission::DependentOmission);
        }
        ReservedOwnerResolution::Reserved(_) => return Err(SidechainError::Context),
    }
    if result.tap.is_none() {
        result.normalization = Some(Normalization::NativeAbsence);
    }
    Ok(result)
}

// Bounded walk of V1's saved control-snapshot guard. Future source
// owners may be referenced before declaration, but supply no outgoing edge yet.
fn closes_cycle(
    accepted: &BTreeMap<ProjectOwnerKey, Option<LegacyInstrumentId>>,
    mut current: Option<LegacyInstrumentId>,
    needle: LegacyInstrumentId,
) -> bool {
    for _ in 0..=accepted.len() {
        let Some(id) = current else {
            return false;
        };
        if id == needle {
            return true;
        }
        current = accepted
            .get(&ProjectOwnerKey::Instrument(id))
            .copied()
            .flatten();
    }
    false
}

struct SourceContext {
    reserved: BTreeMap<InstrumentId, ReservedInstrumentOwner>,
    source_cycle_rejected: bool,
    duplicate_source_ids: bool,
}
fn source_context(
    owners: &ReservedProjectOwners,
    allocation: &AllocationBatch,
    authority: &AllocationAuthority,
    source_id: LegacyInstrumentId,
    fields: SourceRecordFieldCount,
) -> Result<SourceContext, SidechainError> {
    let source = owners.census().source();
    let mut reserved = BTreeMap::new();
    let mut accepted = BTreeMap::new();
    let mut source_cycle_rejected = false;
    let mut duplicate_source_ids = false;
    for (kind, pool) in owners.census().pools() {
        if kind != ProjectOwnerKind::Instrument {
            continue;
        }
        for entry in pool.entries() {
            let Some(key @ ProjectOwnerKey::Instrument(id)) = entry.key() else {
                continue;
            };
            match owners.resolve(source, allocation, authority, key)? {
                ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) => {
                    reserved.insert(owner.instrument(), *owner);
                }
                ReservedOwnerResolution::Ambiguous(_) => duplicate_source_ids = true,
                _ => return Err(SidechainError::Context),
            }
            // Replay the command guard in original source declaration order,
            // before native retention filtering. A later omitted owner must
            // not erase the source chain used to classify a closing edge.
            let record = ProjectSourceRecord::capture(
                source.clone(),
                entry.path().clone(),
                ProjectRecordKind::Instrument,
                fields,
            )?;
            let target = record
                .field("sidechain_source_id")?
                .and_then(|field| {
                    serde_json::from_str::<Option<u64>>(field.raw())
                        .ok()
                        .flatten()
                })
                .map(LegacyInstrumentId::new);
            // The control snapshot's AddInstrument publication replaces the
            // previous outgoing edge. This saved-state replay does not mint a
            // native owner for a colliding ID or choose a native winner.
            accepted.insert(key, None);
            let rejected = closes_cycle(&accepted, target, id);
            if id == source_id {
                source_cycle_rejected = rejected;
            }
            accepted.insert(key, if rejected { None } else { target });
        }
    }
    Ok(SourceContext {
        reserved,
        source_cycle_rejected,
        duplicate_source_ids,
    })
}
