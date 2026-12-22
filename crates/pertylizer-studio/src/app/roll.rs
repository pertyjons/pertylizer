//! One pattern editor for Piano Roll and Tracker. Gestures stay local until release.
mod controls;
pub(super) mod inspector;
pub(super) mod panels;
mod properties;
mod selection;
mod tracker;
mod transform;
use super::{
    Session, SongOwner,
    keyboard::note_name,
    objects::Object,
    phrase::{self, Bar, HIGH, LOW, STEP, Tone},
    preview::Workspace,
    workspace::Editor,
};
use crate::components::interval::{Geometry, IntervalGrid, Zone};
use pert_ui::{RegionLayout, component::*, prelude::*};
use std::collections::BTreeSet;
use synth_core_v2::MidiNote;
use synth_project_v2::{
    authoring::{
        operations::{DeleteEntity, MusicalEdit, PatternTarget, ProjectOperation as Op},
        revision::ProjectRevision,
    },
    identity::{NoteId, PatternId},
    notes::{ClipTick, TickSpan},
};
use synth_project_v2::{notes::NoteVelocity, sampling::UnitValue};

type Selection = Option<(PatternId, std::rc::Rc<BTreeSet<NoteId>>)>;

pub(super) fn view(ui: &Runtime, session: &Session) -> Result<Element, RuntimeError> {
    let nav = &session.nav;
    let selected = nav.objects.pattern()?;
    let message = ui.signal(String::new());
    let owner = session.owner.clone();
    let navigation = nav.clone();
    let feedback = message.clone();
    let inspector = inspector::Inspector::new(ui, session.pattern_tracker.clone())?;
    let next = inspector.clone();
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
        next.pattern(p.id)?;
        feedback.set(String::new())
    })
    .key("new-bar");
    let target = session.instruments.target()?;
    let names = session.instruments.names();
    let name = ReadSignal::combine((&target, &names), |(id, names)| {
        id.and_then(|id| names.get(&id))
            .map_or("Choose an instrument", String::as_str)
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
            "{}/4   ·   {} BPM",
            phrase::BEATS,
            session
                .owner
                .borrow()
                .core
                .snapshot()
                .document()
                .data()
                .transport
                .default_tempo
                .as_f64()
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
        panels::toolbar(Row::new(tools).key("roll-tools"), "roll-actions"),
        nav.objects
            .strip(nav, Workspace::Patterns)?
            .ok_or(RuntimeError::Unmounted)?,
    ])
    .key("roll-header");
    let help = ReadSignal::combine(
        (&message.read_only(), &inspector.tracker.read_only()),
        |(text, tracker)| {
            if *tracker && text.is_empty() {
                "Z S X D C … play · Tab changes voice · Backslash cycles starts · Shift selects a range · Enter applies · Esc cancels".to_owned()
            } else if text.is_empty() {
                "Shift+click or drag to select · Arrows to move · Drag edges to resize · Right-click to remove · Ctrl+wheel to zoom · Home to reset".to_owned()
            } else {
                text.clone()
            }
        },
    )?;
    Ok(panels::viewport(
        RegionLayout::new()
            .fixed()
            .top(header)
            .center(
                panels::layout(
                    ui,
                    session,
                    &inspector,
                    &message,
                    editor(
                        ui,
                        session,
                        selected,
                        message.clone(),
                        "note-editor",
                        inspector.clone(),
                    )?,
                    &panels::Editor::Patterns,
                )?
                .center_min_width(Length::new(GRID_WIDTH + 1.)?)
                .key("patterns-panels"),
            )
            .bottom(Label::new(help).key("roll-help"))
            .key("roll"),
        panels::Editor::Patterns,
        "patterns-viewport",
        inspector.details_open(ui)?,
        inspector.transform.clone(),
    ))
}

pub(super) fn editor(
    ui: &Runtime,
    session: &Session,
    selected: ReadSignal<Option<PatternId>>,
    message: Signal<String>,
    key: &str,
    inspector: inspector::Inspector,
) -> Result<Element, RuntimeError> {
    let (tools, options) = controls::tools(ui, session, &selected, &message, key, &inspector)?;
    let settings = options.tracker.clone();
    let prefix = key.to_owned();
    let entry = pert_ui::Dynamic::new(settings.enabled.read_only(), move |cx, enabled| {
        if *enabled {
            settings
                .tools(cx, &prefix)
                .unwrap_or_else(|e| Label::new(e.to_string()).key("error"))
        } else {
            Row::new(Vec::<Element>::new()).key("closed")
        }
    });
    Ok(RegionLayout::new()
        .fixed()
        .top(
            Column::new([
                panels::toolbar(tools, "grid-actions"),
                entry.key("entry"),
                panels::toolbar(
                    properties::panel(session, &selected, &options, &message, key)?,
                    "note-actions",
                ),
            ])
            .key(format!("{key}-tools")),
        )
        .center(
            ScrollArea::new(Element::new(
                key,
                Roll {
                    inspector,
                    cache: None,
                    tracker: tracker::Tracker::default(),
                    tip: pert_ui::DragTooltip::new(ui),
                    playhead: None,
                    options,
                    snap: STEP,
                    high: HIGH,
                    low: LOW,
                    lane: false,
                    level: None,
                    ghosts: vec![],
                    originals: vec![],
                    center: std::cell::Cell::new(None),
                    owner: session.owner.clone(),
                    selected,
                    revision: session.nav.objects.revision(),
                    message,
                    grid: IntervalGrid::default(),
                    bar: Err("Choose a pattern or use Patterns → New bar"),
                    drag: None,
                    marked: BTreeSet::new(),
                    band: None,
                    key: None,
                    audition: session.audition.clone(),
                    target: session.instruments.target()?,
                },
            ))
            .key(format!("{key}-viewport")),
        )
        .key(format!("{key}-panel")))
}

