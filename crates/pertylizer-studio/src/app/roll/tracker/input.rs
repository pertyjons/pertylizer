use super::*;
use properties::NoteValue;
use std::rc::Rc;
use synth_project_v2::authoring::operations::EditorEdit;

pub(super) struct Chord {
    held: BTreeSet<MidiNote>,
    tones: Vec<Tone>,
    record: bool,
    pattern: PatternId,
    revision: ProjectRevision,
    token: Rc<()>,
}
fn semitone(key: KeyCode) -> Option<u8> {
    use KeyCode::*;
    [
        KeyZ, KeyS, KeyX, KeyD, KeyC, KeyV, KeyG, KeyB, KeyH, KeyN, KeyJ, KeyM, Comma, KeyL, Period,
    ]
    .iter()
    .position(|k| *k == key)
    .and_then(|i| u8::try_from(i).ok())
}

impl Roll {
    fn chord(&mut self, step: u8, event: KeyEvent) -> Result<(), RuntimeError> {
        let Ok(bar) = &self.bar else {
            return Ok(());
        };
        let settings = &self.options.tracker;
        let pitch = MidiNote::new(settings.octave.get()?.as_u8() + step)
            .map_err(pert_ui::ApplicationError::new)?;
        if event.transition == KeyTransition::Repeated {
            return Ok(());
        }
        if event.transition == KeyTransition::Pressed {
            let record = settings.record.get()?;
            let tone = Tone {
                pitch,
                start: self.tracker.cursor,
                length: settings.length.get()?,
                velocity: settings.velocity.get()?.0,
            };
            let pending = self.tracker.pending.get_or_insert_with(|| Chord {
                held: BTreeSet::new(),
                tones: vec![],
                record,
                pattern: bar.id,
                revision: bar.source.revision(),
                token: self.audition.stop_token(),
            });
            if pending.held.insert(pitch) && !pending.tones.iter().any(|n| n.pitch == pitch) {
                pending.tones.push(tone);
                if self.key.is_none()
                    && !self.audition.looping()
                    && !self.audition.playing_arrangement()
                {
                    if let Some(instrument) = self.target.get()? {
                        if self.audition.press(instrument, pitch)? {
                            self.key = Some(pitch);
                        }
                    } else {
                        self.message
                            .set("Choose an instrument to audition".into())?;
                    }
                }
            }
            return Ok(());
        }
        let Some(pending) = self.tracker.pending.as_mut() else {
            return Ok(());
        };
        if self.key == Some(pitch) {
            self.key = None;
            if self.audition.held().is_some_and(|(_, note)| note == pitch) {
                self.audition.pointer_up()?;
            }
        }
        if !pending.held.remove(&pitch) || !pending.held.is_empty() {
            return Ok(());
        }
        let Some(chord) = self.tracker.pending.take() else {
            return Ok(());
        };
        if chord.record && Rc::ptr_eq(&chord.token, &self.audition.stop_token()) {
            let end = bar.length.as_u64();
            self.insert(&chord.tones, chord.pattern, chord.revision)?;
            if self.message.get()?.is_empty() {
                self.publish_selection()?;
                let t = &mut self.tracker;
                let next = (t.cursor.as_u64() + self.options.tracker.advance.get()?.as_u64()) % end;
                t.cursor = ClipTick::new(next);
                t.reveal();
            }
        }
        Ok(())
    }

