//! Off-thread authored source preparation, before graph execution or window selection.
//! Hidden notes and negative lead-ins remain available to note-scope processing.

use std::collections::{BTreeMap, BTreeSet};

use synth_core::MidiNote;
use thiserror::Error;

use crate::{
    document::ProjectDocument,
    identity::{GraphId, NoteId, PlacementId},
    notes::{
        Note, NoteExpression, NoteGlide, NoteVelocity, Ornament, OrnamentDynamics,
        OrnamentHitCount, OrnamentPlacement, OrnamentSpacing, TickSpan,
    },
    occurrence::{
        EmissionOrdinal, EmissionStep, LocalNoteTick, LogicalNoteOccurrence, OccurrenceError,
        PlacementPass, TransportPass,
    },
    sampling::UnitValue,
    timeline::Placement,
};

/// Number of source records, also used as the caller's preparation capacity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub struct NoteSourceCount(usize);
impl NoteSourceCount {
    pub const fn new(value: usize) -> Self {
        Self(value)
    }
    pub const fn get(self) -> usize {
        self.0
    }
}

/// Retained compile ceiling, never a truncating deserializer.
pub const MAX_SOURCE_ORNAMENT_HITS: OrnamentHitCount = OrnamentHitCount::new(64);

/// One source note and its complete logical name. This is neither an admitted
/// event nor a probability decision; expression and graph intent are retained.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct NoteSourceRecord {
    pub(crate) occurrence: LogicalNoteOccurrence,
    pub(crate) onset: LocalNoteTick,
    pub(crate) duration: Option<TickSpan>,
    pub(crate) pitch: MidiNote,
    pub(crate) velocity: NoteVelocity,
    legato: bool,
    glide: Option<NoteGlide>,
    expression: Option<NoteExpression>,
    note_graph: Option<GraphId>,
}
impl NoteSourceRecord {
    pub(crate) fn set_legato(&mut self, legato: bool) {
        self.legato = legato;
    }
    pub(crate) fn generated(
        occurrence: LogicalNoteOccurrence,
        onset: LocalNoteTick,
        duration: TickSpan,
        pitch: MidiNote,
        velocity: NoteVelocity,
    ) -> Self {
        Self {
            occurrence,
            onset,
            duration: Some(duration),
            pitch,
            velocity,
            legato: false,
            glide: None,
            expression: None,
            note_graph: None,
        }
    }
    pub const fn occurrence(&self) -> &LogicalNoteOccurrence {
        &self.occurrence
    }
    pub const fn onset(&self) -> LocalNoteTick {
        self.onset
    }
    pub const fn duration(&self) -> Option<TickSpan> {
        self.duration
    }
    pub const fn pitch(&self) -> MidiNote {
        self.pitch
    }
    pub const fn velocity(&self) -> NoteVelocity {
        self.velocity
    }
    pub const fn legato(&self) -> bool {
        self.legato
    }
    pub const fn glide(&self) -> Option<&NoteGlide> {
        self.glide.as_ref()
    }
    pub const fn expression(&self) -> Option<&NoteExpression> {
        self.expression.as_ref()
    }
    pub const fn note_graph(&self) -> Option<GraphId> {
        self.note_graph
    }
    fn from_note(note: &Note, occurrence: LogicalNoteOccurrence) -> Self {
        Self {
            occurrence,
            onset: LocalNoteTick::new(i128::from(note.start.as_u64())),
            duration: note.duration,
            pitch: note.pitch,
            velocity: note.velocity,
            legato: note.legato,
            glide: note.glide.clone(),
            expression: note.expression.clone(),
            note_graph: note.note_graph,
        }
    }
}

/// Raw notes in authored order and a stable onset-sorted ornament expansion.
/// Requested seeded expansions retain hidden notes too; a generator may request
/// raw material without unused ornament expansion. Neither applies probability or executes a
/// graph. A caller must select the correct note-scope/pattern pipeline later.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PreparedNoteSources {
    raw: Vec<NoteSourceRecord>,
    ornamented: Vec<NoteSourceRecord>,
}
impl PreparedNoteSources {
    pub fn raw(&self) -> &[NoteSourceRecord] {
        &self.raw
    }
    pub fn ornamented(&self) -> &[NoteSourceRecord] {
        &self.ornamented
    }
}

