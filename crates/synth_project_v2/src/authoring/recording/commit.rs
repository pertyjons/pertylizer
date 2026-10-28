//! All fallible work precedes the backend's final exclusive source reservation.
use super::*;
use crate::{
    authoring::{
        application::ApplicationReservation,
        operations::{
            DiagnosticCode, DiagnosticPath, DiagnosticSeverity, NoteCommit, OperationDiagnostic,
            ProjectOperation, RecordedNoteDraft,
        },
    },
    notes::{ClipTick, TickSpan},
};

impl<P, B: NoteCaptureBackend> RecordingOwner<P, B> {
    /// Fix one exact attempt input and stage its complete canonical candidate.
    /// This call is cold. It retains refusals as well as successful preparations.
    pub fn prepare_commit(
        &mut self,
        attempt: &AttemptCapability,
        draft: CommitDraft,
    ) -> Result<(), RecordingError> {
        let index = self.index(attempt.capture())?;
        let row = self.row(index)?;
        if row.attempt != *attempt {
            return Err(RecordingError::Expired);
        }
        if row.draft.as_ref().is_some_and(|fixed| *fixed != draft) {
            return Err(RecordingError::PayloadMismatch);
        }
        if row.result.is_some() || row.prepared.is_some() {
            return Ok(());
        }
        // Bind the input even if ordinary admission later exhausts its counter.
        // A subsequent call can only retry this same payload.
        if row.draft.is_none() {
            draft_pins(row, &draft, self.limits.pinned_bytes)?;
            self.row_mut(index)?.draft = Some(draft.clone());
        }
        self.refresh(index)?;
        // The minimum refusal itself pins the actual current document. Check
        // that entitlement before admitting an operation or building a candidate.
        let current = self.application.read().snapshot().clone();
        if pin_bytes(&current)
            .and_then(|n| n.checked_add(2048))
            .is_none_or(|n| n > self.limits.preparation_bytes.as_u64())
        {
            self.row_mut(index)?.admission_refused = true;
            return Err(RecordingError::Capacity("minimum prepared refusal storage"));
        }
        let candidate = self.prepare_notes(index, &draft).and_then(|edit| {
            check_note_preparation(&current, &edit, self.limits)?;
            Ok(edit)
        });
        let prepared = match candidate {
            Ok(edit) => self
                .application
                .prepare(draft.base.revision().expected(), edit),
            Err(error) => self
                .application
                .prepare_refusal(recording_diagnostic(&error)),
        };
        let mut prepared = match prepared {
            Ok(prepared) => prepared,
            Err(error) => {
                self.row_mut(index)?.admission_refused = true;
                return Err(error.into());
            }
        };
        if prepared
            .retained_bytes()
            .is_none_or(|n| n > self.limits.preparation_bytes.as_u64())
            || prepared
                .receipt_bytes()
                .and_then(|n| n.checked_add(quality_diagnostic_bytes()?))
                .is_none_or(|n| n > self.limits.receipt_bytes.as_u64())
        {
            prepared = prepared.refusal(recording_diagnostic(&RecordingError::Capacity(
                "prepared candidate or receipt storage",
            )));
        }
        if prepared
            .retained_bytes()
            .is_none_or(|n| n > self.limits.preparation_bytes.as_u64())
            || prepared
                .receipt_bytes()
                .and_then(|n| n.checked_add(quality_diagnostic_bytes()?))
                .is_none_or(|n| n > self.limits.receipt_bytes.as_u64())
        {
            // Defensive against a future change to the ordinary result shape.
            // Never retain even a refusal beyond its charged entitlement.
            self.row_mut(index)?.admission_refused = true;
            return Err(RecordingError::Capacity("prepared refusal storage"));
        }
        let row = self.row_mut(index)?;
        row.prepared = Some(prepared);
        row.prepared_quality = Some(row.version);
        row.admission_refused = false;
        Ok(())
    }