    fn cursor_changed(&mut self) -> Result<(), RuntimeError> {
        self.tracker.digits.clear();
        self.options.follow.set(false)?;
        self.marked = self.tracker.current().into_iter().collect();
        self.publish_selection()
    }
    fn change_field(&self, delta: i64, reset: bool) -> Result<(), RuntimeError> {
        let (Ok(bar), Some(id)) = (&self.bar, self.tracker.current()) else {
            return Ok(());
        };
        let Ok(n) = bar.note(id) else {
            return self.message.set("Note removed".into());
        };
        let value = match self.tracker.field {
            0 => properties::Field::Pitch
                .parse_integer(i64::from(n.pitch.as_u8()) + delta)
                .ok(),
            1 if reset => Some(NoteValue::Velocity(NoteVelocity::new(UnitValue::MAX))),
            1 => {
                let level = (n.velocity.as_unit().as_normalized().as_f32() * 127.).round() as i64;
                properties::Field::Velocity
                    .parse_integer(level + delta)
                    .ok()
            }
            2 if reset => Some(NoteValue::Length(self.options.tracker.length.get()?)),
            2 => n
                .duration
                .unwrap_or(self.snap)
                .as_u64()
                .checked_add_signed(delta)
                .filter(|n| *n > 0)
                .map(|v| NoteValue::Length(TickSpan::new(v))),
            _ if reset => Some(NoteValue::Start(anchor(
                self.tracker.cursor,
                self.tracker.spacing,
            ))),
            _ => n
                .start
                .as_u64()
                .checked_add_signed(delta)
                .map(|v| NoteValue::Start(ClipTick::new(v))),
        };
        let Some(value) = value else {
            return self.message.set("Outside the note range".into());
        };
        self.write_field(bar, id, value)
    }

    fn write_field(&self, bar: &Bar, id: NoteId, value: NoteValue) -> Result<(), RuntimeError> {
        match properties::changes(&bar.source, bar.id, &BTreeSet::from([id]), value, bar.poly) {
            Ok(ops) => self.batch(ops),
            Err(e) => self.message.set(e.to_string()),
        }
    }

    fn move_voice(&self, forward: bool) -> Result<(), RuntimeError> {
        if self.audition.looping() {
            return self
                .message
                .set("Stop the loop before changing voice assignments".into());
        }
        let Some(note) = self.tracker.current() else {
            return Ok(());
        };
        let Some(lane) = self
            .tracker
            .voice
            .checked_add_signed(if forward { 1 } else { -1 })
            .and_then(|v| u8::try_from(v).ok())
        else {
            return self.message.set("Outside the stored voice range".into());
        };
        self.apply(Op::Editor(EditorEdit::SetNoteLane {
            note,
            lane: Some(VoiceLaneIndex::new(lane)),
        }))
    }

    pub(in crate::app::roll) fn tracker_tab(
        &mut self,
        cx: &mut EventContext,
        direction: pert_ui::FocusDirection,
    ) -> Result<InputOutcome, RuntimeError> {
        let t = &mut self.tracker;
        if t.pending.is_some() {
            return Ok(InputOutcome::Handled);
        }
        let mut occupied = t
            .lanes
            .0
            .iter()
            .enumerate()
            .filter_map(|(voice, notes)| (!notes.is_empty()).then_some(voice));
        let next = match direction {
            pert_ui::FocusDirection::Backward => occupied.rfind(|&v| v < t.voice),
            pert_ui::FocusDirection::Forward => occupied.find(|&v| v > t.voice),
        };
        let Some(next) = next else {
            return Ok(InputOutcome::Ignored);
        };
        t.voice = next;
        t.reveal();
        self.cursor_changed()?;
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }

    pub(in crate::app::roll) fn tracker_key(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        k: &KeyboardState,
    ) -> Result<Option<InputOutcome>, RuntimeError> {
        use KeyCode::*;
        let done = Some(InputOutcome::Handled);
        let Ok(bar) = &self.bar else {
            return Ok(Some(InputOutcome::Ignored));
        };
        if self.selected.get()? != Some(bar.id)
            || self.owner.borrow().core.snapshot().revision() != bar.source.revision()
        {
            self.cancel_input(cx);
            self.message.set("Pattern changed. Try again".into())?;
            return Ok(done);
        }
        let last = self.tracker.count(bar) - 1;
        if self.tracker.field != 0
            && self.tracker.pending.is_none()
            && !k.modifiers().primary()
            && !k.modifiers().alt
            && self.numeric_key(event)?
        {
            cx.invalidate(Invalidation::Paint);
            return Ok(done);
        }
        if self.tracker.field == 0
            && (!k.modifiers().primary() && !k.modifiers().alt
                || event.transition == KeyTransition::Released)
            && let Some(step) = semitone(event.code)
        {
            self.chord(step, event)?;
            cx.invalidate(Invalidation::Paint);
            return Ok(done);
        }
        if event.transition == KeyTransition::Released {
            return Ok(Some(InputOutcome::Ignored));
        }
        let key = k.control_key(event);
        if key == Escape {
            self.cancel_input(cx);
            self.marked.clear();
            self.publish_selection()?;
            return Ok(done);
        }
        if self.tracker.pending.is_some() {
            return Ok(done);
        }
        if k.modifiers().primary() {
            return Ok(None);
        }
        let t = &mut self.tracker;
        let row = (t.cursor.as_u64() / t.spacing.as_u64()) as usize;

        let max = t.max_voice();
        let fields = if t.compact { 1 } else { 4 };
        match key {
            ArrowUp => t.cursor = t.tick(row.saturating_sub(1)),
            ArrowDown => t.cursor = t.tick((row + 1).min(last)),
            PageUp => t.cursor = t.tick(row.saturating_sub(t.rows.get())),
            PageDown => t.cursor = t.tick((row + t.rows.get()).min(last)),
            Home => t.cursor = t.tick(0),
            End => t.cursor = t.tick(last),
            ArrowLeft if t.field > 0 => t.field -= 1,
            ArrowRight if t.field + 1 < fields => t.field += 1,
            ArrowLeft if t.voice > 0 => {
                t.voice -= 1;
                t.field = fields - 1;
            }
            ArrowRight if t.voice < max => {
                t.voice += 1;
                t.field = 0;
            }
            Enter => {
                self.cursor_changed()?;
                self.options.inspect.set(true)?;
                return Ok(done);
            }
            BracketLeft | BracketRight => {
                self.tracker.digits.clear();
                cx.invalidate(Invalidation::Paint);
                self.move_voice(key == BracketRight)?;
                return Ok(done);
            }
            Equal | Minus | Delete if key != Delete || t.field > 0 => {
                t.digits.clear();
                cx.invalidate(Invalidation::Paint);
                self.change_field(if key == Minus { -1 } else { 1 }, key == Delete)?;
                return Ok(done);
            }
            Delete if t.current().is_some() => {
                self.cursor_changed()?;
                return Ok(None);
            }
            _ => return Ok(Some(InputOutcome::Ignored)),
        }
        t.reveal();
        self.cursor_changed()?;
        cx.invalidate(Invalidation::Paint);
        Ok(done)
    }