const GRID_WIDTH: f32 = 240.;
const GRID_HEIGHT: f32 = TOP + 13. * 5.;
pub(super) const LEFT: f32 = 68.;
pub(super) const TOP: f32 = crate::components::interval::HEADER;

fn step(tick: ClipTick) -> f64 {
    tick.as_u64() as f64 / STEP.as_u64() as f64
}

fn tone_at(grid: Geometry, at: Point, high: MidiNote, snap: TickSpan) -> Option<Tone> {
    let (_, row) = grid.cell(at)?;
    // Round down to the containing tick. The grid spans at most u32::MAX columns.
    let tick = (grid.column(at.x()) * STEP.as_u64() as f64).floor() as u64;
    Some(Tone {
        start: ClipTick::new(tick / snap.as_u64() * snap.as_u64()),
        pitch: MidiNote::new(high.as_u8().checked_sub(u8::try_from(row).ok()?)?).ok()?,
        length: snap,
        velocity: NoteVelocity::new(UnitValue::MAX),
    })
}

fn hit(bar: &Bar, cell: Tone) -> Option<(NoteId, Tone)> {
    bar.notes
        .iter()
        .copied()
        .find(|(_, n)| n.pitch == cell.pitch && n.start <= cell.start && cell.start < n.end())
}

fn note_box(g: Geometry, tone: Tone, high: MidiNote) -> Result<Rect, pert_ui::GeometryError> {
    let x = g.x(step(tone.start));
    Rect::new(
        x,
        g.y(high.as_u8() - tone.pitch.as_u8()),
        (g.x(step(tone.end())) - x).max(1.),
        g.height,
    )
}
struct Drag {
    revision: ProjectRevision,
    pattern: PatternId,
    original: Option<(NoteId, Tone)>,

    zone: Zone,
    anchor: Tone,
    geometry: Geometry,
    preview: Option<Tone>,
}
impl Drag {
    fn proposed(&self, cell: Tone) -> Option<Tone> {
        let Some((_, tone)) = self.original else {
            let start = self.anchor.start.min(cell.start);
            let end = self.anchor.end().max(cell.end());
            return Some(Tone {
                start,
                length: TickSpan::new(end.as_u64() - start.as_u64()),
                pitch: self.anchor.pitch,
                velocity: self.anchor.velocity,
            });
        };
        if self.anchor.start == cell.start
            && (self.zone != Zone::Body || cell.pitch == self.anchor.pitch)
        {
            return Some(tone);
        }
        if self.zone == Zone::Start {
            let length = tone
                .end()
                .as_u64()
                .saturating_sub(cell.start.as_u64())
                .max(cell.length.as_u64())
                .min(tone.end().as_u64());
            Some(Tone {
                start: ClipTick::new(tone.end().as_u64() - length),
                length: TickSpan::new(length),
                ..tone
            })
        } else if self.zone == Zone::End {
            let length = cell
                .end()
                .as_u64()
                .saturating_sub(tone.start.as_u64())
                .max(cell.length.as_u64());
            Some(Tone {
                length: TickSpan::new(length),
                ..tone
            })
        } else {
            Some(Tone {
                start: ClipTick::new(
                    tone.start
                        .as_u64()
                        .checked_add(cell.start.as_u64())?
                        .checked_sub(self.anchor.start.as_u64())?,
                ),
                pitch: cell.pitch,
                ..tone
            })
        }
    }
}

