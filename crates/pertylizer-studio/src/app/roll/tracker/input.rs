use super::*;
use properties::NoteValue;
use std::rc::Rc;
use synth_project_v2::authoring::operations::EditorEdit;

pub(in crate::app::roll) struct Chord {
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
            if pending.held.insert(pitch) {
                if !pending.tones.iter().any(|n| n.pitch == pitch) {
                    pending.tones.push(tone);
                }
                if self.audition.looping() {
                    self.audition.monitor(pitch, Some(tone.velocity));
                } else if self.key.is_none() && !self.audition.playing_arrangement() {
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
        if pending.held.contains(&pitch) {
            self.audition.monitor(pitch, None);
        }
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
        if self.tracker.compact_voice(self.tracker.voice) {
            self.tracker.field = 0;
        }
        self.marked = self.tracker.range_ids();
        self.publish_selection()
    }
    fn change_field(&self, delta: i64, reset: bool) -> Result<(), RuntimeError> {
        let length = self.options.tracker.length.get()?;
        self.write_field(|n| {
            let value = match self.tracker.field {
                0 => properties::Field::Pitch
                    .parse_integer(i64::from(n.pitch.as_u8()) + delta)
                    .ok(),
                1 if reset => Some(NoteValue::Velocity(NoteVelocity::new(UnitValue::MAX))),
                1 => {
                    let level =
                        (n.velocity.as_unit().as_normalized().as_f32() * 127.).round() as i64;
                    properties::Field::Velocity
                        .parse_integer(level + delta)
                        .ok()
                }
                2 if reset => Some(NoteValue::Length(length)),
                2 => n
                    .duration
                    .unwrap_or(self.snap)
                    .as_u64()
                    .checked_add_signed(delta)
                    .filter(|n| *n > 0)
                    .map(|v| NoteValue::Length(TickSpan::new(v))),
                _ if reset => Some(NoteValue::Start(anchor(n.start, self.tracker.spacing))),
                _ => n
                    .start
                    .as_u64()
                    .checked_add_signed(delta)
                    .map(|v| NoteValue::Start(ClipTick::new(v))),
            };
            value.ok_or_else(|| "Outside the note range".into())
        })
    }

    fn write_field(
        &self,
        field: impl Fn(&synth_project_v2::notes::Note) -> Result<NoteValue, crate::document::Error>,
    ) -> Result<(), RuntimeError> {
        let Ok(bar) = &self.bar else {
            return Ok(());
        };
        let ids = self.tracker.range_ids();
        if ids.is_empty() {
            return Ok(());
        }
        match properties::changes_by(&bar.source, bar.id, &ids, field, bar.poly) {
            Ok(ops) => self.batch(ops),
            Err(e) => self.message.set(e.to_string()),
        }
    }

    fn move_voice(&self, forward: bool) -> Result<(), RuntimeError> {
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
            .columns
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
        t.origin = None;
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
        let previous = (anchor(t.cursor, t.spacing), t.voice);
        let fields = if t.compact_voice(t.voice) { 1 } else { 4 };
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
                t.field = if t.compact_voice(t.voice) { 0 } else { 3 };
            }
            ArrowRight if t.voice < max => {
                t.voice += 1;
                t.field = 0;
            }
            // Cycle every attack on this row, including voices outside the viewport.
            Backslash => {
                let mut hits = t
                    .lanes
                    .attacks
                    .get(&previous.0)
                    .into_iter()
                    .flatten()
                    .copied();
                if let Some(first) = hits.next() {
                    t.voice = if first > t.voice {
                        first
                    } else {
                        hits.find(|v| *v > t.voice).unwrap_or(first)
                    };
                }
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
            Delete if !t.range_ids().is_empty() => {
                self.cursor_changed()?;
                return Ok(None);
            }
            _ => return Ok(Some(InputOutcome::Ignored)),
        }
        t.origin =
            (k.modifiers().shift && key != Backslash).then_some(t.origin.unwrap_or(previous));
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
                        .min(t.max_left());
                } else {
                    t.first = t
                        .top(bar)
                        .saturating_add_signed(if delta.y() < 0. { 3 } else { -3 })
                        .min(t.count(bar).saturating_sub(t.rows.get()));
                }
            }
            PointerKind::Press(PointerButton::Primary) => {
                let column = t.visible().find(|(_, x, w)| at.x() >= *x && at.x() < x + w);
                if at.x() >= GUTTER && column.is_none() {
                    return Ok(InputOutcome::Handled);
                }
                if at.y() < ROW {
                    if let Some((v, _, _)) = column
                        && !t.compact
                    {
                        if !t.folded.remove(&v) {
                            t.folded.insert(v);
                        }
                        if t.voice == v {
                            t.field = 0;
                            t.digits.clear();
                        }
                        t.reveal();
                        cx.invalidate(Invalidation::Paint);
                    }
                    return Ok(InputOutcome::Handled);
                }
                let offset = (at.y() / ROW) as usize - 1;
                let row = t.top(bar) + offset;
                if offset >= t.rows.get() || row >= t.count(bar) {
                    return Ok(InputOutcome::Handled);
                }
                t.origin = cx
                    .modifiers()
                    .shift
                    .then_some(t.origin.unwrap_or((anchor(t.cursor, t.spacing), t.voice)));
                t.cursor = t.tick(row);
                if let Some((v, x, _)) = column {
                    t.voice = v;
                    t.field = (1..paint::OFFSETS.len())
                        .take_while(|&i| t.field_x(v, i) <= at.x() - x)
                        .count();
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
        } else if t.range_ids().is_empty() {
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
        if t.range_ids().is_empty() {
            return Ok(());
        };
        let Ok(value) = i64::from_str_radix(&t.digits, if t.hex { 16 } else { 10 }) else {
            return self.message.set("Invalid number".into());
        };
        self.message.set(String::new())?;
        let field = match t.field {
            1 => properties::Field::Velocity.parse_integer(value),
            2 if value > 0 => properties::Field::Length.parse_integer(value),
            3 => {
                let offset = value.unsigned_abs();
                if offset >= t.spacing.as_u64() {
                    return self.message.set("Offset must fit within this row".into());
                }
                self.write_field(|n| {
                    Ok(NoteValue::Start(ClipTick::new(
                        anchor(n.start, t.spacing).as_u64() + offset,
                    )))
                })?;
                if self.message.get()?.is_empty() {
                    self.tracker.digits.clear();
                }
                return Ok(());
            }
            _ => return self.message.set("Length must be positive".into()),
        };
        let Ok(field) = field else {
            return self
                .message
                .set("Velocity must be between 00 and 7F (0–127)".into());
        };
        self.write_field(|_| Ok(field))?;
        if self.message.get()?.is_empty() {
            self.tracker.digits.clear();
        }
        Ok(())
    }
}
