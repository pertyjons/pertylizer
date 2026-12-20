//! Numeric editing uses the same note checks and replacement operation as dragging.
use super::*;
use pert_ui::{Dynamic, InlineInteger};

#[derive(Clone, Copy)]
pub(super) enum Field {
    Pitch,
    Start,
    Length,
    Velocity,
}
#[derive(Clone, Copy)]
pub(super) enum NoteValue {
    Pitch(MidiNote),
    Start(ClipTick),
    Length(TickSpan),
    Velocity(NoteVelocity),
}

impl NoteValue {
    pub(super) fn apply(self, mut tone: Tone) -> Tone {
        match self {
            Self::Pitch(pitch) => tone.pitch = pitch,
            Self::Start(start) => tone.start = start,
            Self::Length(length) => tone.length = length,
            Self::Velocity(velocity) => tone.velocity = velocity,
        }
        tone
    }
}

impl Field {
    // InlineInteger exchanges raw numbers only at the widget boundary.
    pub(super) fn parse_integer(self, value: i64) -> Result<NoteValue, crate::document::Error> {
        Ok(match self {
            Self::Pitch => NoteValue::Pitch(MidiNote::new(u8::try_from(value)?)?),
            Self::Start => NoteValue::Start(ClipTick::new(u64::try_from(value)?)),
            Self::Length => NoteValue::Length(TickSpan::new(u64::try_from(value)?)),
            Self::Velocity => NoteValue::Velocity(NoteVelocity::new(UnitValue::try_from(
                f32::from(u8::try_from(value)?) / 127.,
            )?)),
        })
    }
}

impl Roll {
    pub(super) fn publish_selection(&self) -> Result<(), RuntimeError> {
        // An automatic panel expansion must not resize a captured gesture.
        if self.level.is_none()
            && self.drag.is_none()
            && self.band.is_none()
            && let Ok(bar) = &self.bar
        {
            self.inspector.notes(bar.id, &self.marked)?;
        }
        self.publish_single_note()
    }

    pub(super) fn publish_single_note(&self) -> Result<(), RuntimeError> {
        let id = self
            .marked
            .first()
            .copied()
            .filter(|_| self.marked.len() == 1);
        if self.options.note.get()? != id {
            self.options.note.set(id)?;
        }
        Ok(())
    }
}

pub(super) fn panel(
    session: &Session,
    selected: &ReadSignal<Option<PatternId>>,
    options: &controls::Options,
    message: &Signal<String>,
    prefix: &str,
) -> Result<Element, RuntimeError> {
    let owner = session.owner.clone();
    let message = message.clone();
    let source = ReadSignal::combine(
        (
            &options.inspect.read_only(),
            selected,
            &options.note.read_only(),
            &session.nav.objects.revision(),
        ),
        |(show, id, note, rev)| show.then_some((*id, *note, *rev)),
    )?;
    let poly = options.poly.clone();
    let name = prefix.to_owned();
    Ok(Dynamic::new(source, move |cx, state| {
        let Some((id, note, revision)) = *state else {
            return Row::new(Vec::<Element>::new()).key("closed");
        };
        let snapshot = owner.borrow().core.snapshot();
        let Some((pattern, note, tone)) = id.zip(note).and_then(|(id, note)| {
            let bar = Bar::grid(&snapshot, id).ok()?;
            bar.notes
                .iter()
                .find(|(key, _)| *key == note)
                .map(|(_, tone)| (id, note, *tone))
        }) else {
            return Label::new("Select a single note to edit its values").key("prompt");
        };
        let mut fields = Vec::new();
        let length = phrase::BAR.as_u64() * 4096;
        for (field, key, title, value, low, high) in [
            (
                Field::Pitch,
                "pitch",
                "MIDI",
                u64::from(tone.pitch.as_u8()),
                0,
                127,
            ),
            (
                Field::Start,
                "start",
                "Start (ticks)",
                tone.start.as_u64(),
                0,
                length - 1,
            ),
            (
                Field::Length,
                "length",
                "Length (ticks)",
                tone.length.as_u64(),
                1,
                length,
            ),
            (
                Field::Velocity,
                "velocity",
                "Velocity",
                (tone.velocity.as_unit().as_normalized().as_f32() * 127.).round() as u64,
                0,
                127,
            ),
        ] {
            let (Ok(initial), Ok(upper)) = (i64::try_from(value), i64::try_from(high)) else {
                return Label::new("Note outside editor range").key("range");
            };
            let signal = cx.signal(initial);
            let owner = owner.clone();
            let message = message.clone();
            let poly = poly.clone();
            let Ok(control) = InlineInteger::new(signal.clone())
                .label(title)
                .range(low, upper)
            else {
                return Label::new("Invalid note limits").key("range");
            };
            fields.push(
                control
                    .on_save(move |_, value| {
                        let allow = poly.get()?;
                        let result = (|| -> Result<(), crate::document::Error> {
                            let snapshot = owner.borrow().core.snapshot();
                            if snapshot.revision() != revision {
                                return Err("Pattern changed. Select the note again".into());
                            }
                            let mut bar = Bar::grid(&snapshot, pattern)?;
                            bar.poly |= allow;
                            let proposal = field.parse_integer(value)?.apply(tone);
                            bar.check(proposal, Some(note))?;
                            owner
                                .borrow_mut()
                                .apply(Op::Musical(MusicalEdit::ReplaceNote {
                                    pattern: PatternTarget::Existing(pattern),
                                    note,
                                    draft: bar.replacement(note, proposal),
                                }))
                        })();
                        if let Err(error) = result {
                            signal.set(initial)?;
                            message.set(error.to_string())
                        } else {
                            message.set(String::new())
                        }
                    })
                    .key(format!("{name}-note-{key}")),
            );
        }
        Row::new(fields).key("fields")
    })
    .key(format!("{prefix}-properties")))
}