#[derive(PartialEq)]
struct Inputs {
    tracker: bool,
    spacing: Option<TickSpan>,
    compact: bool,
    hex: bool,
    draft: Option<std::rc::Rc<transform::Draft>>,
    revision: ProjectRevision,
    selected: Option<PatternId>,
    wide: bool,
    poly: bool,
    lane: bool,
    snap: TickSpan,
    ghosts: bool,
    source: Option<PatternId>,
    color: ColorRole,
    opacity: u8,
    reference: Option<synth_project_v2::identity::PlacementId>,
}
struct Roll {
    tracker: tracker::Tracker,
    inspector: inspector::Inspector,
    tip: pert_ui::DragTooltip,
    playhead: Option<ClipTick>,
    cache: Option<Inputs>,
    options: controls::Options,
    snap: TickSpan,
    high: MidiNote,
    low: MidiNote,
    lane: bool,
    level: Option<(NoteId, NoteVelocity, Geometry, ProjectRevision)>,
    ghosts: Vec<Tone>,
    originals: Vec<Tone>,
    center: std::cell::Cell<Option<usize>>,
    owner: SongOwner,
    selected: ReadSignal<Option<PatternId>>,
    revision: ReadSignal<ProjectRevision>,
    message: Signal<String>,
    grid: IntervalGrid,
    bar: Result<Bar, &'static str>,
    drag: Option<Drag>,
    marked: BTreeSet<NoteId>,
    band: Option<(Point, Point, Geometry)>,
    audition: std::rc::Rc<super::audition::Controller>,
    target: ReadSignal<Option<synth_project_v2::identity::InstrumentId>>,
    key: Option<MidiNote>,
}
impl Roll {
    fn apply(&self, op: Op) -> Result<(), RuntimeError> {
        let result = self.owner.borrow_mut().apply(op);
        self.message
            .set(result.err().map_or_else(String::new, |e| e.to_string()))
    }
    fn show_tip(&mut self, cx: &EventContext, at: Option<Point>) -> Result<(), RuntimeError> {
        if let (Some(at), Ok(bar)) = (at, &self.bar) {
            let value = if let Some((note, v, _, _)) = self.level {
                bar.notes
                    .iter()
                    .find(|(id, _)| *id == note)
                    .map(|(_, n)| Tone { velocity: v, ..*n })
            } else {
                self.drag.as_ref().and_then(|d| d.preview)
            };
            if let Some(n) = value {
                let velocity = (n.velocity.as_unit().as_normalized().as_f32() * 127.).round();
                let title = format!(
                    "{}  ·  MIDI {}  ·  Velocity {velocity}",
                    note_name(n.pitch),
                    n.pitch.as_u8()
                );
                let detail = phrase::interval_label(TickSpan::new(n.start.as_u64()), n.length);
                return self.tip.show(cx, at, format!("{title}\n{detail}"));
            }
        }
        self.tip.finish(cx);
        Ok(())
    }

    fn submit(&mut self, drag: &Drag) -> Result<(), RuntimeError> {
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
        if (drag.original.is_none() || drag.zone != Zone::Body)
            && let Err(reason) = bar.check(tone, drag.original.map(|(id, _)| id))
        {
            return self.message.set(reason.into());
        }
        let pattern = PatternTarget::Existing(drag.pattern);

        match drag.original {
            Some((_, old)) if tone == old => Ok(()),
            Some((_, old)) if drag.zone == Zone::Body => self.translate(
                bar,
                i64::try_from(tone.start.as_u64()).map_err(pert_ui::ApplicationError::new)?
                    - i64::try_from(old.start.as_u64()).map_err(pert_ui::ApplicationError::new)?,
                i16::from(tone.pitch.as_u8()) - i16::from(old.pitch.as_u8()),
            ),
            Some((note, _)) => self.apply(Op::Musical(MusicalEdit::ReplaceNote {
                pattern,
                note,
                draft: bar
                    .replacement(note, tone)
                    .map_err(|e| crate::document::app_error(e.into()))?,
            })),
            None => self.insert(&[tone], drag.pattern, drag.revision),
        }
    }
}

