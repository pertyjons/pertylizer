//! Immutable plan-bound instrument shares. Each producer owns disjoint physical
//! subranges; aliases carry no mutable quota state and are charged as full views.
mod hot;
use super::{IdentityError, IdentityStorageError, ProducerId, Range, storage};
use crate::{
    logical::LogicalInstrumentIdentity,
    plan::{CompiledPlan, PlanId},
    quantities::PreparedBytes,
};
use std::sync::Arc;

#[derive(Debug, Clone, Copy)]
struct GroupRange {
    instrument: LogicalInstrumentIdentity,
    producer: ProducerId,
    span: Range,
}
#[derive(Debug)]
pub(super) struct GroupPolicy {
    plan: PlanId,
    targets: Vec<Option<LogicalInstrumentIdentity>>,
    grants: Vec<GroupRange>,
}

/// Complete immutable policy view, including its shared allocation body. Every
/// retained source view pays this full fee even when another view aliases it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct IdentityGroupStorageQuote(PreparedBytes);
impl IdentityGroupStorageQuote {
    pub fn for_plan(plan: &CompiledPlan) -> Result<Self, IdentityStorageError> {
        if !plan.has_voice_group_policy() {
            return Ok(Self(PreparedBytes::NONE));
        }
        Self::for_shape(
            crate::compile::storage::PreparationEntries::new(plan.note_targets().len()),
            crate::compile::storage::PreparationEntries::new(plan.voice_group_grants().len()),
        )
    }
    /// Capacity ceilings before allocation; inline source headers are separate.
    pub fn for_shape(
        targets: crate::compile::storage::PreparationEntries,
        grants: crate::compile::storage::PreparationEntries,
    ) -> Result<Self, IdentityStorageError> {
        let arrays = storage::add(
            storage::bytes::<Option<LogicalInstrumentIdentity>>(targets.get())?,
            storage::bytes::<GroupRange>(grants.get())?,
        )?;
        // Arc's independent strong/weak counters, then the complete policy body.
        let body = storage::add(
            storage::bytes::<usize>(2)?,
            storage::bytes::<GroupPolicy>(1)?,
        )?;
        Ok(Self(storage::add(body, arrays)?))
    }
    pub const fn retained_view_backing_bound(self) -> PreparedBytes {
        self.0
    }
}
impl GroupPolicy {
    pub(super) const fn plan_id(&self) -> PlanId {
        self.plan
    }

    pub(super) fn prepare(plan: &CompiledPlan) -> Result<Option<Arc<Self>>, IdentityError> {
        if !plan.has_voice_group_policy() {
            if !plan.voice_group_grants().is_empty() {
                return Err(IdentityError::GroupPolicyLayout);
            }
            return Ok(None);
        }
        let _quote = IdentityGroupStorageQuote::for_plan(plan)?;
        let mut targets = storage::reserve(plan.note_targets().len(), "identity group targets")?;
        for target in plan.note_targets() {
            if target.voice_group.is_none() {
                return Err(IdentityError::GroupPolicyLayout);
            }
            storage::push(&mut targets, target.voice_group, "identity group targets")?;
        }
        let mut grants =
            storage::reserve(plan.voice_group_grants().len(), "identity group grants")?;
        for grant in plan.voice_group_grants() {
            if plan
                .note_producer_ranges()
                .get(usize::from(grant.producer().as_u16()))
                .is_none()
            {
                return Err(IdentityError::GroupPolicyLayout);
            }
            storage::push(
                &mut grants,
                GroupRange {
                    instrument: grant.instrument(),
                    producer: grant.producer(),
                    span: Range {
                        start: 0,
                        len: grant.notes().get(),
                    },
                },
                "identity group grants",
            )?;
        }
        grants.sort_unstable_by_key(|grant| (grant.producer, grant.instrument));
        if grants.windows(2).any(|pair| {
            pair[0].producer == pair[1].producer && pair[0].instrument == pair[1].instrument
        }) {
            return Err(IdentityError::GroupPolicyLayout);
        }
        let mut base = 0u32;
        for (index, range) in plan.note_producer_ranges().iter().enumerate() {
            let producer = ProducerId::new(
                u16::try_from(index).map_err(|_| IdentityError::GroupPolicyLayout)?,
            );
            let end = base
                .checked_add(range.get())
                .filter(|end| *end <= super::INDEX_SPACE)
                .ok_or(IdentityError::GroupPolicyLayout)?;
            let mut cursor = base;
            for grant in grants.iter_mut().filter(|grant| grant.producer == producer) {
                if grant.span.len == 0 {
                    return Err(IdentityError::GroupPolicyLayout);
                }
                grant.span.start = cursor;
                cursor = cursor
                    .checked_add(grant.span.len)
                    .filter(|cursor| *cursor <= end)
                    .ok_or(IdentityError::GroupPolicyLayout)?;
            }
            if cursor != end {
                return Err(IdentityError::GroupPolicyLayout);
            }
            base = end;
        }
        Ok(Some(Arc::new(Self {
            plan: plan.id(),
            targets,
            grants,
        })))
    }
    pub(super) fn retained_backing_bytes(&self) -> Result<PreparedBytes, IdentityStorageError> {
        IdentityGroupStorageQuote::for_shape(
            crate::compile::storage::PreparationEntries::new(self.targets.capacity()),
            crate::compile::storage::PreparationEntries::new(self.grants.capacity()),
        )
        .map(IdentityGroupStorageQuote::retained_view_backing_bound)
    }
}

#[cfg(test)]
pub(super) mod tests;
