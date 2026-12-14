//! Piano Roll gestures stay local until release. Selection and edits use native IDs.
use super::{
    Session, SongOwner,
    keyboard::note_name,
    objects::Object,
    phrase::{self, Bar, HIGH, LOW, STEP, Tone},
    preview::Workspace,
    workspace::Editor,
};
use pert_ui::{RegionLayout, component::*, prelude::*};
use std::cell::Cell;
use synth_core_v2::MidiNote;
use synth_project_v2::{
    authoring::{
        operations::{DeleteEntity, MusicalEdit, PatternTarget, ProjectOperation as Op},
        revision::ProjectRevision,
    },
    identity::{NoteId, PatternId},
    notes::{ClipTick, TickSpan},
};

pub(super) fn view(ui: &Runtime, session: &Session) -> Result<Element, RuntimeError> {
    let nav = &session.nav;
    let selected = nav.objects.pattern()?;
    let message = ui.signal(String::new());
    let owner = session.owner.clone();
    let navigation = nav.clone();
    let feedback = message.clone();
    let new = Button::new("New bar", move |_| {
        let before = owner.borrow().core.snapshot();
        let result =
            phrase::empty().and_then(|draft| owner.borrow_mut().apply(Op::CreatePattern(draft)));
        if let Err(e) = result {
            return feedback.set(e.to_string());
        }
        let after = owner.borrow().core.snapshot();
        let Some(p) = after.document().data().patterns.iter().find(|p| {
            !before
                .document()
                .data()
                .patterns
                .iter()
                .any(|old| old.id == p.id)
        }) else {
            return feedback.set("Created pattern not found".into());
        };
        if navigation.objects.select(Object::Pattern(p.id))?.is_none() {
            return feedback.set("Could not select the new bar".into());
        }
        navigation.visit(Editor::Object(Object::Pattern(p.id)))?;
        feedback.set(String::new())
    })
    .key("new-bar");
    let target = session.instruments.target()?;
    let context = session.instruments.clone();
    let name = target.map(move |id| {
        id.and_then(|id| context.name(id))
            .unwrap_or("Choose an instrument")
            .to_owned()
    })?;
    let audition = session.audition.clone();
    let owner = session.owner.clone();
    let pattern = selected.clone();
    let feedback = message.clone();
    let play = Button::new("Loop", move |_| {
        let (Some(id), Some(instrument)) = (pattern.get()?, target.get()?) else {
            return feedback.set("Choose a pattern and instrument".into());
        };
        match Bar::read(&owner.borrow().core.snapshot(), id) {
            Ok(bar) if bar.notes.is_empty() => feedback.set("Add a note first".into()),
            Ok(bar) => {
                if audition.play_bar(instrument, bar)? {
                    feedback.set(String::new())
                } else {
                    feedback.set("Could not start loop. Check the preview status".into())
                }
            }
            Err(reason) => feedback.set(reason.into()),
        }
    })
    .key("loop-bar");
    let audition = session.audition.clone();
    let stop = Button::new("Stop", move |_| audition.stop()).key("stop-bar");
    let mut tools = vec![
        new,
        play,
        stop,
        Label::new(format!(
            "{}/4   ·   {} BPM   ·   1/{}",
            phrase::BEATS,
            phrase::TEMPO.as_f64(),
            phrase::STEPS
        ))
        .key("meter"),
        Label::new(name).key("roll-instrument"),
    ];
    for dest in [
        Workspace::Notes,
        Workspace::Modulation,
        Workspace::Arrangement,
    ] {
        let (key, title) = dest.destination();
        tools.push(Link::new(title, nav.open(Editor::Preview(dest))).key(format!("open-{key}")));
    }
    let header = Column::new([
        Row::new(tools).key("roll-tools"),
        nav.objects
            .strip(nav, Workspace::Patterns)?
            .ok_or(RuntimeError::Unmounted)?,
    ])
    .key("roll-header");
    let help = message.map(|text| {
        if text.is_empty(){
            "Click to add   ·   Drag to move   ·   Drag right edge to resize   ·   Right-click to remove".to_owned()
        } else {text.clone()}
    })?;
    Ok(RegionLayout::new()
        .fixed()
        .top(header)
        .center(editor(session, selected, message, "note-editor"))
        .bottom(Label::new(help).key("roll-help"))
        .key("roll"))
}

pub(super) fn editor(
    session: &Session,
    selected: ReadSignal<Option<PatternId>>,
    message: Signal<String>,
    key: &str,
) -> Element {
    Element::new(
        key,
        Roll {
            owner: session.owner.clone(),
            selected,
            revision: session.nav.objects.revision(),
            message,
            grid: Cell::new(None),
            bar: Err("Choose a pattern or use Patterns → New bar"),
            drag: None,
        },
    )
}

