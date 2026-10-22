//! Whole-batch projected note edges, on the ordinary exact compiled lifecycle.
//! This note-only builder does not qualify native source context or voice intent.

use std::collections::BTreeMap;

use thiserror::Error;

use super::{
    AdmittedExactCompiledStream, ExactCompiledPayload, ExactCompiledStreamError, ExactNoteIssuer,
    ExactNoteReference, ExactPlanEvent, ExactReferenceError,
};
use crate::{
    plan::{CompiledPlan, NoteSlot, PlanId},
    quantities::{KeyIdentity, NoteVelocity, SampleRate},
    tempo::{
        MusicalTick,
        projection::{
            IntervalProjectionDisposition, PreparedIntervalProjection, ProjectionInputIndex,
            ProjectionWork,
        },
    },
    time::PlanPosition,
};

#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct ExactNoteTarget {
    slot: NoteSlot,
    key: KeyIdentity,
    velocity: NoteVelocity,
}
impl ExactNoteTarget {
    pub const fn new(slot: NoteSlot, key: KeyIdentity, velocity: NoteVelocity) -> Self {
        Self {
            slot,
            key,
            velocity,
        }
    }
    pub const fn slot(self) -> NoteSlot {
        self.slot
    }
    pub const fn key(self) -> KeyIdentity {
        self.key
    }
    pub const fn velocity(self) -> NoteVelocity {
        self.velocity
    }
}

/// Read the identity from the source itself, never from a second copied header.
/// Keys must be stable, with lawful full-identity ordering during preparation.
/// Methods run off-thread; target() is snapshotted once per input.
pub trait ProjectedNoteIntent {
    type LogicalKey: Ord + ?Sized;
    fn logical_key(&self) -> &Self::LogicalKey;
    fn target(&self) -> Option<ExactNoteTarget>;
}

/// Finite list capacity, distinct from a per-quantum event share.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ExactNoteEventCount(usize);
impl ExactNoteEventCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Bookkeeping includes recorded projection work. It is not a total compiler
/// CPU/latency budget or the existing admission walk's cost.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct ExactNoteBuildLimits {
    pub events: ExactNoteEventCount,
    pub work: ProjectionWork,
}

/// Retains the same map and source payloads alongside the admitted exact stream.
/// The stream is finite; seek/loop/mixed support remains the exact API's scope.
#[derive(Debug)]
#[must_use]
pub struct AdmittedProjectedNotes<T> {
    projection: PreparedIntervalProjection<T>,
    references: Vec<Option<ExactNoteReference>>,
    event_inputs: Vec<ProjectionInputIndex>,
    stream: AdmittedExactCompiledStream,
    work: ProjectionWork,
}
impl<T> AdmittedProjectedNotes<T> {
    pub const fn projection(&self) -> &PreparedIntervalProjection<T> {
        &self.projection
    }
    /// Aligned with projection dispositions; non-emitting inputs have None.
    pub fn references(&self) -> &[Option<ExactNoteReference>] {
        &self.references
    }
    /// Aligned with the sorted admitted event list, for source diagnostics.
    pub fn event_inputs(&self) -> &[ProjectionInputIndex] {
        &self.event_inputs
    }
    pub const fn stream(&self) -> &AdmittedExactCompiledStream {
        &self.stream
    }
    pub const fn work(&self) -> ProjectionWork {
        self.work
    }
}

#[derive(Debug, Error)]
#[error("exact note admission failed: {cause}")]
pub struct ExactNoteAdmissionFailure {
    #[source]
    cause: ExactCompiledStreamError,
    event_inputs: Vec<ProjectionInputIndex>,
}
impl ExactNoteAdmissionFailure {
    pub const fn cause(&self) -> &ExactCompiledStreamError {
        &self.cause
    }
    pub fn event_inputs(&self) -> &[ProjectionInputIndex] {
        &self.event_inputs
    }
}

