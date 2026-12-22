//! A bar-aligned view of bound instrument tracks and native pattern references.
mod drag;
mod drop;
mod edit;
use super::{
    Session, SongOwner,
    objects::{Browser, Object},
    phrase::{BAR, Bar, HIGH, LOW},
    preview::Workspace,
    roll,
    workspace::Editor,
};
use crate::components::interval::IntervalGrid;
pub(super) use drag::replace;
pub(crate) use edit::lab;
pub(super) use edit::regular_meter;
use edit::{Mode, Slot};
use pert_ui::{RegionLayout, component::*, prelude::*};
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use synth_project_v2::{
    authoring::{
        operations::{DeleteEntity, ProjectOperation as Op},
        revision::ProjectRevision,
    },
    automation::SongTick,
    identity::{PatternId, PlacementId, TrackId},
    notes::TickSpan,
    timeline::{LoopMode, PatternPlacement, Placement},
};

const COLUMNS: u32 = 4;
const ROWS: u8 = 4;

const TRACK_HEIGHT: f32 = 36.;
pub(super) const TIMELINE_HEIGHT: f32 = TOP + 2. * TRACK_HEIGHT;
pub(super) const TIMELINE_WIDTH: f32 = LEFT + 240.;
pub(super) const LEFT: f32 = 145.;
pub(super) const TOP: f32 = crate::components::interval::HEADER;