#[derive(Clone, Copy)]
struct Grid {
    width: f32,
    height: f32,
}
pub(super) const LEFT: f32 = 44.;
pub(super) const TOP: f32 = 22.;
impl Grid {
    fn point(self, at: Point) -> Option<Tone> {
        let step = (0..phrase::STEPS).find(|i| {
            at.x() >= LEFT + f32::from(*i) * self.width
                && at.x() < LEFT + f32::from(*i + 1) * self.width
        })?;
        let pitch = (LOW.as_u8()..=HIGH.as_u8()).find(|i| {
            at.y() >= TOP + f32::from(HIGH.as_u8() - *i) * self.height
                && at.y() < TOP + f32::from(HIGH.as_u8() - *i + 1) * self.height
        })?;
        Some(Tone {
            start: ClipTick::new(u64::from(step) * STEP.as_u64()),
            pitch: MidiNote::new(pitch).ok()?,
            length: STEP,
        })
    }
    fn x(self, tick: ClipTick) -> f32 {
        LEFT + (tick.as_u64() / STEP.as_u64()) as f32 * self.width
    }
    fn y(self, pitch: MidiNote) -> f32 {
        TOP + f32::from(HIGH.as_u8() - pitch.as_u8()) * self.height
    }
}

struct Drag {
    revision: ProjectRevision,
    pattern: PatternId,
    original: Option<(NoteId, Tone)>,
    offset: TickSpan,
    resize: bool,
    preview: Option<Tone>,
}
impl Drag {
    fn proposed(&self, cell: Tone) -> Option<Tone> {
        let Some((_, tone)) = self.original else {
            return Some(cell);
        };
        if self.resize {
            let length = cell.end().as_u64().checked_sub(tone.start.as_u64())?;
            Some(Tone {
                length: TickSpan::new(length),
                ..tone
            })
        } else {
            Some(Tone {
                start: ClipTick::new(cell.start.as_u64().checked_sub(self.offset.as_u64())?),
                pitch: cell.pitch,
                ..tone
            })
        }
    }
}

struct Roll {
    owner: SongOwner,
    selected: ReadSignal<Option<PatternId>>,
    revision: ReadSignal<ProjectRevision>,
    message: Signal<String>,
    grid: Cell<Option<Grid>>,
    bar: Result<Bar, &'static str>,
    drag: Option<Drag>,
}
impl Roll {
    fn apply(&self, op: Op) -> Result<(), RuntimeError> {
        let result = self.owner.borrow_mut().apply(op);
        self.message
            .set(result.err().map_or_else(String::new, |e| e.to_string()))
    }
    fn submit(&self, drag: &Drag) -> Result<(), RuntimeError> {
        if self.owner.borrow().core.snapshot().revision() != drag.revision
            || self.selected.get()? != Some(drag.pattern)
        {
            return self
                .message
                .set("Pattern changed during drag. Try again".into());
        }
        let (Ok(bar), Some(tone)) = (&self.bar, drag.preview) else {
            return self.message.set("Drop inside the bar".into());
        };
        if let Err(reason) = bar.check(tone, drag.original.map(|(id, _)| id)) {
            return self.message.set(reason.into());
        }
        let pattern = PatternTarget::Existing(drag.pattern);
        let draft = tone.draft();
        match drag.original {
            Some((_, old)) if tone == old => Ok(()),
            Some((note, _)) => self.apply(Op::Musical(MusicalEdit::ReplaceNote {
                pattern,
                note,
                draft,
            })),
            None => self.apply(Op::AddNote { pattern, draft }),
        }
    }
}