impl Component for Roll {
    fn take_children(&mut self) -> Vec<Element> {
        vec![self.tip.panel()]
    }
    fn child_surface(&self, key: &str) -> Option<SurfaceKind> {
        (key == "drag-tip").then_some(SurfaceKind::Tooltip)
    }
    fn child_visible(&self, _: &str) -> bool {
        self.tip.is_visible()
    }
    fn dismiss_surface(
        &mut self,
        cx: &mut EventContext,
        why: SurfaceDismissal,
    ) -> Result<(), RuntimeError> {
        if why == SurfaceDismissal::Escape {
            self.cancel_input(cx);
        } else {
            self.tip.dismiss(cx);
        }
        Ok(())
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let revision = cx.read(&self.revision)?;
        let selected = cx.read(&self.selected)?;
        let wide = cx.read(&self.options.wide)?;
        let poly = cx.read(&self.options.poly)?;
        let snap = cx.read(&self.options.snap)?;
        let lane = cx.read(&self.options.velocities)?;
        let ghosts = cx.read(&self.options.ghosts)?;
        let settings = &self.inspector.ghosts;
        let source = cx.read(&settings.source.read_only())?;
        let color = cx.read(&settings.color.read_only())?;
        let opacity = u8::try_from(cx.read(&settings.opacity.read_only())?)
            .map_err(pert_ui::ApplicationError::new)?;
        let reference = cx.read(&self.options.reference)?;
        let tracker = cx.read(&self.options.tracker.enabled.read_only())?;
        let spacing = cx.read(&self.options.tracker.spacing.read_only())?;
        let compact = cx.read(&self.options.tracker.compact.read_only())?;
        let hex = cx.read(&self.options.tracker.hex.read_only())?;
        self.tracker.hex = hex;
        let show_map = cx.read_paint(&self.options.tracker.map.read_only())?;
        self.tracker.show_map = show_map;
        self.grid.corner_map = show_map;
        let switched = self.tracker.enabled != tracker;
        self.tracker.enabled = tracker;
        self.tracker.compact = compact;
        self.playback(cx, selected, reference)?;
        let selection = cx.read(&self.inspector.selection.read_only())?;
        if self.drag.is_none()
            && self.band.is_none()
            && self.level.is_none()
            && let Ok(bar) = &self.bar
            && selected == Some(bar.id)
        {
            let ids = selection
                .as_ref()
                .filter(|(pattern, _)| *pattern == bar.id)
                .map(|(_, ids)| ids.as_ref());
            if ids.map_or(!self.marked.is_empty(), |ids| ids != &self.marked) {
                self.marked = ids.cloned().unwrap_or_default();
                if tracker {
                    self.tracker.select(bar, &self.marked);
                }
                if let Some((_, tone)) = bar.notes.iter().find(|(id, _)| self.marked.contains(id)) {
                    self.grid.reveal(step(tone.start))?;
                    if self.high != HIGH {
                        self.center.set(Some(usize::from(
                            self.high
                                .as_u8()
                                .saturating_sub(tone.pitch.as_u8())
                                .saturating_sub(6),
                        )));
                    }
                }
                cx.notifier().request();
                cx.request_layout();
            }
        }
        let draft = self.read_draft(cx, revision, selected, poly)?;
        let inputs = Inputs {
            tracker,
            spacing,
            compact,
            hex,
            draft: draft.clone(),
            revision,
            selected,
            wide,
            poly,
            snap,
            lane,
            ghosts,
            source,
            color,
            opacity,
            reference,
        };
        if self.cache.as_ref() == Some(&inputs) {
            return Ok(());
        }
        self.cache = Some(inputs);
        self.snap = snap;
        self.lane = lane || draft.as_ref().is_some_and(|d| d.velocity);
        let changed_pattern = self.bar.as_ref().ok().map(|b| b.id) != selected;
        if changed_pattern {
            self.marked.clear();
            cx.notifier().request();
        }
        let mut cancel = switched
            || changed_pattern
            || self.band.is_some()
            || self
                .drag
                .as_ref()
                .is_some_and(|d| d.revision != revision || Some(d.pattern) != selected)
            || self
                .level
                .is_some_and(|(_, _, _, rev)| rev != revision || !lane);
        self.bar = selected
            .ok_or("Choose a pattern or use Patterns → New bar")
            .and_then(|id| Bar::grid(&self.owner.borrow().core.snapshot(), id));
        self.ghosts.clear();
        self.originals.clear();
        if let Ok(bar) = &mut self.bar {
            bar.poly |= poly;
            if ghosts {
                let snapshot = self.owner.borrow().core.snapshot();
                match source {
                    None => self.ghosts = controls::ghosts(&snapshot, bar, reference),
                    Some(id) if id != bar.id => {
                        if let Ok(other) = Bar::grid(&snapshot, id) {
                            self.ghosts.extend(
                                other
                                    .notes
                                    .into_iter()
                                    .map(|(_, n)| n)
                                    .take_while(|n| n.start.as_u64() < bar.length.as_u64())
                                    .take(controls::MAX_GHOSTS)
                                    .map(|n| Tone {
                                        length: TickSpan::new(
                                            n.length
                                                .as_u64()
                                                .min(bar.length.as_u64() - n.start.as_u64()),
                                        ),
                                        ..n
                                    }),
                            );
                        }
                    }
                    Some(_) => {}
                }
            }
            if let Some(draft) = &draft {
                draft.render(bar, &mut self.originals);
            }
            if tracker {
                self.tracker
                    .refresh(bar, spacing, changed_pattern, switched, &self.marked);
            }
            let full = wide
                || bar
                    .notes
                    .iter()
                    .any(|(_, t)| !(LOW..=HIGH).contains(&t.pitch));
            let high = if full {
                MidiNote::new(127).map_err(pert_ui::ApplicationError::new)?
            } else {
                HIGH
            };
            let range_changed = self.high != high;
            if range_changed {
                self.high = high;
                self.low = if full {
                    MidiNote::new(0).map_err(pert_ui::ApplicationError::new)?
                } else {
                    LOW
                };
                cancel = true;
            }
            if range_changed || draft.is_some() && full {
                let pitch = bar
                    .notes
                    .iter()
                    .find(|(id, _)| self.marked.contains(id))
                    .or_else(|| bar.notes.first())
                    .map_or(LOW, |(_, n)| n.pitch);
                self.center.set(Some(usize::from(
                    high.as_u8().saturating_sub(pitch.as_u8()).saturating_sub(6),
                )));
            }
        }
        cx.request_layout();
        if cancel || self.bar.is_err() {
            // UpdateContext releases capture without calling our input hooks.
            self.input_reset();
            cx.cancel_input();
        }
        let count = self.marked.len();
        self.marked.retain(|id| {
            self.bar
                .as_ref()
                .is_ok_and(|b| b.notes.iter().any(|(n, _)| n == id))
        });
        if count != self.marked.len() {
            cx.notifier().request();
        }
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, space: Constraints) -> Result<Size, RuntimeError> {
        // Keep all thirteen default pitches reachable at the grid's five-pixel row minimum.
        let lane = if self.lane { controls::LANE } else { 0. };
        Ok(Size::new(
            space.width().unwrap_or(560.),
            GRID_HEIGHT + lane,
        )?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        self.tracker
            .resize(size, pert_ui::ScrollbarMetrics::read(cx.measurement()));
        let body = if size.width() > GRID_WIDTH
            && size.height() > TOP + 48. + if self.lane { controls::LANE } else { 0. }
        {
            Some(Rect::new(
                LEFT,
                TOP,
                size.width() - LEFT,
                size.height() - TOP - if self.lane { controls::LANE } else { 0. },
            )?)
        } else {
            None
        };
        let columns = self.bar.as_ref().map_or(u64::from(phrase::STEPS), |b| {
            b.length.as_u64().div_ceil(STEP.as_u64())
        });
        self.grid.sheet(
            body,
            u32::try_from(columns).map_err(pert_ui::ApplicationError::new)?,
            u32::from(self.high.as_u8() - self.low.as_u8() + 1),
            if self.high == HIGH { 5. } else { 16. },
            u32::from(phrase::STEPS),
        )?;
        if let Some(row) = self.center.take() {
            self.grid.scroll_row(row)?;
        }
        self.tip.arrange(cx, 0, size)
    }
    fn cursor(&self, at: Point) -> Option<CursorIcon> {
        if self.tracker.enabled {
            return None;
        }
        if self.grid.panning() {
            return Some(CursorIcon::Grabbing);
        }
        let g = self.grid.get()?;
        if self.grid.corner_map && g.corner_contains(at) {
            return Some(CursorIcon::Move);
        }
        let zone = if let Some(drag) = &self.drag {
            drag.zone
        } else {
            let (_, tone) = hit(
                self.bar.as_ref().ok()?,
                tone_at(g, at, self.high, TickSpan::new(1))?,
            )?;
            g.zone(at, step(tone.start), step(tone.end()))
        };
        Some(if zone == Zone::Body {
            CursorIcon::Move
        } else {
            CursorIcon::ResizeHorizontal
        })
    }
    fn focusable(&self) -> bool {
        true
    }
    fn input_reset(&mut self) {
        self.tip.reset();
        if self.tracker.pending.is_some() {
            self.audition.release_monitor();
        }
        self.tracker.cancel();
        if self.key.take().is_some() && self.audition.held().is_some() {
            self.audition.cancel_keyboard();
        }
        self.level = None;
        self.band = None;
        self.grid.reset_input();
        self.drag = None;
    }
    fn cancel_input(&mut self, cx: &mut EventContext) {
        self.tip.finish(cx);
        self.input_reset();
        cx.release_pointer();
        cx.invalidate(Invalidation::Paint);
    }
    fn unmounted(&mut self) {
        self.input_reset();
    }
    fn focus_lost(&mut self, cx: &mut EventContext) -> Result<(), RuntimeError> {
        self.cancel_input(cx);
        Ok(())
    }
    fn deliver_notifications(&mut self, _: &mut EventContext) -> Result<(), RuntimeError> {
        self.publish_single_note()?;
        self.sync_transform()
    }
    fn tab_navigation(
        &mut self,
        cx: &mut EventContext,
        direction: pert_ui::FocusDirection,
        _: KeyTransition,
    ) -> Result<InputOutcome, RuntimeError> {
        if self.tracker.enabled
            && self.bar.is_ok()
            && self.inspector.transform.draft.get()?.is_none()
        {
            self.tracker_tab(cx, direction)
        } else {
            Ok(InputOutcome::Ignored)
        }
    }

    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        keyboard: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        if self.tracker.enabled
            && self.inspector.transform.draft.get()?.is_none()
            && let Some(result) = self.tracker_key(cx, event, keyboard)?
        {
            return Ok(result);
        }
        if event.transition != KeyTransition::Pressed {
            return Ok(InputOutcome::Ignored);
        }
        let key = keyboard.control_key(event);
        if self.inspector.transform.draft.get()?.is_some() {
            if key == KeyCode::Escape {
                self.inspector.transform.cancel()?;
                return Ok(InputOutcome::Handled);
            }
            // Let workspace shortcuts such as Undo reach the command router.
            return Ok(InputOutcome::Ignored);
        }
        if self.level.is_some() || self.drag.is_some() || self.band.is_some() || self.key.is_some()
        {
            if key == KeyCode::Escape {
                self.cancel_input(cx);
            }
            return Ok(InputOutcome::Handled);
        }
        if self.bar.is_err() {
            return Ok(InputOutcome::Ignored);
        }
        let Some(bar) = self.bar.as_ref().ok().filter(|_| !self.grid.panning()) else {
            return self.grid.key(cx, key);
        };
        if key == KeyCode::KeyA && keyboard.modifiers().primary() {
            self.marked = bar.notes.iter().map(|(id, _)| *id).collect();
        } else if !self.marked.is_empty() && self.selected.get()? == Some(bar.id) {
            let ticks =
                i64::try_from(self.snap.as_u64()).map_err(pert_ui::ApplicationError::new)?;
            match key {
                KeyCode::Delete => {
                    self.batch(
                        self.marked
                            .iter()
                            .map(|note| {
                                Op::Delete(DeleteEntity::Note {
                                    pattern: bar.id,
                                    note: *note,
                                })
                            })
                            .collect(),
                    )?;
                    if self.message.get()?.is_empty() {
                        self.marked.clear();
                    }
                }
                KeyCode::ArrowLeft => self.translate(bar, -ticks, 0)?,
                KeyCode::ArrowRight => self.translate(bar, ticks, 0)?,
                KeyCode::ArrowUp => self.translate(bar, 0, 1)?,
                KeyCode::ArrowDown => self.translate(bar, 0, -1)?,
                KeyCode::Escape => self.marked.clear(),
                _ => return self.grid.key(cx, key),
            }
        } else {
            return self.grid.key(cx, key);
        }
        self.publish_selection()?;
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        if self.inspector.transform.draft.get()?.is_some()
            && matches!(event.kind(), PointerKind::Press(_))
        {
            self.inspector.transform.cancel()?;
            return Ok(InputOutcome::Handled);
        }
        if self.tracker.enabled {
            return self.tracker_pointer(cx, event);
        }
        if self.velocity_input(cx, event)? {
            self.show_tip(cx, cx.to_local(event.position()))?;
            return Ok(InputOutcome::Handled);
        }
        if self.key.is_some() {
            if event.kind() == PointerKind::Release(PointerButton::Primary) {
                self.key = None;
                cx.release_pointer();
                self.audition.pointer_up()?;
                cx.invalidate(Invalidation::Paint);
            }
            return Ok(InputOutcome::Handled);
        }
        if let Some((origin, _, g)) = self.band {
            if Some(g) != self.grid.get() {
                self.cancel_input(cx);
            } else if let Some(at) = cx.to_local(event.position()) {
                self.band = Some((origin, at, g));
                if event.kind() == PointerKind::Release(PointerButton::Primary) {
                    self.band = None;
                    cx.release_pointer();
                    if !event.is_outside()
                        && let Ok(bar) = &self.bar
                    {
                        let area = Rect::from_corners(origin, at)?.intersection(g.body);
                        for (id, tone) in &bar.notes {
                            if note_box(g, *tone, self.high)?.intersects(area) {
                                self.marked.insert(*id);
                            }
                        }
                    }
                }
            }
            self.publish_selection()?;
            cx.invalidate(Invalidation::Paint);
            return Ok(InputOutcome::Handled);
        }
        if self.bar.is_ok()
            && self.drag.is_none()
            && self
                .grid
                .navigate(cx, event, &self.options.follow, |column| {
                    if let Ok(bar) = &self.bar {
                        // Round down to the containing tick. The grid spans at most u32::MAX columns.
                        let tick = ClipTick::new((column * STEP.as_u64() as f64).floor() as u64);
                        if tick.as_u64() < bar.length.as_u64()
                            && !self.audition.seek_loop(bar.id, tick)?
                        {
                            self.message.set("Start this pattern loop to seek".into())?;
                        }
                    }
                    Ok(())
                })?
        {
            return Ok(InputOutcome::Handled);
        }
        if self
            .drag
            .as_ref()
            .is_some_and(|d| Some(d.geometry) != self.grid.get())
        {
            self.cancel_input(cx);
            return Ok(InputOutcome::Handled);
        }
        let local = cx
            .to_local(event.position())
            .filter(|_| !event.is_outside());
        let cell = self
            .grid
            .get()
            .and_then(|g| local.and_then(|p| tone_at(g, p, self.high, self.snap)));
        match event.kind() {
            PointerKind::Press(button @ (PointerButton::Primary | PointerButton::Secondary))
                if self.drag.is_none() =>
            {
                if button == PointerButton::Primary
                    && let (Some(at), Some(g)) = (local, self.grid.get())
                    && at.x() >= 0.
                    && at.x() < LEFT
                    && self.bar.is_ok()
                    && let Some((_, row)) = g.cell(Point::new(LEFT, at.y())?)
                    && let Ok(note) = MidiNote::new(
                        self.high.as_u8()
                            - u8::try_from(row).map_err(pert_ui::ApplicationError::new)?,
                    )
                    && let Some(instrument) = self.target.get()?
                    && self.audition.held().is_none()
                {
                    cx.capture_pointer()?;
                    if self.audition.press(instrument, note)? {
                        self.key = Some(note);
                    } else {
                        cx.release_pointer();
                    }
                    cx.invalidate(Invalidation::Paint);
                    return Ok(InputOutcome::Handled);
                }
                let (Some(point), Some(cell), Some(grid), Ok(bar)) =
                    (local, cell, self.grid.get(), &self.bar)
                else {
                    return Ok(InputOutcome::Ignored);
                };
                if self.selected.get()? != Some(bar.id) {
                    return Ok(InputOutcome::Ignored);
                }
                let original =
                    tone_at(grid, point, self.high, TickSpan::new(1)).and_then(|raw| hit(bar, raw));
                if button == PointerButton::Secondary {
                    if let Some((note, _)) = original {
                        self.apply(Op::Delete(DeleteEntity::Note {
                            pattern: bar.id,
                            note,
                        }))?;
                    }
                    return Ok(InputOutcome::Handled);
                }
                if cx.modifiers().shift {
                    if let Some((id, _)) = original {
                        if !self.marked.remove(&id) {
                            self.marked.insert(id);
                        }
                    } else {
                        cx.capture_pointer()?;
                        self.band = Some((point, point, grid));
                    }
                    self.publish_selection()?;
                    cx.invalidate(Invalidation::Paint);
                    return Ok(InputOutcome::Handled);
                }
                cx.capture_pointer()?;
                self.message.set(String::new())?;
                if !original.is_some_and(|(id, _)| self.marked.contains(&id)) {
                    self.marked = original.map(|(id, _)| id).into_iter().collect();
                }
                self.drag = Some(Drag {
                    revision: self.revision.get()?,
                    pattern: bar.id,
                    original,

                    zone: original.map_or(Zone::Body, |(_, n)| {
                        grid.zone(point, step(n.start), step(n.end()))
                    }),
                    anchor: cell,
                    geometry: grid,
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
                self.tip.finish(cx);
                self.submit(&drag)?;
            }
            _ => return Ok(InputOutcome::Ignored),
        }
        self.show_tip(cx, local)?;
        self.publish_selection()?;
        cx.invalidate(Invalidation::Paint);
        Ok(InputOutcome::Handled)
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        if self.tracker.enabled
            && let Ok(bar) = &self.bar
        {
            return self.paint_tracker(p, bar);
        }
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
        self.paint_lane(p, g, bar)?;
        g.ruler(p, |i| {
            if i % 4 == 0 {
                (i / 4 + 1).to_string()
            } else if g.width() >= 46. {
                format!("{}.{}", i / 4 + 1, i % 4 + 1)
            } else {
                String::new()
            }
        })?;
        let map_color = p.color(ColorRole::Secondary);
        let spans = || {
            bar.notes
                .iter()
                .filter(|(_, n)| (self.low..=self.high).contains(&n.pitch))
                .map(|(id, n)| crate::components::interval::Span {
                    row: u32::from(self.high.as_u8() - n.pitch.as_u8()),
                    start: step(n.start),
                    end: step(n.end()),
                    color: map_color,
                    selected: self.marked.contains(id),
                })
        };
        g.overview(p, spans(), self.playhead.map(step))?;
        let mut active_keys = [false; 128];
        if let Some(at) = self.playhead {
            for (_, n) in bar.notes.iter().take_while(|(_, n)| n.start <= at) {
                if at < n.end() && n.velocity.as_unit() != UnitValue::MIN {
                    active_keys[usize::from(n.pitch.as_u8())] = true;
                }
            }
        }
        p.with_clip(
            Rect::new(0., TOP, size.width(), g.body.height())?,
            |p| -> Result<(), DrawError> {
                for key in self.low.as_u8()..=self.high.as_u8() {
                    let Ok(note) = MidiNote::new(key) else {
                        continue;
                    };
                    let y = g.y(self.high.as_u8() - note.as_u8());
                    if matches!(note.pitch_class(), 1 | 3 | 6 | 8 | 10) {
                        p.fill_rect(
                            Rect::new(0., y, size.width(), g.height)?,
                            p.color(ColorRole::SurfaceContainer),
                        );
                    }
                    let black = matches!(note.pitch_class(), 1 | 3 | 6 | 8 | 10);
                    let key_width = if black { LEFT * 0.78 } else { LEFT - 1. };
                    let sounding = self.key == Some(note) || active_keys[usize::from(note.as_u8())];
                    let key_color = if sounding {
                        ColorRole::Primary
                    } else if black {
                        ColorRole::OnSurface
                    } else {
                        ColorRole::SurfaceContainer
                    };
                    p.fill_rect(
                        Rect::new(0., y, key_width, g.height - 1.)?,
                        p.color(key_color),
                    );
                    if g.height >= 14. || note.pitch_class() == 0 {
                        let label = p.text(&note_name(note), None, pert_ui::TextStyle::Caption)?;
                        let top = y + (g.height - label.size().height()) / 2.;
                        label.paint(
                            p,
                            Point::new(4., top)?,
                            if sounding {
                                p.color(ColorRole::OnPrimary)
                            } else if black {
                                p.color(ColorRole::Surface)
                            } else {
                                ink
                            },
                        )?;
                    }
                    p.fill_line(Rect::new(LEFT, y, size.width() - LEFT, 1.)?, line);
                }
                Ok(())
            },
        )?;
        p.with_clip(g.body, |p| -> Result<(), DrawError> {
            for i in g.divisions() {
                let x = g.x(f64::from(i));
                let beat = i % 4 == 0;
                p.fill_line(
                    Rect::new(x, TOP, if beat { 2. } else { 1. }, size.height() - TOP)?,
                    line,
                );
            }
            let unit = self.snap.as_u64();
            let gap = g.width() * unit as f32 / STEP.as_u64() as f32;
            if gap >= 4. {
                let start = u64::from(g.visible_columns().start) * STEP.as_u64() / unit;
                let end = u64::from(g.visible_columns().end) * STEP.as_u64() / unit;
                for i in start..=end {
                    p.fill_line(
                        Rect::new(g.x(step(ClipTick::new(i * unit))), TOP, 1., g.body.height())?,
                        p.color(ColorRole::Primary).scale_alpha(0.35)?,
                    );
                }
            }
            if let Some(inputs) = &self.cache {
                let color = p
                    .color(inputs.color)
                    .scale_alpha(f32::from(inputs.opacity) / 100.)?;
                for n in &self.ghosts {
                    if (self.low..=self.high).contains(&n.pitch) {
                        p.fill_rect(note_box(g, *n, self.high)?.inset(Length::from(1)), color);
                    }
                }
            }
            for n in &self.originals {
                if (self.low..=self.high).contains(&n.pitch) {
                    p.fill_rect(
                        note_box(g, *n, self.high)?.inset(Length::from(1)),
                        ink.scale_alpha(0.20)?,
                    );
                }
            }
            let mut preview = Vec::new();
            if let Some(d) = &self.drag
                && let Some(tone) = d.preview
            {
                if let Some((_, old)) = d.original
                    && d.zone == Zone::Body
                {
                    let dt = i64::try_from(tone.start.as_u64())
                        .ok()
                        .zip(i64::try_from(old.start.as_u64()).ok())
                        .map(|(a, b)| a - b);
                    if let Some(dt) = dt
                        && let Some(group) = self.shifted(
                            bar,
                            dt,
                            i16::from(tone.pitch.as_u8()) - i16::from(old.pitch.as_u8()),
                        )
                        && group.iter().all(|(_, t)| {
                            (self.low..=self.high).contains(&t.pitch)
                                && t.end().as_u64() <= bar.length.as_u64()
                        })
                    {
                        preview.extend(group.into_iter().map(|(_, n)| n));
                    }
                } else {
                    preview.push(tone);
                }
            }
            let show_original = preview.is_empty();
            for (tone, active) in bar
                .notes
                .iter()
                .filter(|(id, _)| {
                    show_original
                        || !self.drag.as_ref().is_some_and(|d| {
                            d.original.is_some_and(|(key, _)| {
                                key == *id || (d.zone == Zone::Body && self.marked.contains(id))
                            })
                        })
                })
                .map(|(id, n)| (*n, self.marked.contains(id)))
                .chain(preview.into_iter().map(|n| (n, true)))
                .filter(|(tone, _)| (self.low..=self.high).contains(&tone.pitch))
            {
                let x = g.x(step(tone.start));
                let end = g.x(step(tone.end()));
                let y = g.y(self.high.as_u8() - tone.pitch.as_u8());
                let color = p.color(
                    if self.playhead.is_some_and(|at| {
                        tone.start <= at
                            && at < tone.end()
                            && tone.velocity.as_unit() != UnitValue::MIN
                    }) {
                        ColorRole::OnSurface
                    } else if active {
                        ColorRole::Secondary
                    } else {
                        ColorRole::Primary
                    },
                );
                p.draw_shape(
                    Rect::new(x, y, (end - x).max(3.), g.height)?.inset(Length::new(1.)?),
                    Shape::rounded(Length::new(3.)?),
                    ShapeStyle::fill(color),
                )?;
                if end - x < 12. || g.height < 8. {
                    continue;
                }
                for edge in [x + 3., end - 5.] {
                    p.fill_line(
                        Rect::new(edge, y + 3., 2., g.height - 6.)?,
                        p.color(ColorRole::Surface),
                    );
                }
            }
            if let Some(tick) = self.playhead {
                p.fill_line(Rect::new(g.x(step(tick)), TOP, 2., g.body.height())?, ink);
            }
            if let Some((start, end, _)) = self.band {
                let color = p.color(ColorRole::Primary);
                p.draw_shape(
                    Rect::from_corners(start, end)?,
                    Shape::RECTANGLE,
                    ShapeStyle::fill(color.scale_alpha(0.14)?).with_border(Length::from(1), color),
                )?;
            }
            Ok(())
        })?;
        if self.grid.corner_map {
            g.paint_corner(p, spans(), self.playhead.map(step))?;
        }
        Ok(())
    }
}
