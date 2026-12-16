//! Whole-batch projected note edges, on the ordinary exact compiled lifecycle.
//! This note-only builder does not qualify native source context or voice intent.

use thiserror::Error;

use super::{
    AdmittedExactCompiledStream, ExactCompiledPayload, ExactCompiledStreamError, ExactNoteIssuer,
    ExactNoteReference, ExactPlanEvent, ExactReferenceError,
};
use crate::{
    plan::{CompiledPlan, NoteSlot, PlanId},
    quantities::{MidiNote, SampleRate, Velocity},
    tempo::{
        MusicalTick,
        projection::{
            IntervalProjectionDisposition, PreparedIntervalProjection, ProjectionInputIndex,
            ProjectionWork,
        },
    },
    time::PlanPosition,
};

/// How this producer articulates overlapping intervals on one note target.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Articulation {
    Polyphonic,
    Mono,
    Legato,
    Unison,
}

#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct ExactNoteTarget {
    slot: NoteSlot,
    key: MidiNote,
    velocity: Velocity,
    articulation: Articulation,
}
impl ExactNoteTarget {
    pub const fn new(slot: NoteSlot, key: MidiNote, velocity: Velocity) -> Self {
        Self {
            slot,
            key,
            velocity,
            articulation: Articulation::Polyphonic,
        }
    }
    pub const fn slot(self) -> NoteSlot {
        self.slot
    }
    pub const fn key(self) -> MidiNote {
        self.key
    }
    pub const fn velocity(self) -> Velocity {
        self.velocity
    }
}

#[path = "notes_storage.rs"]
mod storage;
use crate::schedule::{ScheduleStorageError, storage as arrays};
pub use storage::ProjectedNoteStorageQuote;

/// Read the identity from the source itself, never from a second copied header.
/// Keys must be stable, with lawful full-identity ordering during preparation.
/// Methods run off-thread; target() is snapshotted once per input.
/// Ordering traversal/count is private. Targets must not derive identity from it.
/// Callback/comparator allocation and side effects are the caller's responsibility.
pub trait ProjectedNoteIntent {
    /// Include capacity for held-note fallback in the pre-projection quote.
    const ADMITS_MONOPHONIC: bool = false;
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

/// Source origin of one event in an admitted exact compiled stream.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub enum ExactEventOrigin {
    /// Event emitted from a projected note interval input at this index.
    Note(ProjectionInputIndex),
    /// Event emitted from the merged control slice at this index.
    Control(usize),
}
impl ExactEventOrigin {
    /// Projected note input index when this event came from a note interval.
    #[must_use]
    pub const fn note_input(self) -> Option<ProjectionInputIndex> {
        match self {
            Self::Note(index) => Some(index),
            Self::Control(_) => None,
        }
    }
}