fn bars(ticks: u64) -> f64 {
    ticks as f64 / BAR.as_u64() as f64
}
pub(super) fn view(ui: &Runtime, session: &Session) -> Result<Element, RuntimeError> {
    let nav = &session.nav;
    let message = ui.signal(String::new());
    let copy = ui.signal(false);
    let start = ui.signal(0i32);
    let grid = IntervalGrid::default();
    let observed = grid.observer();
    let offset = ui.signal(0usize);
    let follow = ui.signal(false);
    let patterns = ui.signal(false);
    let mut tools = vec![
        pert_ui::Toggle::new(follow.clone(), "Follow").key("follow-song"),
        pert_ui::Toggle::new(patterns.clone(), "Follow clips").key("follow-clips"),
    ];
    for (forward, label, key) in [(false, "Earlier", "earlier"), (true, "Later", "later")] {
        let at = start.clone();
        let tracking = follow.clone();
        let feedback = message.clone();
        tools.push(
            Button::new(label, move |_| {
                tracking.set(false)?;
                let delta = if forward { 1 } else { -1 };
                at.set(at.get()?.saturating_add(delta))?;
                feedback.set(String::new())
            })
            .key(key),
        );
    }
    let owner = session.owner.clone();
    let page = offset.clone();
    tools.push(
        Button::new("More tracks", move |_| {
            let next = page.get()? + usize::from(ROWS);
            page.set(
                if next < edit::tracks(&owner.borrow().core.snapshot()).count() {
                    next
                } else {
                    0
                },
            )
        })
        .key("more-tracks"),
    );
    let owner = session.owner.clone();
    let target = session.instruments.target()?;
    let feedback = message.clone();
    let page = offset.clone();
    tools.push(
        Button::new("Add track", move |_| {
            let Some(id) = target.get()? else {
                return feedback.set("Choose a keyboard instrument".into());
            };
            let snapshot = owner.borrow().core.snapshot();
            if let Err(e) =
                edit::add_track(&snapshot, id).and_then(|op| owner.borrow_mut().apply(op))
            {
                return feedback.set(e.to_string());
            }
            let count = edit::tracks(&snapshot).count();
            page.set(count / usize::from(ROWS) * usize::from(ROWS))?;
            feedback.set(format!("Added track for instrument {}", id.as_u64()))
        })
        .key("add-track"),
    );
    let owner = session.owner.clone();
    let browser = nav.objects.clone();
    let feedback = message.clone();
    tools.push(
        Button::new("Remove placement", move |_| {
            let Some(Object::Placement(id)) = browser.current(Workspace::Arrangement)? else {
                return feedback.set("Select a placement first".into());
            };
            let snapshot = owner.borrow().core.snapshot();
            let visible = edit::regular_meter(&snapshot)
                && observed.get().is_some_and(|g| {
                    let data = snapshot.document().data();
                    data.placements.iter().any(|entry| {
                        let Placement::Pattern(p) = entry else {
                            return false;
                        };
                        if p.id != id {
                            return false;
                        }
                        let length = p
                            .length_override
                            .map(TickSpan::as_u64)
                            .or_else(|| {
                                data.patterns
                                    .iter()
                                    .find(|item| item.id == p.pattern)
                                    .map(|p| p.length.as_u64())
                            })
                            .unwrap_or(0);
                        g.x(bars(p.start.as_u64())) < LEFT + g.body.width()
                            && g.x(bars(p.start.as_u64().saturating_add(length))) > LEFT
                            && edit::tracks(&snapshot).enumerate().any(|(i, t)| {
                                t.id == p.track
                                    && u32::try_from(i).is_ok_and(|r| g.visible_rows().contains(&r))
                            })
                    })
                });
            if !visible {
                return feedback.set("Choose a visible placement to remove".into());
            }
            let result = owner
                .borrow_mut()
                .apply(Op::Delete(DeleteEntity::Placement(id)));
            feedback.set(match result {
                Ok(()) => "Placement removed. Pattern retained".into(),
                Err(e) => e.to_string(),
            })
        })
        .key("remove-placement"),
    );
    for dest in [Workspace::Patterns, Workspace::Mixer] {
        let (key, title) = dest.destination();
        tools.push(Link::new(title, nav.open(Editor::Preview(dest))).key(format!("open-{key}")));
    }
    let header = Column::new([
        roll::panels::toolbar(
            Row::new(tools).key("arrangement-tools"),
            "arrangement-actions",
        ),
        nav.objects
            .strip(nav, Workspace::Arrangement)?
            .ok_or(RuntimeError::Unmounted)?,
    ])
    .key("arrangement-header");
    let source = nav.objects.pattern()?;
    let caption = source.map(|id| {
        id.map_or_else(
            || "Create a bar in Patterns".into(),
            |id| format!("Source P{}", id.as_u64()),
        )
    })?;
    let owner = session.owner.clone();
    let browser = nav.objects.clone();
    let feedback = message.clone();
    let inspector = roll::inspector::Inspector::new(ui, ui.signal(false))?;
    let next_inspector = inspector.clone();
    let cycle = Button::new("Next pattern", move |_| {
        let snapshot = owner.borrow().core.snapshot();
        let patterns = &snapshot.document().data().patterns;
        let current = browser.current(Workspace::Patterns)?;
        let next = patterns
            .iter()
            .position(|p| Some(Object::Pattern(p.id)) == current)
            .and_then(|i| patterns.get(i + 1))
            .or_else(|| patterns.first());
        let Some(next) = next else {
            return feedback.set("Create a bar in Patterns".into());
        };
        if browser.select(Object::Pattern(next.id))?.is_none() {
            return feedback.set("Source pattern removed".into());
        }
        next_inspector.pattern(next.id)?;
        feedback.set(String::new())
    })
    .key("cycle-pattern");
    let mut controls = vec![
        Label::new(caption).key("roll-title"),
        cycle,
        pert_ui::Toggle::new(copy.clone(), "Independent copy").key("independent"),
    ];
    for (action, title) in [
        ("repeat", "Clip / Repeat"),
        ("natural", "Natural length"),
        ("down", "Pitch −"),
        ("up", "Pitch +"),
        ("softer", "Gain −"),
        ("louder", "Gain +"),
    ] {
        let selected = nav.objects.placement()?;
        let feedback = message.clone();
        let owner = session.owner.clone();
        controls.push(
            Button::new(title, move |_| {
                let Some(id) = selected.get()? else {
                    return feedback.set("Select a clip first".into());
                };
                feedback.set(
                    drag::adjust(&owner, id, action)
                        .err()
                        .map_or_else(String::new, |e| e.to_string()),
                )
            })
            .key(format!("clip-{action}")),
        );
    }
    let controls = roll::panels::toolbar(Row::new(controls).key("source-tools"), "source-actions");
    let navigator = nav.objects.clone();
    let enabled = patterns.clone();
    let current = session.audition.position();
    let follow_clip = ui.mailbox(
        pert_ui::Capacity::new(1)?,
        move |ui, (previous, id, pattern, revision)| {
            // A queued follow request can predate the drag.
            if !ui.drag_active()
                && enabled.get()?
                && current.get()?.is_some()
                && navigator.revision().get()? == revision
                && navigator.current(Workspace::Arrangement)? == Some(Object::Placement(previous))
                && navigator.select(Object::Placement(id))?.is_some()
            {
                navigator.select(Object::Pattern(pattern))?;
            }
            Ok(())
        },
    )?;
    let timeline = Timeline {
        inspector: inspector.clone(),
        jump: std::cell::Cell::new(None),
        follow_clip,
        out_of_range: false,
        owner: session.owner.clone(),
        browser: nav.objects.clone(),
        selected: nav.objects.placement()?,
        source: source.clone(),
        message: message.clone(),
        copy: copy.read_only(),
        audition: session.audition.clone(),
        follow,
        patterns,
        position: session.audition.position(),
        playhead: None,
        start: start.read_only(),
        offset: offset.read_only(),
        grid,
        nav: nav.clone(),
        clicks: pert_ui::ClickCounter::new(),

        marked: BTreeSet::new(),
        tip: pert_ui::DragTooltip::new(ui),
        drag: None,
        drop_preview: drop::Preview::Idle,
        columns: 16,
        page: None,
        rows: Vec::new(),
        meter: false,
    };
    let controller = &inspector.controller;
    let roll_key = "piano-roll-panel";
    let expanded = controller.expanded_binding(ui, roll_key)?;
    let editor = roll::panels::Editor::Arrangement { expanded };
    let panels = roll::panels::layout(
        ui,
        session,
        &inspector,
        &message,
        Element::new("timeline", timeline),
        &editor,
    )?
    .center_min_width(Length::new(TIMELINE_WIDTH)?)
    .center_min_height(Length::new(TIMELINE_HEIGHT)?)
    .edge(pert_ui::ToolEdge::Bottom, pert_ui::EdgeMode::Stripe)
    .window(
        pert_ui::ToolWindow::new(
            roll_key,
            "Piano Roll",
            roll::editor(
                ui,
                session,
                source,
                message.clone(),
                "embedded-roll",
                inspector.clone(),
            )?,
        )
        .edge(pert_ui::ToolEdge::Bottom)
        .icon(session.nav.icons.piano_roll.clone())
        .expanded(true)
        .extent(Length::new(266.)?)
        .movable(false),
    );
    Ok(roll::panels::viewport(
        RegionLayout::new()
            .fixed()
            .top(Column::new([header, controls]).key("timeline-header"))
            .center(panels.key("arrangement-panels"))
            .bottom(Label::new(message.read_only()).key("placement-status"))
            .key("arrange"),
        editor,
        "arrangement-viewport",
        inspector.details_open(ui)?,
        inspector.transform.clone(),
    ))
}

