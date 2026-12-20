//! Proposals hold stable note IDs until release. Validate the resulting bar as a whole.
use super::*;
use synth_project_v2::authoring::operations::AtomicEdit;

impl Roll {
    pub(super) fn batch(&self, ops: Vec<Op>) -> Result<(), RuntimeError> {
        if ops.is_empty() {
            return Ok(());
        }
        let result = crate::document::apply_all(&mut self.owner.borrow_mut(), AtomicEdit::new(ops));
        self.message
            .set(result.err().map_or_else(String::new, |e| e.to_string()))
    }

    pub(super) fn translate(&self, bar: &Bar, ticks: i64, rows: i16) -> Result<(), RuntimeError> {
        let Some(changes) = self.shifted(bar, ticks, rows) else {
            return self
                .message
                .set("Keep the selection inside the grid".into());
        };
        let mut candidate = bar.clone();
        candidate.notes.retain(|(id, _)| !self.marked.contains(id));
        let mut edits = Vec::new();
        for (note, tone) in changes {
            if let Err(message) = candidate.check(tone, None) {
                return self.message.set(message.into());
            }
            candidate.notes.push((note, tone));
            edits.push(Op::Musical(MusicalEdit::ReplaceNote {
                pattern: PatternTarget::Existing(bar.id),
                note,
                draft: bar.replacement(note, tone),
            }));
        }
        self.batch(edits)
    }

    pub(super) fn shifted(&self, bar: &Bar, ticks: i64, rows: i16) -> Option<Vec<(NoteId, Tone)>> {
        bar.notes
            .iter()
            .filter(|(id, _)| self.marked.contains(id))
            .map(|&(id, tone)| {
                let start = ClipTick::new(tone.start.as_u64().checked_add_signed(ticks)?);
                let pitch =
                    MidiNote::new(u8::try_from(i16::from(tone.pitch.as_u8()) + rows).ok()?).ok()?;
                Some((
                    id,
                    Tone {
                        start,
                        pitch,
                        ..tone
                    },
                ))
            })
            .collect()
    }
}