    pub(in crate::app::roll) fn tracker_pointer(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        let (Some(at), Ok(bar)) = (cx.to_local(event.position()), &self.bar) else {
            return Ok(InputOutcome::Ignored);
        };
        let t = &mut self.tracker;
        if t.pending.is_some() {
            return Ok(InputOutcome::Handled);
        }
        if t.navigate(cx, event, at, bar, &self.options.follow)? {
            return Ok(InputOutcome::Handled);
        }
        match event.kind() {
            PointerKind::Scroll(delta) => {
                self.options.follow.set(false)?;
                if cx.modifiers().shift || delta.x().abs() > delta.y().abs() {
                    let dx = if cx.modifiers().shift {
                        delta.y()
                    } else {
                        delta.x()
                    };
                    t.left = t
                        .leftmost()
                        .saturating_add_signed(if dx < 0. { 1 } else { -1 })
                        .min(t.extent() - t.columns.get());
                } else {
                    t.first = t
                        .top(bar)
                        .saturating_add_signed(if delta.y() < 0. { 3 } else { -3 })
                        .min(t.count(bar).saturating_sub(t.rows.get()));
                }
            }
            PointerKind::Press(PointerButton::Primary) if at.y() >= ROW => {
                let offset = (at.y() / ROW) as usize - 1;
                if offset >= t.rows.get()
                    || at.x() >= GUTTER + t.columns.get() as f32 * t.width.get()
                {
                    return Ok(InputOutcome::Handled);
                }
                let row = t.top(bar) + offset;
                if row >= t.count(bar) {
                    return Ok(InputOutcome::Handled);
                }
                t.cursor = t.tick(row);
                if at.x() >= GUTTER {
                    let pos = at.x() - GUTTER;
                    t.voice = (t.leftmost() + (pos / t.width.get()) as usize).min(t.max_voice());
                    t.field = if t.compact {
                        0
                    } else {
                        (1..paint::OFFSETS.len())
                            .take_while(|&i| t.field_x(i) <= pos % t.width.get())
                            .count()
                    };
                }
                self.cursor_changed()?;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }
}

impl Roll {
    // Capture hex letters before the musical keyboard. Keep an incomplete
    // value local until Enter so a long duration is still one history edit.
    fn numeric_key(&mut self, event: KeyEvent) -> Result<bool, RuntimeError> {
        use KeyCode::*;
        let t = &mut self.tracker;
        let digit = match event.code {
            Digit0 => '0',
            Digit1 => '1',
            Digit2 => '2',
            Digit3 => '3',
            Digit4 => '4',
            Digit5 => '5',
            Digit6 => '6',
            Digit7 => '7',
            Digit8 => '8',
            Digit9 => '9',
            KeyA => 'A',
            KeyB => 'B',
            KeyC => 'C',
            KeyD => 'D',
            KeyE => 'E',
            KeyF => 'F',
            Enter | Backspace | Escape if !t.digits.is_empty() => {
                if event.transition == KeyTransition::Pressed {
                    match event.code {
                        Enter => self.commit_digits()?,
                        Backspace => {
                            t.digits.pop();
                            self.message.set(String::new())?;
                        }
                        _ => {
                            t.digits.clear();
                            self.message.set(String::new())?;
                        }
                    }
                }
                return Ok(true);
            }
            _ => return Ok(false),
        };
        if event.transition != KeyTransition::Pressed {
            return Ok(true);
        }
        if !t.hex && digit.is_ascii_alphabetic() {
            self.message.set("Decimal entry uses digits 0–9".into())?;
        } else if t.current().is_none() {
            self.message
                .set("Select a note before entering a value".into())?;
        } else if t.digits.len()
            >= if t.field == 1 {
                if t.hex { 2 } else { 3 }
            } else if t.hex {
                6
            } else {
                8
            }
        {
            self.message
                .set("Value too long. Use Backspace or Escape".into())?;
        } else {
            t.digits.push(digit);
            self.options.follow.set(false)?;
            self.message.set(String::new())?;
        }
        Ok(true)
    }

    fn commit_digits(&mut self) -> Result<(), RuntimeError> {
        let t = &self.tracker;
        let (Ok(bar), Some(id)) = (&self.bar, t.current()) else {
            return Ok(());
        };
        let Ok(value) = i64::from_str_radix(&t.digits, if t.hex { 16 } else { 10 }) else {
            return self.message.set("Invalid number".into());
        };
        let field = match t.field {
            1 => properties::Field::Velocity.parse_integer(value),
            2 if value > 0 => properties::Field::Length.parse_integer(value),
            3 => {
                let offset = value.unsigned_abs();
                if offset >= t.spacing.as_u64() {
                    return self.message.set("Offset must fit within this row".into());
                }
                Ok(NoteValue::Start(ClipTick::new(
                    anchor(t.cursor, t.spacing).as_u64() + offset,
                )))
            }
            _ => return self.message.set("Length must be positive".into()),
        };
        let Ok(field) = field else {
            return self
                .message
                .set("Velocity must be between 00 and 7F (0–127)".into());
        };
        self.message.set(String::new())?;
        self.write_field(bar, id, field)?;
        if self.message.get()?.is_empty() {
            self.tracker.digits.clear();
        }
        Ok(())
    }
}
