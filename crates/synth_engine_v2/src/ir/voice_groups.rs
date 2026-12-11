//! Cold instrument policies and disjoint producer grants. Public execution admits
//! an exclusive compiled source; other source populations remain unavailable.
use super::{ExecutionScope, GraphIr, IrObject, IrStorageEntries, IrStorageError, storage};
use crate::{
    identity::ProducerId,
    logical::LogicalInstrumentIdentity,
    quantities::{HeldNoteCount, PreparedBytes, VoiceCount},
};

/// A positive authored instrument limit, independent of physical replica width.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct VoiceGroup {
    instrument: LogicalInstrumentIdentity,
    maximum: VoiceCount,
}
impl VoiceGroup {
    pub fn new(
        instrument: LogicalInstrumentIdentity,
        maximum: VoiceCount,
    ) -> Result<Self, VoiceGroupError> {
        if maximum.get() == 0 {
            return Err(VoiceGroupError::ZeroMaximum { instrument });
        }
        Ok(Self {
            instrument,
            maximum,
        })
    }
    pub const fn instrument(self) -> LogicalInstrumentIdentity {
        self.instrument
    }
    pub const fn maximum(self) -> VoiceCount {
        self.maximum
    }
}

/// A source's positive, non-borrowable share of one instrument's note capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct VoiceGroupGrant {
    instrument: LogicalInstrumentIdentity,
    producer: ProducerId,
    notes: HeldNoteCount,
    stealing: super::StealingPolicy,
}
impl VoiceGroupGrant {
    pub fn new(
        instrument: LogicalInstrumentIdentity,
        producer: ProducerId,
        notes: HeldNoteCount,
    ) -> Result<Self, VoiceGroupError> {
        if notes.get() == 0 {
            return Err(VoiceGroupError::ZeroGrant {
                instrument,
                producer,
            });
        }
        Ok(Self {
            instrument,
            producer,
            notes,
            stealing: super::StealingPolicy::None,
        })
    }
    pub const fn instrument(self) -> LogicalInstrumentIdentity {
        self.instrument
    }
    #[must_use = "use the group with the selected stealing policy"]
    pub const fn with_stealing(mut self, policy: super::StealingPolicy) -> Self {
        self.stealing = policy;
        self
    }
    pub const fn stealing(self) -> super::StealingPolicy {
        self.stealing
    }
    pub const fn producer(self) -> ProducerId {
        self.producer
    }
    pub const fn notes(self) -> HeldNoteCount {
        self.notes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum VoiceGroupError {
    #[error("instrument {instrument:?} must declare a positive voice maximum")]
    ZeroMaximum {
        instrument: LogicalInstrumentIdentity,
    },
    #[error("instrument {instrument:?}, {producer} must declare a positive grant")]
    ZeroGrant {
        instrument: LogicalInstrumentIdentity,
        producer: ProducerId,
    },
    #[error("instrument {instrument:?} declares more than one voice group")]
    DuplicateGroup {
        instrument: LogicalInstrumentIdentity,
    },
    #[error("instrument {instrument:?} has no matching voice execution scope")]
    ForeignGroup {
        instrument: LogicalInstrumentIdentity,
    },
    #[error("{node} has no matching named instrument voice group")]
    MissingGroup { node: super::NodeId },
    #[error("instrument {instrument:?}, {producer} has more than one grant")]
    DuplicateGrant {
        instrument: LogicalInstrumentIdentity,
        producer: ProducerId,
    },
    #[error("instrument {instrument:?}, {producer} has no declared group or producer")]
    ForeignGrant {
        instrument: LogicalInstrumentIdentity,
        producer: ProducerId,
    },
    #[error("instrument {instrument:?} producer grants exceed its authored maximum")]
    GroupCapacity {
        instrument: LogicalInstrumentIdentity,
    },
    #[error("{producer} identity capacity differs from the sum of its instrument grants")]
    ProducerCapacity { producer: ProducerId },
    #[error("voice group producer index exceeds the producer address space")]
    ProducerIndexOverflow,
    #[error("declared voices_per_instrument {declared} differs from largest group {maximum}")]
    MaximumMismatch {
        declared: VoiceCount,
        maximum: VoiceCount,
    },
    #[error("grouped plan stealing reservation differs from the grant policies")]
    Stealing,
}

/// Both flat declaration arrays, excluding inline owner headers and allocator overhead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct VoiceGroupStorageQuote(PreparedBytes);
impl VoiceGroupStorageQuote {
    /// Price capacity ceilings before allocating the caller-owned declaration arrays.
    /// The enclosing IR owner prices headers separately; this quote neither reserves
    /// a ledger grant nor certifies an existing Vec with larger capacity.
    pub fn for_shape(
        groups: IrStorageEntries,
        grants: IrStorageEntries,
    ) -> Result<Self, IrStorageError> {
        Ok(Self(storage::add(
            storage::bytes::<VoiceGroup>(groups.get())?,
            storage::bytes::<VoiceGroupGrant>(grants.get())?,
        )?))
    }
    pub const fn backing_bound(self) -> PreparedBytes {
        self.0
    }
}

/// No scratch, allocation, identity issuance or source mutation.
pub(crate) fn validate(ir: &GraphIr) -> Result<(), VoiceGroupError> {
    let declarations = ir.declarations();
    let groups = &declarations.voice_groups;
    let grants = &declarations.voice_group_grants;
    if groups.is_empty() && grants.is_empty() {
        for node in ir.nodes() {
            if matches!(node.scope(), ExecutionScope::InstrumentVoice(_))
                && matches!(
                    node.kind(),
                    super::IrNodeKind::Lfo {
                        restart_on_assignment: true,
                        ..
                    }
                )
            {
                return Err(VoiceGroupError::MissingGroup { node: node.id() });
            }
        }
        return Ok(());
    }
    for (index, group) in groups.iter().enumerate() {
        if groups[..index]
            .iter()
            .any(|old| old.instrument == group.instrument)
        {
            return Err(VoiceGroupError::DuplicateGroup {
                instrument: group.instrument,
            });
        }
        if !ir
            .nodes()
            .iter()
            .any(|node| node.scope() == ExecutionScope::InstrumentVoice(group.instrument))
        {
            return Err(VoiceGroupError::ForeignGroup {
                instrument: group.instrument,
            });
        }
    }
    for node in ir.nodes() {
        let grouped = match node.scope() {
            ExecutionScope::InstrumentVoice(instrument) => {
                groups.iter().any(|group| group.instrument == instrument)
            }
            ExecutionScope::Voice => false,
            _ => !ir
                .descriptor(node.kind())
                .is_some_and(|descriptor| descriptor.note_control.is_some()),
        };
        if !grouped {
            return Err(VoiceGroupError::MissingGroup { node: node.id() });
        }
    }
    let maximum = groups
        .iter()
        .map(|group| group.maximum)
        .max()
        .unwrap_or(VoiceCount::NONE);
    if maximum != declarations.voices_per_instrument {
        return Err(VoiceGroupError::MaximumMismatch {
            declared: declarations.voices_per_instrument,
            maximum,
        });
    }
    for (index, grant) in grants.iter().enumerate() {
        if !groups
            .iter()
            .any(|group| group.instrument == grant.instrument)
            || declarations
                .note_producers
                .get(usize::from(grant.producer.as_u16()))
                .is_none()
        {
            return Err(VoiceGroupError::ForeignGrant {
                instrument: grant.instrument,
                producer: grant.producer,
            });
        }
        if grants[..index]
            .iter()
            .any(|old| old.instrument == grant.instrument && old.producer == grant.producer)
        {
            return Err(VoiceGroupError::DuplicateGrant {
                instrument: grant.instrument,
                producer: grant.producer,
            });
        }
    }
    for group in groups {
        let mut remaining = group.maximum.get();
        for grant in grants
            .iter()
            .filter(|grant| grant.instrument == group.instrument)
        {
            remaining =
                remaining
                    .checked_sub(grant.notes.get())
                    .ok_or(VoiceGroupError::GroupCapacity {
                        instrument: group.instrument,
                    })?;
        }
    }
    for (index, producer) in declarations.note_producers.iter().enumerate() {
        let producer_id = ProducerId::new(
            u16::try_from(index).map_err(|_| VoiceGroupError::ProducerIndexOverflow)?,
        );
        let mut remaining = producer.simultaneous_notes.get();
        for grant in grants.iter().filter(|grant| grant.producer == producer_id) {
            remaining = remaining.checked_sub(grant.notes.get()).ok_or(
                VoiceGroupError::ProducerCapacity {
                    producer: producer_id,
                },
            )?;
        }
        if remaining != 0 {
            return Err(VoiceGroupError::ProducerCapacity {
                producer: producer_id,
            });
        }
    }
    if declarations.stealing.fade() != grants.iter().filter_map(|g| g.stealing.fade()).max() {
        return Err(VoiceGroupError::Stealing);
    }
    Ok(())
}

#[cfg(test)]
mod tests;

/// Select a real offending group before summarizing valid groups by their maximum.
/// Identity order makes refusal independent of input declaration order.
pub(crate) fn report(
    ir: &GraphIr,
    minimum: VoiceCount,
    maximum: VoiceCount,
) -> (VoiceCount, IrObject) {
    let groups = &ir.declarations().voice_groups;
    let offender = groups
        .iter()
        .filter(|group| group.maximum < minimum || group.maximum > maximum)
        .min_by_key(|group| group.instrument);
    let selected = offender.or_else(|| {
        groups
            .iter()
            .min_by_key(|group| (std::cmp::Reverse(group.maximum), group.instrument))
    });
    selected.map_or(
        (ir.declarations().voices_per_instrument, IrObject::Plan),
        |group| (group.maximum, IrObject::Instrument(group.instrument)),
    )
}