#[derive(Debug, Clone, PartialEq, Error)]
pub enum NoteSourceError {
    #[error("source placement is missing or is not a pattern placement")]
    Placement,
    #[error("source record count overflows the preparation domain")]
    CountOverflow,
    #[error("source preparation requires {required:?} records, capacity is {capacity:?}")]
    Capacity {
        required: NoteSourceCount,
        capacity: NoteSourceCount,
    },
    #[error("note {note:?} requests {requested:?} ornament hits, maximum is {maximum:?}")]
    OrnamentCapacity {
        note: NoteId,
        requested: OrnamentHitCount,
        maximum: OrnamentHitCount,
    },
    #[error("note {note:?} has an ornament grace pitch outside MIDI range")]
    GracePitch { note: NoteId },
    #[error("note {note:?} source arithmetic is unrepresentable")]
    Arithmetic { note: NoteId },
    #[error("note {note:?} occurrence is invalid: {cause}")]
    Occurrence {
        note: NoteId,
        #[source]
        cause: OccurrenceError,
    },
}

impl ProjectDocument {
    /// Prepare all authored sources for a placed pattern/pass. Capacity counts
    /// raw plus expanded records. Failure returns no partial output and never
    /// mutates the immutable document. No placement transform/window is applied.
    pub fn prepare_note_sources(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        capacity: NoteSourceCount,
    ) -> Result<PreparedNoteSources, NoteSourceError> {
        self.prepare_selected_sources(placement, placement_pass, transport_pass, capacity, None)
    }

    pub(crate) fn prepare_selected_sources(
        &self,
        placement: PlacementId,
        placement_pass: PlacementPass,
        transport_pass: TransportPass,
        capacity: NoteSourceCount,
        seeded: Option<&BTreeSet<NoteId>>,
    ) -> Result<PreparedNoteSources, NoteSourceError> {
        let Some(Placement::Pattern(placed)) =
            self.data().placements.iter().find(|p| p.id() == placement)
        else {
            return Err(NoteSourceError::Placement);
        };
        let pattern = self
            .data()
            .patterns
            .iter()
            .find(|p| p.id == placed.pattern)
            .ok_or(NoteSourceError::Placement)?;
        let mut expanded = 0_usize;
        for note in &pattern.notes {
            if seeded.is_some_and(|selected| !selected.contains(&note.id)) {
                continue;
            }
            let hits = note
                .ornament
                .as_ref()
                .map_or(1, |o| o.count.as_u32().max(1));
            if hits > MAX_SOURCE_ORNAMENT_HITS.as_u32() {
                return Err(NoteSourceError::OrnamentCapacity {
                    note: note.id,
                    requested: OrnamentHitCount::new(hits),
                    maximum: MAX_SOURCE_ORNAMENT_HITS,
                });
            }
            expanded = expanded
                .checked_add(usize::try_from(hits).map_err(|_| NoteSourceError::CountOverflow)?)
                .ok_or(NoteSourceError::CountOverflow)?;
        }
        let required = NoteSourceCount::new(
            pattern
                .notes
                .len()
                .checked_add(expanded)
                .ok_or(NoteSourceError::CountOverflow)?,
        );
        if required > capacity {
            return Err(NoteSourceError::Capacity { required, capacity });
        }
        let by_id: BTreeMap<_, _> = pattern.notes.iter().map(|note| (note.id, note)).collect();
        let mut raw = Vec::with_capacity(pattern.notes.len());
        let mut ornamented = Vec::with_capacity(expanded);
        for id in &pattern.note_order {
            let note = by_id
                .get(id)
                .ok_or(NoteSourceError::Arithmetic { note: *id })?;
            let occurrence = self
                .note_occurrence(placement, *id, placement_pass, transport_pass)
                .map_err(|cause| NoteSourceError::Occurrence { note: *id, cause })?;
            let source = NoteSourceRecord::from_note(note, occurrence);
            if seeded.is_some_and(|selected| !selected.contains(id)) {
                raw.push(source);
                continue;
            }
            if let Some(ornament) = &note.ornament
                && ornament.count.as_u32() > 1
            {
                expand_ornament(self, &source, *id, ornament, &mut ornamented)?;
            } else {
                ornamented.push(source.clone());
            }
            raw.push(source);
        }
        ornamented.sort_by_key(NoteSourceRecord::onset);
        Ok(PreparedNoteSources { raw, ornamented })
    }
}