impl Component for Roll {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let _revision = cx.read(&self.revision)?;
        self.bar = cx
            .read(&self.selected)?
            .ok_or("Choose a pattern or use Patterns → New bar")
            .and_then(|id| Bar::read(&self.owner.borrow().core.snapshot(), id));
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(560., 300.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        self.grid.set(
            (size.width() > 240. && size.height() > 135.).then_some(Grid {
                width: (size.width() - LEFT) / f32::from(phrase::STEPS),
                height: (size.height() - TOP) / f32::from(HIGH.as_u8() - LOW.as_u8() + 1),
            }),
        );
        Ok(())
    }
    fn focusable(&self) -> bool {
        true
    }
    fn input_reset(&mut self) {
        self.drag = None
    }
    fn cancel_input(&mut self, cx: &mut EventContext) {
        self.input_reset();
        cx.release_pointer();
        cx.invalidate(Invalidation::Paint);
    }
    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        keyboard: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        if event.transition == KeyTransition::Pressed
            && keyboard.control_key(event) == KeyCode::Escape
            && self.drag.is_some()
        {
            self.cancel_input(cx);
            return Ok(InputOutcome::Handled);
        }
        Ok(InputOutcome::Ignored)
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        let local = cx.to_local(event.position());
        let cell = self.grid.get().and_then(|g| local.and_then(|p| g.point(p)));
        match event.kind() {
            PointerKind::Press(button @ (PointerButton::Primary | PointerButton::Secondary))
                if self.drag.is_none() =>
            {
                let (Some(point), Some(cell), Some(grid), Ok(bar)) =
                    (local, cell, self.grid.get(), &self.bar)
                else {
                    return Ok(InputOutcome::Ignored);
                };
                if self.selected.get()? != Some(bar.id) {
                    return Ok(InputOutcome::Ignored);
                }
                let original = bar.notes.iter().copied().find(|(_, n)| {
                    n.pitch == cell.pitch && n.start <= cell.start && cell.start < n.end()
                });
                if button == PointerButton::Secondary {
                    if let Some((note, _)) = original {
                        self.apply(Op::Delete(DeleteEntity::Note {
                            pattern: bar.id,
                            note,
                        }))?;
                    }
                    return Ok(InputOutcome::Handled);
                }
                cx.request_focus();
                cx.capture_pointer()?;
                self.message.set(String::new())?;
                self.drag = Some(Drag {
                    revision: self.revision.get()?,
                    pattern: bar.id,
                    original,
                    offset: TickSpan::new(
                        original.map_or(0, |(_, n)| cell.start.as_u64() - n.start.as_u64()),
                    ),
                    resize: original.is_some_and(|(_, n)| {
                        grid.x(n.end()) - point.x() <= 10.0_f32.min(grid.width * 0.35)
                    }),
                    preview: Some(original.map_or(cell, |(_, tone)| tone)),
                });
            }
            PointerKind::Move if let Some(drag) = &mut self.drag => {
                drag.preview = cell.and_then(|c| drag.proposed(c));
            }
            PointerKind::Release(PointerButton::Primary)
                if let Some(mut drag) = self.drag.take() =>
            {
                cx.release_pointer();
                drag.preview = cell.and_then(|c| drag.proposed(c));
                self.submit(&drag)?;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let ink = p.color(ColorRole::OnSurface);
        let line = p.color(ColorRole::Outline);
        let (Some(g), Ok(bar)) = (self.grid.get(), &self.bar) else {
            let reason = self
                .bar
                .as_ref()
                .err()
                .copied()
                .unwrap_or("Enlarge the Piano Roll");
            return p.text(reason, None, pert_ui::TextStyle::Caption)?.paint(
                p,
                Point::new(8., 8.)?,
                ink,
            );
        };
        let size = p.size();
        for key in LOW.as_u8()..=HIGH.as_u8() {
            let Ok(note) = MidiNote::new(key) else {
                continue;
            };
            let y = g.y(note);
            if matches!(note.pitch_class(), 1 | 3 | 6 | 8 | 10) {
                p.fill_rect(
                    Rect::new(0., y, size.width(), g.height)?,
                    p.color(ColorRole::SurfaceContainer),
                );
            }
            if g.height >= 14. || note.pitch_class() == 0 {
                let label = p.text(&note_name(note), None, pert_ui::TextStyle::Caption)?;
                let top = (y + (g.height - label.size().height()) / 2.)
                    .min(size.height() - label.size().height());
                label.paint(p, Point::new(4., top)?, ink)?;
            }
            p.fill_line(Rect::new(LEFT, y, size.width() - LEFT, 1.)?, line);
        }
        for i in 0..phrase::STEPS {
            let x = LEFT + f32::from(i) * g.width;
            let beat = i % 4 == 0;
            if beat {
                p.text(&(i / 4 + 1).to_string(), None, pert_ui::TextStyle::Caption)?
                    .paint(p, Point::new(x + 3., 2.)?, ink)?;
            }
            p.fill_line(
                Rect::new(x, TOP, if beat { 2. } else { 1. }, size.height() - TOP)?,
                line,
            );
        }
        let preview = self.drag.as_ref().and_then(|d| d.preview);
        for (tone, active) in bar
            .notes
            .iter()
            .filter(|(id, _)| {
                !self
                    .drag
                    .as_ref()
                    .is_some_and(|d| d.original.is_some_and(|(key, _)| key == *id))
            })
            .map(|(_, n)| (*n, false))
            .chain(preview.map(|n| (n, true)))
        {
            let x = g.x(tone.start);
            let end = g.x(tone.end()).min(size.width());
            let y = g.y(tone.pitch);
            let color = p.color(if active {
                ColorRole::Secondary
            } else {
                ColorRole::Primary
            });
            p.draw_shape(
                Rect::new(x + 1., y + 1., end - x - 2., g.height - 2.)?,
                Shape::rounded(Length::new(3.)?),
                ShapeStyle::fill(color),
            )?;
            p.fill_line(
                Rect::new(end - 5., y + 3., 2., g.height - 6.)?,
                p.color(ColorRole::Surface),
            );
        }
        Ok(())
    }
}