/// Retains the same map and source payloads alongside the admitted exact stream.
/// The stream is finite; seek/loop/mixed support remains the exact API's scope.
#[derive(Debug)]
#[must_use]
pub struct AdmittedProjectedNotes<T> {
    projection: PreparedIntervalProjection<T>,
    references: Vec<Option<ExactNoteReference>>,
    event_inputs: Vec<ExactEventOrigin>,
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
    pub fn event_inputs(&self) -> &[ExactEventOrigin] {
        &self.event_inputs
    }
    pub const fn stream(&self) -> &AdmittedExactCompiledStream {
        &self.stream
    }
    /// New retained arrays only; projection/map/payload owners remain inherited.
    pub fn additional_backing_bytes(
        &self,
    ) -> Result<crate::quantities::PreparedBytes, ScheduleStorageError> {
        arrays::add(
            arrays::add(
                arrays::bytes::<Option<ExactNoteReference>>(self.references.capacity())?,
                arrays::bytes::<ExactEventOrigin>(self.event_inputs.capacity())?,
            )?,
            self.stream.retained_backing_bytes()?,
        )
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
    event_inputs: Vec<ExactEventOrigin>,
}
impl ExactNoteAdmissionFailure {
    pub const fn cause(&self) -> &ExactCompiledStreamError {
        &self.cause
    }
    pub fn event_inputs(&self) -> &[ExactEventOrigin] {
        &self.event_inputs
    }
}

#[derive(Debug, Error)]
pub enum ExactNoteBuildError {
    #[error("projected tempo map differs from the synchronized delay clock")]
    PlanTempoMismatch,
    #[error(transparent)]
    Storage(#[from] ScheduleStorageError),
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
    Admission(#[from] ExactNoteAdmissionFailure),
    #[error("input {input:?} requests monophonic priority without declaring construction capacity")]
    UnquotedMono { input: ProjectionInputIndex },
    #[error("inconsistent prepared note input {input:?}")]
    InconsistentInput { input: ProjectionInputIndex },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EdgeKind {
    Release,
    Start,
    Repitch(ProjectionInputIndex),
    PhraseEnd(ProjectionInputIndex),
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
    admit_projected_notes_with_controls(plan, projection, limits, &[])
}

/// Admit projected note intervals interleaved with sorted parameter/control events.
///
/// Control events at the same `PlanPosition` as note edges are ordered before the
/// note edges so parameter changes at tick `t` take effect on notes starting at `t`.
pub fn admit_projected_notes_with_controls<T: ProjectedNoteIntent>(
    plan: &CompiledPlan,
    projection: PreparedIntervalProjection<T>,
    limits: ExactNoteBuildLimits,
    controls: &[ExactPlanEvent],
) -> Result<AdmittedProjectedNotes<T>, ExactNoteBuildError> {
    if projection.sample_rate().as_f32().to_bits() != plan.sample_rate().as_f32().to_bits() {
        return Err(ExactNoteBuildError::SampleRate {
            projected: projection.sample_rate(),
            planned: plan.sample_rate(),
        });
    }
    if !plan.accepts_transport(projection.tempo_map()) {
        return Err(ExactNoteBuildError::PlanTempoMismatch);
    }
    let dispositions = projection.dispositions();
    let positive = dispositions
        .iter()
        .filter(|d| matches!(d, IntervalProjectionDisposition::Interval(_)))
        .count();
    let count = positive
        .checked_mul(2)
        .ok_or(ExactNoteBuildError::EventCountOverflow)?;
    if !T::ADMITS_MONOPHONIC && count > limits.events.get() {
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
    let _quote = ProjectedNoteStorageQuote::for_projection(plan, &projection)?;
    let mut targets = arrays::reserve(dispositions.len(), "projected targets")?;
    {
        let mut keys: Vec<(&T::LogicalKey, ProjectionInputIndex)> =
            arrays::reserve(dispositions.len(), "projected logical keys")?;
        for (index, disposition) in dispositions.iter().enumerate() {
            let input = ProjectionInputIndex::new(index);
            let source = intent(disposition);
            let key = source.logical_key();
            match keys.binary_search_by(|(stored, _)| (*stored).cmp(key)) {
                Ok(position) => {
                    let (_, first) = keys
                        .get(position)
                        .ok_or(ScheduleStorageError::Capacity("projected key lookup"))?;
                    return Err(ExactNoteBuildError::Duplicate {
                        first: *first,
                        duplicate: input,
                    });
                }
                Err(position) => super::storage::insert(
                    &mut keys,
                    position,
                    (key, input),
                    "projected logical keys",
                )?,
            }
            let mut target = source.target();
            if let Some(target) = &mut target {
                if target.slot.plan() != plan.id() {
                    return Err(ExactNoteBuildError::ForeignTarget {
                        input,
                        expected: plan.id(),
                        actual: target.slot.plan(),
                    });
                }
                target.articulation = plan
                    .note_targets()
                    .get(target.slot.index())
                    .ok_or(ExactNoteBuildError::InconsistentInput { input })?
                    .articulation;
                if target.articulation != Articulation::Polyphonic && !T::ADMITS_MONOPHONIC {
                    return Err(ExactNoteBuildError::UnquotedMono { input });
                }
            } else if matches!(disposition, IntervalProjectionDisposition::Interval(_)) {
                return Err(ExactNoteBuildError::MissingTarget { input });
            }
            arrays::push(&mut targets, target, "projected targets")?;
        }
    }
    let mut edges = arrays::reserve(count, "projected edges")?;
    let mut references = arrays::reserve(dispositions.len(), "projected references")?;
    let mut issuer = ExactNoteIssuer::new()?;
    for (index, disposition) in dispositions.iter().enumerate() {
        if let IntervalProjectionDisposition::Interval(note) = disposition {
            let input = ProjectionInputIndex::new(index);
            arrays::push(
                &mut references,
                Some(issuer.issue()?),
                "projected references",
            )?;
            arrays::push(
                &mut edges,
                Edge {
                    position: note.start(),
                    tick: note.musical_interval().start(),
                    kind: EdgeKind::Start,
                    input,
                },
                "projected edges",
            )?;
            arrays::push(
                &mut edges,
                Edge {
                    position: note.end(),
                    tick: note.musical_interval().end(),
                    kind: EdgeKind::Release,
                    input,
                },
                "projected edges",
            )?;
        } else {
            arrays::push(&mut references, None, "projected references")?;
        }
    }
    // The input position makes this a total key; stability of the sort is not
    // an implicit policy. References never participate in ordering or seeds.
    edges.sort_unstable_by_key(|edge| {
        (
            edge.position,
            matches!(edge.kind, EdgeKind::Start),
            edge.tick,
            edge.input.get(),
        )
    });
    let mono = targets
        .iter()
        .flatten()
        .any(|target| target.articulation != Articulation::Polyphonic);
    let mut work = work;
    // At most an off and an on per authored edge. Count the actual output
    // before reserving so an event limit equal to the exact count succeeds.
    let mut expanded = if mono {
        arrays::reserve(
            count
                .checked_mul(2)
                .ok_or(ExactNoteBuildError::EventCountOverflow)?,
            "mono transitions",
        )?
    } else {
        Vec::new()
    };
    if mono {
        let mut held = arrays::reserve(positive, "mono held notes")?;
        for edge in &edges {
            let input = edge.input;
            let target =
                targets[input.get()].ok_or(ExactNoteBuildError::InconsistentInput { input })?;
            let mut transition = |kind, origin| {
                arrays::push(
                    &mut expanded,
                    Edge {
                        position: edge.position,
                        tick: edge.tick,
                        kind,
                        input: origin,
                    },
                    "mono transitions",
                )
            };
            if target.articulation == Articulation::Polyphonic {
                transition(edge.kind, input)?;
                continue;
            }
            let visits = held
                .len()
                .checked_mul(4)
                .and_then(|n| n.checked_add(1))
                .and_then(|n| n.checked_add(work.get()))
                .filter(|n| *n <= limits.work.get())
                .ok_or(ExactNoteBuildError::Work {
                    capacity: limits.work,
                })?;
            work = ProjectionWork::new(visits);
            let latest = |held: &[(ProjectionInputIndex, ProjectionInputIndex)]| {
                held.iter().rev().copied().find(|(index, _)| {
                    targets[index.get()]
                        .is_some_and(|other| plan.same_phrase_scope(other.slot, target.slot))
                })
            };
            let previous = latest(&held);
            match edge.kind {
                EdgeKind::Start => {
                    let anchor = previous.map_or(input, |(_, anchor)| anchor);
                    if target.articulation == Articulation::Unison {
                        if let Some((old, _)) = previous {
                            transition(EdgeKind::Release, old)?;
                            held.retain(|(source, _)| *source != old);
                        }
                        arrays::push(&mut held, (input, input), "mono held notes")?;
                        transition(EdgeKind::Start, input)?;
                        continue;
                    }
                    arrays::push(&mut held, (input, anchor), "mono held notes")?;
                    if let Some((old, _)) = previous {
                        if target.articulation == Articulation::Legato {
                            transition(EdgeKind::Repitch(anchor), input)?;
                            continue;
                        }
                        transition(EdgeKind::Release, old)?;
                    }
                    transition(EdgeKind::Start, input)?;
                }
                EdgeKind::Release => {
                    let Some(index) = held.iter().position(|(old, _)| *old == input) else {
                        if target.articulation == Articulation::Unison {
                            continue;
                        }
                        return Err(ExactNoteBuildError::InconsistentInput { input });
                    };
                    let (_, anchor) = held.remove(index);
                    if previous.is_some_and(|(old, _)| old == input) {
                        let resumed = latest(&held);
                        if target.articulation == Articulation::Legato {
                            if let Some((resumed, _)) = resumed {
                                transition(EdgeKind::Repitch(anchor), resumed)?;
                            } else {
                                transition(EdgeKind::PhraseEnd(anchor), input)?;
                            }
                        } else {
                            transition(EdgeKind::Release, input)?;
                            if let Some((resumed, _)) = resumed {
                                transition(EdgeKind::Start, resumed)?;
                            }
                        }
                    }
                }
                EdgeKind::Repitch(_) | EdgeKind::PhraseEnd(_) => {
                    return Err(ExactNoteBuildError::InconsistentInput { input });
                }
            }
        }
        edges = expanded;
    }
    let count = edges.len();
    if count > limits.events.get() {
        return Err(ExactNoteBuildError::Events {
            required: ExactNoteEventCount::new(count),
            capacity: limits.events,
        });
    }
    let mut events = arrays::reserve(count, "projected events")?;
    let mut event_inputs = arrays::reserve(count, "projected origins")?;
    let mut current = if mono {
        arrays::filled(dispositions.len(), None, "mono sounding references")?
    } else {
        Vec::new()
    };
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
        let note = if target.articulation == Articulation::Mono {
            let cell = &mut current[edge.input.get()];
            match edge.kind {
                EdgeKind::Start => {
                    // The first activation owns the retained source reference.
                    // A fallback starts a new exact occurrence of the same input.
                    let active = if cell.is_some() {
                        issuer.issue()?
                    } else {
                        note
                    };
                    *cell = Some(active);
                    active
                }
                EdgeKind::Release => cell.ok_or_else(missing)?,
                _ => return Err(missing()),
            }
        } else {
            note
        };
        let payload = match edge.kind {
            EdgeKind::Repitch(anchor) | EdgeKind::PhraseEnd(anchor) => {
                let root = targets[anchor.get()].ok_or_else(missing)?;
                let occurrence = references[anchor.get()].ok_or_else(missing)?;
                references[edge.input.get()] = Some(occurrence);
                if matches!(edge.kind, EdgeKind::PhraseEnd(_)) {
                    ExactCompiledPayload::NoteOff {
                        slot: root.slot,
                        key: root.key,
                        note: occurrence,
                    }
                } else {
                    ExactCompiledPayload::Expression {
                        slot: root.slot,
                        key: root.key,
                        note: occurrence,
                        expression: crate::controller::NoteExpression::Legato {
                            key: target.key,
                            velocity: target.velocity,
                        },
                    }
                }
            }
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
        arrays::push(
            &mut events,
            ExactPlanEvent::new(edge.position, payload),
            "projected events",
        )?;
        arrays::push(
            &mut event_inputs,
            ExactEventOrigin::Note(edge.input),
            "projected origins",
        )?;
    }
    let (stream, event_inputs) = if controls.is_empty() {
        match AdmittedExactCompiledStream::admit(plan, &issuer, &events) {
            Ok(stream) => (stream, event_inputs),
            Err(cause) => {
                return Err(ExactNoteAdmissionFailure {
                    cause,
                    event_inputs,
                }
                .into());
            }
        }
    } else {
        let total = events
            .len()
            .checked_add(controls.len())
            .ok_or(ExactNoteBuildError::EventCountOverflow)?;
        if total > limits.events.get() {
            return Err(ExactNoteBuildError::Events {
                required: ExactNoteEventCount::new(total),
                capacity: limits.events,
            });
        }
        let mut merged = arrays::reserve(total, "merged exact events")?;
        let mut merged_origins = arrays::reserve(total, "merged exact origins")?;
        let mut ni = 0usize;
        let mut ci = 0usize;
        while ni < events.len() && ci < controls.len() {
            if controls[ci].position() <= events[ni].position() {
                arrays::push(&mut merged, controls[ci], "merged exact events")?;
                arrays::push(
                    &mut merged_origins,
                    ExactEventOrigin::Control(ci),
                    "merged exact origins",
                )?;
                ci += 1;
            } else {
                arrays::push(&mut merged, events[ni], "merged exact events")?;
                arrays::push(
                    &mut merged_origins,
                    event_inputs[ni],
                    "merged exact origins",
                )?;
                ni += 1;
            }
        }
        while ci < controls.len() {
            arrays::push(&mut merged, controls[ci], "merged exact events")?;
            arrays::push(
                &mut merged_origins,
                ExactEventOrigin::Control(ci),
                "merged exact origins",
            )?;
            ci += 1;
        }
        while ni < events.len() {
            arrays::push(&mut merged, events[ni], "merged exact events")?;
            arrays::push(
                &mut merged_origins,
                event_inputs[ni],
                "merged exact origins",
            )?;
            ni += 1;
        }
        match AdmittedExactCompiledStream::admit(plan, &issuer, &merged) {
            Ok(stream) => (stream, merged_origins),
            Err(cause) => {
                return Err(ExactNoteAdmissionFailure {
                    cause,
                    event_inputs: merged_origins,
                }
                .into());
            }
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

#[cfg(test)]
#[path = "notes_original.rs"]
mod original;
#[cfg(test)]
#[path = "notes_storage_tests.rs"]
mod storage_tests;