#[derive(Debug, Error)]
pub enum ExactNoteBuildError {
    #[error("projection rate {projected:?} differs from plan rate {planned:?}")]
    SampleRate {
        projected: SampleRate,
        planned: SampleRate,
    },
    #[error("logical key at input {duplicate:?} repeats input {first:?}")]
    Duplicate {
        first: ProjectionInputIndex,
        duplicate: ProjectionInputIndex,
    },
    #[error("positive frame input {input:?} has no note target")]
    MissingTarget { input: ProjectionInputIndex },
    #[error("input {input:?} targets {actual}, expected {expected}")]
    ForeignTarget {
        input: ProjectionInputIndex,
        expected: PlanId,
        actual: PlanId,
    },
    #[error("exact note event count overflows")]
    EventCountOverflow,
    #[error("exact notes need {required:?} events, capacity is {capacity:?}")]
    Events {
        required: ExactNoteEventCount,
        capacity: ExactNoteEventCount,
    },
    #[error("exact note preparation exceeds work capacity {capacity:?}")]
    Work { capacity: ProjectionWork },
    #[error("exact note reference allocation failed: {0}")]
    Reference(#[from] ExactReferenceError),
    #[error(transparent)]
    Admission(#[from] Box<ExactNoteAdmissionFailure>),
    #[error("inconsistent prepared note input {input:?}")]
    InconsistentInput { input: ProjectionInputIndex },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum EdgeKind {
    Release,
    Start,
}
struct Edge {
    position: PlanPosition,
    tick: MusicalTick,
    kind: EdgeKind,
    input: ProjectionInputIndex,
}

fn intent<T>(disposition: &IntervalProjectionDisposition<T>) -> &T {
    match disposition {
        IntervalProjectionDisposition::Interval(note) => note.payload(),
        IntervalProjectionDisposition::Collapsed(note) => note.payload(),
        IntervalProjectionDisposition::Omitted(note) => note,
    }
}

/// Admit one note-only compiled producer. Equal-kind frame ties use musical
/// time, then the caller's explicit (and potentially audible) input tie order.
/// Release-first can remove sub-frame overlap; no Phase 9 ordering is changed.
pub fn admit_projected_notes<T: ProjectedNoteIntent>(
    plan: &CompiledPlan,
    projection: PreparedIntervalProjection<T>,
    limits: ExactNoteBuildLimits,
) -> Result<AdmittedProjectedNotes<T>, ExactNoteBuildError> {
    if projection.sample_rate().as_f32().to_bits() != plan.sample_rate().as_f32().to_bits() {
        return Err(ExactNoteBuildError::SampleRate {
            projected: projection.sample_rate(),
            planned: plan.sample_rate(),
        });
    }
    let dispositions = projection.dispositions();
    let positive = dispositions
        .iter()
        .filter(|d| matches!(d, IntervalProjectionDisposition::Interval(_)))
        .count();
    let count = positive
        .checked_mul(2)
        .ok_or(ExactNoteBuildError::EventCountOverflow)?;
    if count > limits.events.get() {
        return Err(ExactNoteBuildError::Events {
            required: ExactNoteEventCount::new(count),
            capacity: limits.events,
        });
    }
    let work = dispositions
        .len()
        .checked_mul(2)
        .and_then(|n| n.checked_add(positive))
        .and_then(|n| count.checked_mul(2).and_then(|edges| n.checked_add(edges)))
        .and_then(|n| n.checked_add(projection.work().get()))
        .filter(|n| *n <= limits.work.get())
        .map(ProjectionWork::new)
        .ok_or(ExactNoteBuildError::Work {
            capacity: limits.work,
        })?;
    let mut targets = Vec::with_capacity(dispositions.len());
    {
        let mut keys = BTreeMap::new();
        for (index, disposition) in dispositions.iter().enumerate() {
            let input = ProjectionInputIndex::new(index);
            let source = intent(disposition);
            if let Some(first) = keys.insert(source.logical_key(), input) {
                return Err(ExactNoteBuildError::Duplicate {
                    first,
                    duplicate: input,
                });
            }
            let target = source.target();
            if let Some(target) = target {
                if target.slot.plan() != plan.id() {
                    return Err(ExactNoteBuildError::ForeignTarget {
                        input,
                        expected: plan.id(),
                        actual: target.slot.plan(),
                    });
                }
            } else if matches!(disposition, IntervalProjectionDisposition::Interval(_)) {
                return Err(ExactNoteBuildError::MissingTarget { input });
            }
            targets.push(target);
        }
    }
    let mut edges = Vec::with_capacity(count);
    let mut references = Vec::with_capacity(dispositions.len());
    let mut issuer = ExactNoteIssuer::new()?;
    for (index, disposition) in dispositions.iter().enumerate() {
        if let IntervalProjectionDisposition::Interval(note) = disposition {
            let input = ProjectionInputIndex::new(index);
            references.push(Some(issuer.issue()?));
            edges.push(Edge {
                position: note.start(),
                tick: note.musical_interval().start(),
                kind: EdgeKind::Start,
                input,
            });
            edges.push(Edge {
                position: note.end(),
                tick: note.musical_interval().end(),
                kind: EdgeKind::Release,
                input,
            });
        } else {
            references.push(None);
        }
    }
    // The input position makes this a total key; stability of the sort is not
    // an implicit policy. References never participate in ordering or seeds.
    edges.sort_unstable_by_key(|edge| (edge.position, edge.kind, edge.tick, edge.input.get()));
    let mut events = Vec::with_capacity(count);
    let mut event_inputs = Vec::with_capacity(count);
    for edge in edges {
        let missing = || ExactNoteBuildError::InconsistentInput { input: edge.input };
        let target = targets
            .get(edge.input.get())
            .copied()
            .flatten()
            .ok_or_else(missing)?;
        let note = references
            .get(edge.input.get())
            .copied()
            .flatten()
            .ok_or_else(missing)?;
        let payload = match edge.kind {
            EdgeKind::Start => ExactCompiledPayload::NoteOn {
                slot: target.slot,
                key: target.key,
                velocity: target.velocity,
                note,
            },
            EdgeKind::Release => ExactCompiledPayload::NoteOff {
                slot: target.slot,
                key: target.key,
                note,
            },
        };
        events.push(ExactPlanEvent::new(edge.position, payload));
        event_inputs.push(edge.input);
    }
    let stream = match AdmittedExactCompiledStream::admit(plan, &issuer, &events) {
        Ok(stream) => stream,
        Err(cause) => {
            return Err(Box::new(ExactNoteAdmissionFailure {
                cause,
                event_inputs,
            })
            .into());
        }
    };
    Ok(AdmittedProjectedNotes {
        projection,
        references,
        event_inputs,
        stream,
        work,
    })
}