struct RowData {
    instrument: Option<synth_project_v2::identity::InstrumentId>,
    mix: synth_project_v2::document::TrackPerformanceMix,
    id: TrackId,
    name: String,
    color: Color,
    cells: Vec<Clip>,
}
impl RowData {
    fn mute(y: f32) -> Result<Rect, pert_ui::GeometryError> {
        Rect::new(LEFT - 30., y + 2., 24., 19.)
    }
    fn volume(y: f32, h: f32) -> Result<Rect, pert_ui::GeometryError> {
        Rect::new(8., y + h - 14., LEFT - 16., 12.)
    }
}
struct Clip {
    placement: PatternPlacement,
    length: TickSpan,
    bar: Option<std::rc::Rc<Bar>>,
    shared: bool,
    modified: bool,
}
impl Clip {
    fn active(&self, at: TickSpan) -> bool {
        at.as_u64()
            .checked_sub(self.placement.start.as_u64())
            .is_some_and(|delta| delta < self.length.as_u64())
    }
    fn left(&self) -> f64 {
        bars(self.placement.start.as_u64())
    }
    fn right(&self) -> f64 {
        self.left() + bars(self.length.as_u64())
    }
}
#[derive(PartialEq)]
struct Page {
    revision: ProjectRevision,
    start: i32,
    offset: usize,
    selected: Option<PlacementId>,
}

struct Timeline {
    jump: std::cell::Cell<Option<PlacementId>>,
    inspector: roll::inspector::Inspector,
    follow_clip: pert_ui::Mailbox<(PlacementId, PlacementId, PatternId, ProjectRevision)>,
    out_of_range: bool,
    audition: std::rc::Rc<super::audition::Controller>,
    follow: Signal<bool>,
    patterns: Signal<bool>,
    owner: SongOwner,
    browser: Browser,
    selected: ReadSignal<Option<PlacementId>>,
    source: ReadSignal<Option<PatternId>>,
    message: Signal<String>,
    copy: ReadSignal<bool>,
    position: ReadSignal<Option<SongTick>>,
    playhead: Option<TickSpan>,
    start: ReadSignal<i32>,
    nav: super::workspace::Navigation,
    clicks: pert_ui::ClickCounter,

    marked: BTreeSet<PlacementId>,
    tip: pert_ui::DragTooltip,
    drag: Option<drag::Drag>,
    drop_preview: drop::Preview,
    columns: u32,
    offset: ReadSignal<usize>,
    grid: IntervalGrid,
    page: Option<Page>,
    rows: Vec<RowData>,
    meter: bool,
}

impl Timeline {
    fn choose(&self, slot: Slot, clip: Option<&Clip>) -> Result<bool, RuntimeError> {
        if self.page.as_ref().map(|page| page.revision)
            != Some(self.owner.borrow().core.snapshot().revision())
        {
            self.message.set("Timeline changed. Select again".into())?;
            return Ok(false);
        }
        let (id, source) = match clip {
            Some(c) => (c.placement.id, Some(c.placement.pattern)),
            None => {
                let Some(source) = self.source.get()? else {
                    self.message.set("Create a bar in Patterns first".into())?;
                    return Ok(false);
                };
                let mode = if self.copy.get()? {
                    Mode::Copy
                } else {
                    Mode::Link
                };
                match edit::place(&mut self.owner.borrow_mut(), slot, source, mode) {
                    Ok(id) => (id, None),
                    Err(e) => {
                        self.message.set(e.to_string())?;
                        return Ok(false);
                    }
                }
            }
        };
        if !self.select_placement(id, source, source.is_none() && self.copy.get()?)? {
            return Ok(false);
        }
        if clip.is_none() {
            self.inspector.clip(id)?;
        }
        Ok(true)
    }