    fn prepare_notes(
        &mut self,
        index: usize,
        draft: &CommitDraft,
    ) -> Result<AtomicEdit, RecordingError> {
        let row = self.row(index)?;
        validate_attempt(row, draft, row.attempt.ordinal == 1)?;
        if self.backend.has_active_capture() {
            return Err(RecordingError::ActiveCapture);
        }
        if row.observation.state != CaptureState::Complete || row.observation.saturated {
            return Err(RecordingError::Unresolved);
        }
        let take = row.take;
        let projection = self.backend.project(
            take,
            self.limits.projection_notes,
            self.limits.projection_bytes,
        )?;
        let bytes = projection
            .notes
            .capacity()
            .checked_mul(size_of::<ProjectedRecordedNote>())
            .and_then(|n| {
                n.checked_add(
                    projection
                        .notes
                        .len()
                        .checked_mul(size_of::<RecordedNoteDraft>())?,
                )
            })
            .and_then(|n| u64::try_from(n).ok());
        if projection.notes.len() > self.limits.projection_notes.get()
            || bytes.is_none_or(|n| n > self.limits.projection_bytes.as_u64())
        {
            return Err(RecordingError::Capacity("owned projection and note drafts"));
        }
        let mut notes = Vec::with_capacity(projection.notes.len());
        for (index, note) in projection.notes.iter().enumerate() {
            if projection.notes[..index]
                .iter()
                .any(|earlier| earlier.occurrence == note.occurrence)
            {
                return Err(RecordingError::Projection {
                    occurrence: note.occurrence,
                    reason: "duplicate performed occurrence",
                });
            }
            if note.start < draft.source.start()
                || note.start >= draft.source.end()
                || note.end <= note.start
            {
                return Err(RecordingError::Projection {
                    occurrence: note.occurrence,
                    reason: "projected note is outside the selected source or has no duration",
                });
            }
            let snapped = quantize(note.start.as_u64(), draft.quantization).map_err(|_| {
                RecordingError::Projection {
                    occurrence: note.occurrence,
                    reason: "quantized onset overflows",
                }
            })?;
            if snapped < draft.source.start().as_u64() || snapped >= draft.source.end().as_u64() {
                return Err(RecordingError::Projection {
                    occurrence: note.occurrence,
                    reason: "quantized onset is outside the selected source interval",
                });
            }
            let relative = snapped - draft.source.start().as_u64();
            let local = draft
                .destination
                .origin
                .as_u64()
                .checked_add(relative)
                .ok_or(RecordingError::Projection {
                    occurrence: note.occurrence,
                    reason: "mapped onset overflows",
                })?;
            notes.push(RecordedNoteDraft {
                start: ClipTick::new(local),
                duration: TickSpan::new(note.end.as_u64() - note.start.as_u64()),
                pitch: note.pitch,
                velocity: note.velocity,
            });
        }
        let window = draft.validate_window()?;
        let tempo_differs = draft.base.document().data().transport
            != self.row(index)?.arm.base.document().data().transport;
        let row = self.row_mut(index)?;
        row.projection = Some(projection);
        row.tempo_differs = tempo_differs;
        Ok(AtomicEdit::single(ProjectOperation::CommitNotes(
            NoteCommit {
                pattern: draft.pattern,
                window,
                mode: draft.mode,
                notes,
            },
        )))
    }