fn expand_ornament(
    document: &ProjectDocument,
    source: &NoteSourceRecord,
    note: NoteId,
    ornament: &Ornament,
    out: &mut Vec<NoteSourceRecord>,
) -> Result<(), NoteSourceError> {
    let arithmetic = || NoteSourceError::Arithmetic { note };
    let count = ornament.count.as_u32();
    let spacing = ornament.spacing.as_u64().max(1);
    let span = u64::from(count - 1)
        .checked_mul(spacing)
        .ok_or_else(arithmetic)?;
    let onsets = ornament_onsets(ornament.spacing_curve, count, span)?;
    let start = source.onset.get()
        - if ornament.placement == OrnamentPlacement::LeadIn {
            i128::from(span)
        } else {
            0
        };
    for (index, offset) in onsets.iter().copied().enumerate() {
        let ordinal = u32::try_from(index).map_err(|_| arithmetic())?;
        let main = match ornament.placement {
            OrnamentPlacement::LeadIn => ordinal + 1 == count,
            OrnamentPlacement::OnBeat => ordinal == 0,
        };
        let mut hit = source.clone();
        hit.occurrence = document
            .append_note_emission(
                &source.occurrence,
                EmissionStep::Ornament {
                    hit: EmissionOrdinal::new(ordinal),
                },
            )
            .map_err(|cause| NoteSourceError::Occurrence { note, cause })?;
        hit.onset = LocalNoteTick::new(start + i128::from(offset));
        hit.velocity = ornament_velocity(source.velocity, ornament.dynamics, ordinal, count)
            .ok_or_else(arithmetic)?;
        if !main {
            hit.pitch =
                grace_pitch(source.pitch, ornament).ok_or(NoteSourceError::GracePitch { note })?;
            let gap = onsets.get(index + 1).map_or(spacing, |next| next - offset);
            hit.duration = Some(TickSpan::new(
                gated_gap(gap, ornament.grace_gate)
                    .ok_or_else(arithmetic)?
                    .max(1),
            ));
            hit.legato = false;
            hit.glide = None;
            hit.expression = None;
        }
        out.push(hit);
    }
    Ok(())
}

/// Exact rational rounding followed by strict monotonic endpoint-preserving
/// spacing. Products fit u128: span <= u64::MAX and count <= 64.
fn ornament_onsets(
    curve: OrnamentSpacing,
    count: u32,
    span: u64,
) -> Result<Vec<u64>, NoteSourceError> {
    let d = u128::from(count - 1);
    let mut out = Vec::new();
    let mut previous = None;
    for k in 0..count {
        let k128 = u128::from(k);
        let (numerator, denominator) = match curve {
            OrnamentSpacing::Even => (k128, d),
            OrnamentSpacing::Accelerate => (2 * k128 * d - k128 * k128, d * d),
            OrnamentSpacing::Decelerate => (k128 * k128, d * d),
        };
        let product = u128::from(span) * numerator;
        let rounded = (product + denominator / 2) / denominator;
        let rounded = u64::try_from(rounded).map_err(|_| NoteSourceError::CountOverflow)?;
        let lower = previous.map_or(0, |p| p + 1);
        let upper = span - u64::from(count - 1 - k);
        let onset = rounded.clamp(lower, upper);
        out.push(onset);
        previous = Some(onset);
    }
    Ok(out)
}

/// Exact floor of gap * binary32 gate. Very small subnormal gates have a shift
/// >= 128, whose exact product floor is zero (the product has at most 88 bits).
pub(crate) fn gated_gap(gap: u64, gate: UnitValue) -> Option<u64> {
    let bits = gate.as_normalized().as_f32().to_bits();
    let exponent = (bits >> 23) & 255;
    let fraction = bits & 0x7f_ffff;
    let (mantissa, shift) = if exponent == 0 {
        (fraction, 149)
    } else {
        (fraction | 0x80_0000, 150 - exponent)
    };
    let product = u128::from(gap) * u128::from(mantissa);
    u64::try_from(product.checked_shr(shift).unwrap_or(0)).ok()
}

fn ornament_velocity(
    source: NoteVelocity,
    dynamics: OrnamentDynamics,
    k: u32,
    count: u32,
) -> Option<NoteVelocity> {
    let t = f32::from(u8::try_from(k).ok()?) / f32::from(u8::try_from(count - 1).ok()?);
    let factor = match dynamics {
        OrnamentDynamics::Flat => 1.0,
        OrnamentDynamics::Crescendo => 0.35 + (1.0 - 0.35) * t,
        OrnamentDynamics::Decrescendo => 1.0 - (1.0 - 0.35) * t,
    };
    UnitValue::try_from(source.as_unit().as_normalized().as_f32() * factor)
        .ok()
        .map(NoteVelocity::new)
}

#[allow(clippy::cast_possible_truncation)] // Rounded value is integral and checked within [-127, 127].
fn grace_pitch(source: MidiNote, ornament: &Ornament) -> Option<MidiNote> {
    let offset = libm::roundf(ornament.pitch_offset.as_semitones().as_f32());
    if !(-127.0..=127.0).contains(&offset) {
        return None;
    }
    let midi = i16::from(source.as_u8()) + offset as i16;
    let midi = u8::try_from(midi).ok()?;
    (midi <= 127).then(|| MidiNote::new(midi))
}