    fn select_placement(
        &self,
        id: PlacementId,
        source: Option<PatternId>,
        copied: bool,
    ) -> Result<bool, RuntimeError> {
        if self.browser.select(Object::Placement(id))?.is_none() {
            self.message.set("Placement unavailable".into())?;
            return Ok(false);
        }
        if let Some(pattern) = source
            && self.browser.select(Object::Pattern(pattern))?.is_none()
        {
            self.message.set("Pattern unavailable".into())?;
            return Ok(false);
        }
        self.message.set(if copied {
            "Independent copy placed. Click the new clip to edit its notes".into()
        } else {
            String::new()
        })?;
        Ok(true)
    }
}

impl Component for Timeline {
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
    fn deliver_notifications(&mut self, _: &mut EventContext) -> Result<(), RuntimeError> {
        if let Some(id) = self.browser.jump.get()? {
            self.follow.set(false)?;
            self.patterns.set(false)?;
            self.inspector.clip(id)?;
            self.browser.jump.set(None)?;
        }
        Ok(())
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let selected = cx.read(&self.selected)?;
        if let Some(id) = cx.read(&self.browser.jump.read_only())? {
            self.jump.set(Some(id));
            self.marked = BTreeSet::from([id]);
            cx.notifier().request();
            cx.request_layout();
        }
        let start = cx.read(&self.start)?;
        self.playhead = cx
            .read_paint(&self.position)?
            .map(|t| TickSpan::new(t.as_u64()));
        let follow = cx.read_paint(&self.follow.read_only())?;
        let patterns = cx.read_paint(&self.patterns.read_only())?;
        if let Some(at) = self.playhead
            && self.jump.get().is_none()
            && !self.grid.panning()
            && self.drag.is_none()
            && self.drop_preview == drop::Preview::Idle
        {
            if follow && cx.motion() != pert_ui::MotionPreference::Reduced {
                self.grid.reveal(bars(at.as_u64()))?;
            }
            if patterns
                && let Some(previous) = selected
                && let Some(page) = &self.page
                && let Some(row) = self
                    .rows
                    .iter()
                    .find(|row| row.cells.iter().any(|c| Some(c.placement.id) == selected))
                && let Some(c) = row.cells.iter().find(|c| c.active(at))
                && Some(c.placement.id) != selected
            {
                // Coalesce duplicate position reports. The next playhead update retries a full mailbox.
                match self.follow_clip.sender().send((
                    previous,
                    c.placement.id,
                    c.placement.pattern,
                    page.revision,
                )) {
                    Ok(()) | Err(pert_ui::SendError::Full(_)) => {}
                    // The timeline owns the mailbox. Once the runtime shuts down,
                    // there is no editor left to follow the playhead.
                    Err(pert_ui::SendError::Closed(_)) => {}
                }
            }
        }
        let offset = cx.read(&self.offset)?;
        // Playhead updates leave clip geometry, selection and note previews intact.
        let page = Page {
            revision: cx.read(&self.browser.revision())?,
            selected,
            start,
            offset,
        };
        if self.page.as_ref() == Some(&page) {
            return Ok(());
        }
        if let Some(old) = &self.page {
            if old.start != start {
                self.grid
                    .jump((f64::from(start) - f64::from(old.start)) * f64::from(COLUMNS))?;
            }
            if old.offset != offset {
                self.grid.scroll_row(offset)?;
            }
            if old.start != start || old.offset != offset || old.revision != page.revision {
                self.input_reset();
                cx.cancel_input();
            }
        }
        cx.request_layout();
        if self.page.as_ref().and_then(|p| p.selected) != selected
            && !selected.is_some_and(|id| self.marked.contains(&id))
        {
            self.marked = selected.into_iter().collect();
        }
        self.page = Some(page);
        let snapshot = self.owner.borrow().core.snapshot();
        self.meter = edit::regular_meter(&snapshot);
        self.rows.clear();
        if !self.meter {
            return Ok(());
        }
        let data = snapshot.document().data();
        self.marked
            .retain(|id| data.placements.iter().any(|p| p.id() == *id));
        let mut refs = BTreeMap::new();
        let mut by_track = BTreeMap::new();
        self.columns = 16;
        self.out_of_range = false;
        for placement in &data.placements {
            if let Placement::Pattern(p) = placement {
                *refs.entry(p.pattern).or_insert(0usize) += 1;
                by_track.entry(p.track).or_insert_with(Vec::new).push(p);
            }
        }
        let patterns: BTreeMap<_, _> = data.patterns.iter().map(|p| (p.id, p)).collect();
        let mut previews = BTreeMap::new();
        for t in edit::tracks(&snapshot) {
            let mut cells = Vec::new();
            for p in by_track.remove(&t.id).unwrap_or_default() {
                let Some(pattern) = patterns.get(&p.pattern) else {
                    continue;
                };
                let length = p
                    .length_override
                    .unwrap_or(TickSpan::new(pattern.length.as_u64()));
                let end = p
                    .start
                    .as_u64()
                    .saturating_add(length.as_u64())
                    .div_ceil(BAR.as_u64());
                let Ok(last) = u32::try_from(end) else {
                    self.out_of_range = true;
                    continue;
                };
                self.columns = self.columns.max(last.saturating_add(12));
                let modified = p.transpose.as_semitones() != synth_core_v2::Semitones::ZERO
                    || p.gain.as_gain() != synth_core_v2::Gain::UNITY
                    || p.loop_mode != LoopMode::Clip
                    || p.length_override.is_some()
                    || !p.node_bindings.is_empty();
                let bar = previews
                    .entry(p.pattern)
                    .or_insert_with(|| Bar::grid(&snapshot, p.pattern).ok().map(std::rc::Rc::new))
                    .clone();
                cells.push(Clip {
                    placement: p.clone(),
                    length,
                    bar,
                    shared: refs.get(&p.pattern).is_some_and(|n| *n > 1),
                    modified,
                });
            }
            cells.sort_by_key(|c| c.placement.start);
            let [r, g, b, _] = t.metadata.color.as_rgba();
            let name = t
                .instrument
                .and_then(|id| data.instruments.iter().find(|i| i.id == id))
                .filter(|i| i.name != t.metadata.name)
                .map_or_else(
                    || t.metadata.name.clone(),
                    |i| format!("{} · {}", i.name, t.metadata.name),
                );
            self.rows.push(RowData {
                instrument: t.instrument,
                id: t.id,
                mix: t.mix.clone(),
                name: format!("T{}  {name}", t.id.as_u64()),
                color: Color::from_srgb8(r, g, b, 255),
                cells,
            });
        }
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(560., 210.)?)
    }
    fn arrange(&self, cx: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        let body = if size.width() >= TIMELINE_WIDTH && size.height() >= TOP + TRACK_HEIGHT {
            Some(Rect::new(
                LEFT,
                TOP,
                size.width() - LEFT,
                size.height() - TOP,
            )?)
        } else {
            None
        };
        let count = u32::try_from(self.rows.len()).map_err(pert_ui::ApplicationError::new)?;
        self.grid.sheet(
            body,
            self.columns,
            count,
            body.map_or(TRACK_HEIGHT, |r| {
                (r.height() / f32::from(ROWS)).max(TRACK_HEIGHT)
            }),
            COLUMNS,
        )?;
        if body.is_some()
            && let Some(id) = self.jump.take()
        {
            for (row, track) in self.rows.iter().enumerate() {
                if let Some(clip) = track.cells.iter().find(|c| c.placement.id == id) {
                    self.grid.scroll_row(row)?;
                    self.grid.reveal(clip.left())?;
                    break;
                }
            }
        }
        self.tip.arrange(cx, 0, size)
    }
    fn focusable(&self) -> bool {
        true
    }
    fn input_reset(&mut self) {
        self.tip.reset();
        self.drag = None;
        self.drop_preview = drop::Preview::Idle;
        self.clicks.reset();
        self.grid.reset_input();
    }
    fn cancel_input(&mut self, cx: &mut EventContext) {
        self.tip.finish(cx);
        self.input_reset();
        cx.release_pointer();
        cx.invalidate(Invalidation::Paint);
    }
    fn focus_lost(&mut self, cx: &mut EventContext) -> Result<(), RuntimeError> {
        self.cancel_input(cx);
        Ok(())
    }
    fn cursor(&self, at: Point) -> Option<CursorIcon> {
        if let Some(g) = self.grid.get()
            && let Some((_, row)) = g.cell(at)
            && let Some(c) = self
                .rows
                .get(row as usize)?
                .cells
                .iter()
                .rev()
                .find(|c| g.x(c.left()) <= at.x() && at.x() < g.x(c.right()))
        {
            return Some(
                if g.zone(at, c.left(), c.right()) == crate::components::interval::Zone::End {
                    CursorIcon::ResizeHorizontal
                } else {
                    CursorIcon::Move
                },
            );
        }
        self.grid.panning().then_some(CursorIcon::Grabbing)
    }
    fn keyboard_event(
        &mut self,
        cx: &mut EventContext,
        event: KeyEvent,
        keyboard: &KeyboardState,
    ) -> Result<InputOutcome, RuntimeError> {
        if event.transition == KeyTransition::Pressed {
            let key = keyboard.control_key(event);
            if self.drag.is_some() {
                if key == KeyCode::Escape {
                    self.cancel_input(cx);
                }
                return Ok(InputOutcome::Handled);
            }
            if key == KeyCode::Escape && self.inspector.transform.escape()? {
                return Ok(InputOutcome::Handled);
            }
            if !self.grid.panning() && key == KeyCode::Escape && !self.marked.is_empty() {
                self.marked.clear();
                self.browser.clear_placement()?;
                cx.invalidate(Invalidation::Paint);
                return Ok(InputOutcome::Handled);
            }
            if !self.grid.panning()
                && key == KeyCode::Enter
                && let Some(id) = self.selected.get()?
                && let Some(c) = self
                    .rows
                    .iter()
                    .flat_map(|r| &r.cells)
                    .find(|c| c.placement.id == id)
            {
                if !self.choose(
                    Slot {
                        track: c.placement.track,
                        start: c.placement.start,
                    },
                    Some(c),
                )? {
                    return Ok(InputOutcome::Handled);
                }
                self.nav.open(Editor::Preview(Workspace::Patterns))(cx)?;
                return Ok(InputOutcome::Handled);
            }
            if key == KeyCode::Delete && !self.marked.is_empty() && !self.grid.panning() {
                let Some(g) = self.grid.get() else {
                    return Ok(InputOutcome::Ignored);
                };
                let visible = g
                    .visible_rows()
                    .filter_map(|i| self.rows.get(i as usize))
                    .flat_map(|row| &row.cells)
                    .filter(|c| {
                        self.marked.contains(&c.placement.id)
                            && g.x(c.left()) < LEFT + g.body.width()
                            && g.x(c.right()) > LEFT
                    })
                    .map(|c| Op::Delete(DeleteEntity::Placement(c.placement.id)))
                    .collect::<Vec<_>>();
                if visible.len() != self.marked.len() {
                    self.message
                        .set("Bring all selected clips into view before deleting".into())?;
                } else {
                    let result = crate::document::apply_all(
                        &mut self.owner.borrow_mut(),
                        synth_project_v2::authoring::operations::AtomicEdit::new(visible),
                    );
                    if result.is_ok() {
                        self.marked.clear();
                    }
                    self.message
                        .set(result.err().map_or_else(String::new, |e| e.to_string()))?;
                }
                return Ok(InputOutcome::Handled);
            }
            return self.grid.key(cx, key);
        }
        Ok(InputOutcome::Ignored)
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        let local = cx.to_local(event.position());
        if let Some(mut drag) = self.drag.take() {
            if let Some(at) = local {
                drag.pointer = at;
            }
            drag.target = local
                .filter(|_| !event.is_outside())
                .and_then(|at| drag.grid.cell(at));
            if drag.target != Some(drag.anchor) {
                self.clicks.reset();
            }
            if event.kind() == PointerKind::Release(PointerButton::Primary) {
                self.tip.finish(cx);
                cx.release_pointer();
                match self.commit_drag(&drag) {
                    Err(error) => self.message.set(error.to_string())?,
                    Ok(None) => {
                        self.message.set(String::new())?;
                        self.inspector.clip(drag.held)?;
                    }
                    Ok(Some((id, pattern))) => {
                        if self.select_placement(id, Some(pattern), false)? {
                            self.marked = BTreeSet::from([id]);
                            self.inspector.clip(id)?;
                        }
                    }
                }
            } else {
                self.preview_drag(cx, drag)?;
            }
            cx.invalidate(Invalidation::Paint);
            return Ok(InputOutcome::Handled);
        }
        if self.grid.navigate(cx, event, &self.follow, |column| {
            // Round down to the containing tick. The grid spans at most u32::MAX columns.
            let tick = SongTick::new((column * BAR.as_u64() as f64).floor() as u64);
            if !self.audition.seek_song(tick)? {
                self.message
                    .set("Start arrangement playback to seek".into())?;
            }
            Ok(())
        })? {
            self.clicks.reset();
            return Ok(InputOutcome::Handled);
        }
        if event.kind() == PointerKind::Press(PointerButton::Primary)
            && !event.is_outside()
            && let (Some(at), Some(g)) = (local, self.grid.get())
            && at.x() < LEFT
            && let Some((_, index)) = g.cell(Point::new(LEFT, at.y())?)
            && let Some(row) = self.rows.get(index as usize)
        {
            let mut mix = row.mix.clone();
            let y = g.y(index);
            if RowData::mute(y)?.contains(at) {
                mix.mute = !mix.mute;
            } else if RowData::volume(y, g.height)?.contains(at) {
                mix.volume = synth_project_v2::sampling::UnitValue::try_from(
                    ((at.x() - 12.) / (LEFT - 24.)).clamp(0., 1.),
                )
                .map_err(pert_ui::ApplicationError::new)?;
            } else if at.x() < LEFT - 30. && at.y() < y + 22. {
                self.clicks.reset();
                self.patterns.set(false)?;
                self.marked = row.cells.iter().map(|c| c.placement.id).collect();
                if let Some(first) = row.cells.first() {
                    if !self.choose(
                        Slot {
                            track: row.id,
                            start: first.placement.start,
                        },
                        Some(first),
                    )? {
                        return Ok(InputOutcome::Handled);
                    }
                } else {
                    self.browser.clear_placement()?;
                }
                self.inspector.track(row.id)?;
                cx.invalidate(Invalidation::Paint);
                return Ok(InputOutcome::Handled);
            } else {
                return Ok(InputOutcome::Ignored);
            }
            if self.page.as_ref().map(|p| p.revision)
                == Some(self.owner.borrow().core.snapshot().revision())
            {
                self.inspector.track(row.id)?;
                let op = Op::Track(synth_project_v2::authoring::operations::TrackEdit::SetMix {
                    track: row.id,
                    mix,
                });
                let result = self.owner.borrow_mut().apply(op);
                self.message
                    .set(result.err().map_or_else(String::new, |e| e.to_string()))?;
            }
            return Ok(InputOutcome::Handled);
        }
        if event.kind() == PointerKind::Press(PointerButton::Primary)
            && !event.is_outside()
            && let (Some(at), Some(g)) = (local, self.grid.get())
            && let Some((column, index)) = g.cell(at)
            && let Some(row) = self.rows.get(index as usize)
        {
            self.patterns.set(false)?;
            let slot = Slot {
                track: row.id,
                start: SongTick::new(u64::from(column) * BAR.as_u64()),
            };
            let clip = row
                .cells
                .iter()
                .rev()
                .find(|c| g.x(c.left()) <= at.x() && at.x() < g.x(c.right()));
            if let Some(c) = clip {
                let id = c.placement.id;
                let mods = cx.modifiers();
                if mods.shift && !mods.primary() {
                    if !self.marked.remove(&id) {
                        if self.choose(slot, clip)? {
                            self.marked.insert(id);
                            self.inspector.clip(id)?;
                        }
                    } else if self.selected.get()? == Some(id) {
                        if let Some(other) = self
                            .rows
                            .iter()
                            .flat_map(|r| &r.cells)
                            .find(|c| self.marked.contains(&c.placement.id))
                        {
                            if self.choose(slot, Some(other))? {
                                self.inspector.clip(other.placement.id)?;
                            } else {
                                self.marked.insert(id);
                            }
                        } else {
                            self.browser.clear_placement()?;
                        }
                    }
                    self.clicks.reset();
                    cx.invalidate(Invalidation::Paint);
                    return Ok(InputOutcome::Handled);
                }
                if !self.choose(slot, clip)? {
                    return Ok(InputOutcome::Handled);
                }
                if !self.marked.contains(&id) {
                    self.marked = BTreeSet::from([id]);
                }
                let copy =
                    mods.primary()
                        .then_some(if mods.shift { Mode::Copy } else { Mode::Link });
                if copy.is_none() && self.clicks.press_event(cx, event) == Some(2) {
                    self.clicks.reset();
                    self.nav.open(Editor::Preview(Workspace::Patterns))(cx)?;
                } else if let Some(page) = &self.page {
                    cx.capture_pointer()?;
                    let resize = (copy.is_none()
                        && g.zone(at, c.left(), c.right())
                            == crate::components::interval::Zone::End)
                        .then_some(id);
                    self.preview_drag(
                        cx,
                        drag::Drag {
                            preview: Vec::new(),
                            pointer: at,
                            held: id,
                            anchor: (column, index),
                            target: Some((column, index)),
                            grid: g,
                            revision: page.revision,
                            resize,
                            copy,
                        },
                    )?;
                }
            } else {
                self.clicks.reset();
                if self.choose(slot, None)? {
                    self.marked.clear();
                }
            }
            cx.invalidate(Invalidation::Paint);
            return Ok(InputOutcome::Handled);
        }
        Ok(InputOutcome::Ignored)
    }
    fn drag_event(
        &mut self,
        cx: &mut EventContext,
        event: &DragEvent<'_>,
    ) -> Result<DropResponse, RuntimeError> {
        self.browser_drag(cx, event)
    }
    fn paint_foreground(&self, p: &mut Painter) -> Result<(), DrawError> {
        if let drop::Preview::Target(rect) = self.drop_preview {
            p.stroke_shape(
                rect,
                pert_ui::Shape::RECTANGLE,
                Length::new(p.metric(pert_ui::MetricRole::FocusWidth))?,
                p.color(ColorRole::Primary),
            )?;
        }
        Ok(())
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let ink = p.color(ColorRole::OnSurface);
        let Some(g) = self.grid.get() else {
            let msg = if !self.meter {
                "Bar placement requires a constant 4/4 meter"
            } else if self.rows.is_empty() {
                "Add an instrument track or cycle More tracks"
            } else {
                "Enlarge the timeline"
            };
            return p.text(msg, None, pert_ui::TextStyle::Caption)?.paint(
                p,
                Point::new(8., 4.)?,
                ink,
            );
        };
        if self.out_of_range {
            p.text("Out of range", None, pert_ui::TextStyle::Caption)?
                .paint(p, Point::new(70., 4.)?, ink)?;
        }
        let h = g.height;
        g.ruler(p, |column| format!("Bar {}", u64::from(column) + 1))?;
        let gutter = Rect::new(0., TOP, LEFT, g.body.height())?;
        g.overview(
            p,
            self.rows.iter().enumerate().flat_map(|(i, row)| {
                row.cells
                    .iter()
                    .map(move |c| crate::components::interval::Span {
                        row: i as u32,
                        start: c.left(),
                        end: c.right(),
                        color: row.color,
                        selected: self.marked.contains(&c.placement.id),
                    })
            }),
            self.playhead.map(|at| bars(at.as_u64())),
        )?;
        p.with_clip(gutter, |p| -> Result<(), DrawError> {
            for i in g.visible_rows() {
                let Some(row) = self.rows.get(i as usize) else {
                    continue;
                };
                let y = g.y(i);
                p.fill_rect(Rect::new(0., y, 4., h - 1.)?, row.color);
                p.with_clip(
                    Rect::new(6., y, LEFT - 38., h)?,
                    |p| -> Result<(), DrawError> {
                        p.text(&row.name, None, pert_ui::TextStyle::Caption)?.paint(
                            p,
                            Point::new(9., y + 4.)?,
                            ink,
                        )
                    },
                )?;
                let mute = RowData::mute(y)?;
                p.fill_rect(
                    mute,
                    p.color(if row.mix.mute {
                        ColorRole::Primary
                    } else {
                        ColorRole::SurfaceContainer
                    }),
                );
                p.text("M", None, pert_ui::TextStyle::Caption)?.paint(
                    p,
                    Point::new(mute.x() + 6., mute.y() + 1.)?,
                    if row.mix.mute {
                        p.color(ColorRole::OnPrimary)
                    } else {
                        ink
                    },
                )?;
                let volume = RowData::volume(y, h)?;
                p.fill_rect(volume, p.color(ColorRole::SurfaceContainer));
                let width = (LEFT - 24.) * row.mix.volume.as_normalized().as_f32();
                p.fill_rect(Rect::new(12., volume.y() + 4., width, 4.)?, row.color);
            }
            Ok(())
        })?;
        p.with_clip(g.body, |p| -> Result<(), DrawError> {
            for i in g.visible_rows() {
                let Some(row) = self.rows.get(i as usize) else {
                    continue;
                };
                let y = g.y(i);
                for j in g.divisions() {
                    let x = g.x(f64::from(j));
                    p.fill_rect(
                        Rect::new(x + 1., y + 1., (g.width() - 2.).max(0.), h - 2.)?,
                        p.color(ColorRole::SurfaceContainer),
                    );
                }
                for c in &row.cells {
                    let x = g.x(c.left());
                    let end = g.x(c.right());
                    if end <= LEFT || x >= LEFT + g.body.width() {
                        continue;
                    }
                    let w = (end - x).max(2.);
                    let rect = Rect::new(x + 1., y + 1., w - 1., h - 2.)?;
                    let selected = self.marked.contains(&c.placement.id);
                    let accent = if self.playhead.is_some_and(|t| c.active(t)) {
                        ink
                    } else {
                        row.color
                    };
                    p.fill_rect(rect, accent.scale_alpha(if selected { 0.5 } else { 0.20 })?);
                    p.with_clip(rect, |p| -> Result<(), DrawError> {
                        p.fill_rect(
                            Rect::new(x + 1., y + 1., 3., h - 2.)?,
                            if selected { ink } else { accent },
                        );
                        let label = format!(
                            "P{} · {}{}{}",
                            c.placement.pattern.as_u64(),
                            if c.shared { "linked" } else { "unique" },
                            if c.modified {
                                format!(
                                    " · {:?} · {:+} st · {:.2}×",
                                    c.placement.loop_mode,
                                    c.placement.transpose.as_semitones().as_f32(),
                                    c.placement.gain.as_gain().as_f32()
                                )
                            } else {
                                String::new()
                            },
                            if c.bar.is_none() { " · view only" } else { "" }
                        );
                        p.text(&label, None, pert_ui::TextStyle::Caption)?.paint(
                            p,
                            Point::new(x.max(LEFT) + 7., y + 2.)?,
                            ink,
                        )?;
                        if let Some(bar) = &c.bar {
                            for (_, n) in &bar.notes {
                                let left = x + bars(n.start.as_u64()) as f32 * g.width();
                                let length = bars(n.length.as_u64()) as f32 * g.width();
                                let top = y
                                    + 21.
                                    + (h - 28.)
                                        * f32::from(
                                            HIGH.as_u8().saturating_sub(n.pitch.as_u8()).min(12),
                                        )
                                        / f32::from(HIGH.as_u8() - LOW.as_u8());
                                p.fill_rect(Rect::new(left, top, length.max(1.), 3.)?, accent);
                            }
                        }
                        Ok(())
                    })?;
                }
            }
            Ok(())
        })?;
        if let Some(offset) = self.playhead {
            let x = g.x(offset.as_u64() as f64 / BAR.as_u64() as f64);
            if x >= LEFT && x < p.size().width() {
                p.fill_line(
                    Rect::new(
                        x,
                        crate::components::interval::MAP_HEIGHT,
                        2.,
                        p.size().height() - crate::components::interval::MAP_HEIGHT,
                    )?,
                    ink,
                );
            }
        }
        self.draw_drag(p)
    }
}