    /// Recheck canonical ownership and source quality, then publish exactly once.
    /// Source reservation remains borrowed until the historical result is stored.
    pub fn publish_commit(
        &mut self,
        attempt: &AttemptCapability,
    ) -> Result<CommitReply<'_, B::Quality>, RecordingError> {
        let index = self.index(attempt.capture())?;
        if self.row(index)?.attempt != *attempt {
            return Err(RecordingError::Expired);
        }
        if self.row(index)?.result.is_none() {
            self.refresh(index)?;
            let fault = if self.backend.has_active_capture() {
                Some(RecordingError::ActiveCapture)
            } else if self.row(index)?.prepared_quality != Some(self.row(index)?.version)
                || self.row(index)?.observation.state != CaptureState::Complete
                || self.row(index)?.observation.saturated
            {
                Some(RecordingError::Unresolved)
            } else {
                None
            };
            let mut prepared = self
                .row_mut(index)?
                .prepared
                .take()
                .ok_or(RecordingError::Busy)?;
            if let Some(error) = fault {
                prepared = prepared.refusal(recording_diagnostic(&error));
            }
            let changes_document = prepared.changes_document();
            let row = self.slots[index]
                .row
                .as_mut()
                .ok_or(RecordingError::Expired)?;
            match self.application.reserve(prepared) {
                ApplicationReservation::Foreign(prepared) => {
                    row.prepared = Some(prepared);
                    return Err(RecordingError::Intent(
                        "recording preparation belongs to another application",
                    ));
                }
                ApplicationReservation::Refused(result) => {
                    row.result = Some(result.into_parts().0);
                }
                ApplicationReservation::Ready(reserved) => {
                    if !changes_document {
                        row.result = Some(reserved.publish().into_parts().0);
                    } else {
                        // The backend independently rechecks its actual binding,
                        // all active captures and its finite source publication fence.
                        match self.backend.reserve(row.take, row.observation) {
                            Err(error) => {
                                row.result = Some(
                                    reserved
                                        .refuse(recording_diagnostic(&error.into()))
                                        .into_parts()
                                        .0,
                                );
                            }
                            Ok(source) => {
                                let (operation, scheduling) = reserved.publish().into_parts();
                                row.result = Some(operation);
                                // No fallible operation, allocation or notification
                                // occurs between the final source cut and storage.
                                drop(source);
                                row.scheduling_failure = scheduling.schedule().into_parts().1;
                            }
                        }
                    }
                }
            }
        }
        // Replays expose current quality separately from immutable history.
        self.refresh_for_reply(index)?;
        let runtime = self.application.read().runtime().clone();
        let row = self.row(index)?;
        let historical = row.result.as_ref().ok_or(RecordingError::Busy)?;
        Ok(CommitReply {
            binding: ResultBinding {
                attempt: attempt.clone(),
                operation: historical.id(),
            },
            historical,
            quality: quality(row),
            native_projection: row.projection.as_ref().map_or(&[], |p| p.notes.as_slice()),
            original_tempo_differs: row.tempo_differs,
            scheduling_failure: row.scheduling_failure.as_ref(),
            runtime,
            quality_observation_failure: row.observation_failure.as_ref(),
        })
    }

    pub fn commit(
        &mut self,
        attempt: &AttemptCapability,
        draft: CommitDraft,
    ) -> Result<CommitReply<'_, B::Quality>, RecordingError> {
        self.prepare_commit(attempt, draft)?;
        self.publish_commit(attempt)
    }
}

impl CommitDraft {
    fn validate_window(
        &self,
    ) -> Result<crate::authoring::operations::NoteCommitWindow, RecordingError> {
        validate_mapping(
            &self.base,
            self.pattern,
            self.source,
            self.destination,
            self.quantization,
        )
    }
}

fn quantize(tick: u64, quantization: RecordingQuantization) -> Result<u64, RecordingError> {
    let RecordingQuantization::Grid(grid) = quantization else {
        return Ok(tick);
    };
    let grid = grid.as_u64();
    if grid == 0 {
        return Err(RecordingError::Intent("quantization grid must be positive"));
    }
    let lower = tick / grid * grid;
    if tick - lower <= grid / 2 {
        Ok(lower)
    } else {
        lower
            .checked_add(grid)
            .ok_or(RecordingError::Intent("quantized onset overflows"))
    }
}

pub(super) fn recording_diagnostic(error: &RecordingError) -> OperationDiagnostic {
    let code = match error {
        RecordingError::Capacity(_) => DiagnosticCode::ResourceLimit,
        RecordingError::CounterExhausted => DiagnosticCode::CounterExhausted,
        _ => DiagnosticCode::InvalidOperation,
    };
    // Backend messages are untrusted variable text. Receipt reservations cover
    // this bounded diagnostic even when preparation itself cannot be retained.
    let mut message = BoundedDiagnostic(String::with_capacity(512));
    // Formatting writes directly into bounded storage. It never first copies
    // the complete backend-controlled message into an intermediate String.
    let formatted = std::fmt::write(&mut message, format_args!("{error}"));
    debug_assert!(
        formatted.is_ok(),
        "bounded diagnostic formatting is infallible"
    );
    OperationDiagnostic {
        code,
        severity: DiagnosticSeverity::Error,
        path: DiagnosticPath::Candidate,
        message: message.0,
    }
}

struct BoundedDiagnostic(String);

