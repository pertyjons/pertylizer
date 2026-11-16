//! Read-only selectors used before any live identity mutation. No allocation,
//! refcount operation, source mutation or cross-producer mutable quota state.
use super::{GroupPolicy, IdentityError, ProducerId, Range};
use crate::{plan::NoteSlot, quantities::HeldNoteCount};
impl GroupPolicy {
    pub(in crate::identity) fn range(
        &self,
        producer: ProducerId,
        note: NoteSlot,
    ) -> Result<Range, IdentityError> {
        let group = self
            .targets
            .get(note.index())
            .copied()
            .flatten()
            .filter(|_| note.plan() == self.plan)
            .ok_or(IdentityError::GroupTarget { note })?;
        self.grants
            .iter()
            .find(|grant| grant.producer == producer && grant.instrument == group)
            .map(|grant| grant.span)
            .ok_or(IdentityError::GroupNotGranted {
                producer,
                instrument: group,
            })
    }
    pub(in crate::identity) fn exhausted(
        &self,
        producer: ProducerId,
        note: NoteSlot,
        retired: u32,
    ) -> IdentityError {
        let Some(instrument) = self.targets.get(note.index()).copied().flatten() else {
            return IdentityError::GroupTarget { note };
        };
        match self.range(producer, note) {
            Ok(_) if retired > 0 => IdentityError::GroupRangeEroded {
                producer,
                instrument,
            },
            Ok(range) => IdentityError::GroupCapacity {
                producer,
                instrument,
                admitted: HeldNoteCount::measured(range.len),
            },
            Err(error) => error,
        }
    }
}