fn quality_diagnostic_bytes() -> Option<u64> {
    u64::try_from(512 + size_of::<OperationDiagnostic>()).ok()
}
impl std::fmt::Write for BoundedDiagnostic {
    fn write_str(&mut self, value: &str) -> std::fmt::Result {
        let mut end = value.len().min(512 - self.0.len());
        while !value.is_char_boundary(end) {
            end -= 1;
        }
        self.0.push_str(&value[..end]);
        Ok(())
    }
}

/// Admit the logical encoded candidate and result budgets before the ordinary
/// application preparation allocates them. Only CommitNotes enters this seam.
/// The bound uses the actual maximum-width serialized Note shape, not a guessed
/// per-note constant; replacement can only reduce the encoded document size.
fn check_note_preparation(
    snapshot: &crate::authoring::revision::ProjectSnapshot,
    edit: &AtomicEdit,
    limits: RecordingLimits,
) -> Result<(), RecordingError> {
    let [ProjectOperation::CommitNotes(commit)] = edit.operations() else {
        return Err(RecordingError::Intent(
            "recording preparation requires one note commit",
        ));
    };
    let existing = snapshot
        .document()
        .data()
        .patterns
        .iter()
        .find(|p| p.id == commit.pattern)
        .map_or(0, |p| p.notes.len());
    let bound = note_preparation_bound(snapshot, &commit.notes, existing);
    let Some((preparation, receipt)) = bound else {
        return Err(RecordingError::Capacity("note preparation arithmetic"));
    };
    if preparation > limits.preparation_bytes.as_u64() || receipt > limits.receipt_bytes.as_u64() {
        return Err(RecordingError::Capacity(
            "note candidate or receipt entitlement",
        ));
    }
    Ok(())
}

fn note_preparation_bound(
    snapshot: &crate::authoring::revision::ProjectSnapshot,
    notes: &[RecordedNoteDraft],
    existing: usize,
) -> Option<(u64, u64)> {
    use crate::{identity::NoteId, notes::Note};
    struct Count(u64);
    impl std::io::Write for Count {
        fn write(&mut self, value: &[u8]) -> std::io::Result<usize> {
            self.0 = self
                .0
                .checked_add(u64::try_from(value.len()).map_err(std::io::Error::other)?)
                .ok_or_else(|| std::io::Error::other("encoded note size overflow"))?;
            Ok(value.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }
    let mut growth = Count(20); // possible allocation high-water decimal growth
    for draft in notes {
        let note = Note {
            id: NoteId::try_from(u64::MAX).ok()?,
            start: draft.start,
            duration: Some(draft.duration),
            pitch: draft.pitch,
            velocity: draft.velocity,
            legato: false,
            glide: None,
            expression: None,
            ornament: None,
            note_graph: None,
        };
        serde_json::to_writer(&mut growth, &note).ok()?;
        growth.0 = growth.0.checked_add(22)?; // order ID and both array separators
    }
    // Created IDs, affected IDs and history's affected IDs may each grow a Vec
    // to twice the number of entries. A fixed minimum covers result/diagnostics.
    let entities = u64::try_from(existing.checked_add(notes.len())?.checked_add(1)?).ok()?;
    let receipt = entities
        .checked_mul(
            u64::try_from(
                size_of::<crate::identity_table::EntityIdentity>()
                    .checked_add(size_of::<crate::authoring::operations::AffectedReference>())?
                    .checked_mul(2)?,
            )
            .ok()?,
        )?
        .checked_add(2048)?;
    // Include before/after captures and independently charged source asset pins,
    // plus temporary encoded construction and history/result metadata.
    let preparation = pin_bytes(snapshot)?
        .checked_mul(4)?
        .checked_add(growth.0.checked_mul(2)?)?
        .checked_add(receipt.checked_mul(3)?)?;
    Some((preparation, receipt))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backend_diagnostic_formats_into_bounded_storage_without_full_message_copy() {
        let error = RecordingError::Backend(BackendError("é".repeat(1_000_000)));
        let mut result = None;
        let allocation = allocation_counter::measure(|| {
            result = Some(recording_diagnostic(&error));
        });
        let result = result.unwrap();
        assert!(result.message.len() <= 512);
        assert!(result.message.starts_with("capture backend refused: "));
        assert!(allocation.bytes_total <= 512);
    }
}
