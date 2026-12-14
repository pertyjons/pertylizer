//! A bar-aligned view of bound instrument tracks and native pattern references.
mod edit;
use super::{
    Session, SongOwner,
    objects::{Browser, Object},
    phrase::{BAR, Bar, HIGH, LOW},
    preview::Workspace,
    roll,
    workspace::Editor,
};
pub(crate) use edit::lab;
pub(super) use edit::regular_meter;
use edit::{Mode, Occupancy, Slot};
use pert_ui::{RegionLayout, component::*, prelude::*};
use std::cell::Cell;
use synth_project_v2::{
    authoring::{
        operations::{DeleteEntity, ProjectOperation as Op},
        revision::ProjectRevision,
    },
    automation::SongTick,
    identity::{PatternId, PlacementId, TrackId},
    notes::TickSpan,
    timeline::{LoopMode, Placement},
};

const COLUMNS: u8 = 4;
const ROWS: u8 = 4;
const PAGE: u64 = COLUMNS as u64 * BAR.as_u64();
pub(super) const LEFT: f32 = 145.;
pub(super) const TOP: f32 = 24.;

fn slots(track: TrackId, first: SongTick) -> impl Iterator<Item = Slot> {
    (0..COLUMNS).map(move |column| Slot {
        track,
        start: SongTick::new(first.as_u64() + u64::from(column) * BAR.as_u64()),
    })
}

pub(super) fn view(ui: &Runtime, session: &Session) -> Result<Element, RuntimeError> {
    let nav = &session.nav;
    let message = ui.signal(String::new());
    let copy = ui.signal(false);
    let start = ui.signal(SongTick::new(0));
    let offset = ui.signal(0usize);
    let mut tools = Vec::new();
    for (forward, label, key) in [(false, "Earlier", "earlier"), (true, "Later", "later")] {
        let at = start.clone();
        let feedback = message.clone();
        tools.push(
            Button::new(label, move |_| {
                let tick = at.get()?.as_u64();
                let next = if forward {
                    tick.checked_add(PAGE)
                        .filter(|n| n.checked_add(PAGE).is_some())
                } else {
                    tick.checked_sub(PAGE)
                };
                if let Some(t) = next {
                    at.set(SongTick::new(t))?;
                    feedback.set(String::new())
                } else {
                    feedback.set("End of bar range".into())
                }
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
    let first = start.clone();
    let page = offset.clone();
    tools.push(
        Button::new("Remove placement", move |_| {
            let Some(Object::Placement(id)) = browser.current(Workspace::Arrangement)? else {
                return feedback.set("Select a placement first".into());
            };
            let snapshot = owner.borrow().core.snapshot();
            let at = first.get()?;
            let visible = edit::regular_meter(&snapshot)
                && edit::tracks(&snapshot)
                    .skip(page.get()?)
                    .take(usize::from(ROWS))
                    .any(|track| {
                        slots(track.id, at).any(|slot| {
                            matches!(slot.occupancy(&snapshot), Occupancy::Clip(key, _) if key == id)
                        })
                    });
            if !visible {
                return feedback.set("Choose a visible one-bar placement to remove".into());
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
        Row::new(tools).key("arrangement-tools"),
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
        feedback.set(String::new())
    })
    .key("cycle-pattern");
    let controls = Row::new([
        Label::new(caption).key("roll-title"),
        cycle,
        pert_ui::Toggle::new(copy.clone(), "Independent copy").key("independent"),
        Label::new("Click an empty bar to place · Click a clip to edit its pattern")
            .key("placement-help"),
    ])
    .key("source-tools");
    let timeline = Timeline {
        owner: session.owner.clone(),
        browser: nav.objects.clone(),
        selected: nav.objects.placement()?,
        source: source.clone(),
        message: message.clone(),
        copy: copy.read_only(),
        position: session.audition.position(),
        playhead: None,
        start: start.read_only(),
        offset: offset.read_only(),
        size: Cell::new(None),
        page: None,
        rows: Vec::new(),
        meter: false,
    };
    let split = pert_ui::SplitPane::new(
        pert_ui::SplitAxis::TopBottom,
        Element::new("timeline", timeline),
        RegionLayout::new()
            .fixed()
            .top(controls)
            .center(roll::editor(
                session,
                source,
                message.clone(),
                "embedded-roll",
            ))
            .key("detail"),
    )
    .sizing(pert_ui::SplitSizing::ratio(0.39)?)
    .key("timeline-split");
    Ok(RegionLayout::new()
        .fixed()
        .top(header)
        .center(split)
        .bottom(Label::new(message.read_only()).key("placement-status"))
        .key("arrange"))
}

struct RowData {
    name: String,
    cells: Vec<Clip>,
}
struct Clip {
    slot: Slot,
    state: Occupancy,
    bar: Option<Bar>,
    shared: bool,
    modified: bool,
    selected: bool,
}
#[derive(PartialEq)]
struct Page {
    revision: ProjectRevision,
    start: SongTick,
    offset: usize,
    selected: Option<PlacementId>,
}

struct Timeline {
    owner: SongOwner,
    browser: Browser,
    selected: ReadSignal<Option<PlacementId>>,
    source: ReadSignal<Option<PatternId>>,
    message: Signal<String>,
    copy: ReadSignal<bool>,
    position: ReadSignal<Option<SongTick>>,
    playhead: Option<TickSpan>,
    start: ReadSignal<SongTick>,
    offset: ReadSignal<usize>,
    size: Cell<Option<Size>>,
    page: Option<Page>,
    rows: Vec<RowData>,
    meter: bool,
}

impl Timeline {
    fn dimensions(&self) -> Option<(f32, f32)> {
        let size = self.size.get()?;
        if size.width() < LEFT + 240. || size.height() < TOP + 36. || self.rows.is_empty() {
            return None;
        }
        Some((
            (size.width() - LEFT) / f32::from(COLUMNS),
            (size.height() - TOP) / self.rows.len() as f32,
        ))
    }
    fn choose(&self, clip: &Clip) -> Result<(), RuntimeError> {
        if self.page.as_ref().map(|page| page.revision)
            != Some(self.owner.borrow().core.snapshot().revision())
        {
            return self.message.set("Timeline changed. Select again".into());
        }
        let (id, source) = match clip.state {
            Occupancy::Complex => {
                return self
                    .message
                    .set("Use the Project row to inspect overlapping or partial bars".into());
            }
            Occupancy::Clip(id, source) => (id, Some(source)),
            Occupancy::Free => {
                let Some(source) = self.source.get()? else {
                    return self.message.set("Create a bar in Patterns first".into());
                };
                let mode = if self.copy.get()? {
                    Mode::Copy
                } else {
                    Mode::Link
                };
                match edit::place(&mut self.owner.borrow_mut(), clip.slot, source, mode) {
                    Ok(id) => (id, None),
                    Err(e) => return self.message.set(e.to_string()),
                }
            }
        };
        if self.browser.select(Object::Placement(id))?.is_none() {
            return self.message.set("Placement unavailable".into());
        }
        if let Some(pattern) = source
            && self.browser.select(Object::Pattern(pattern))?.is_none()
        {
            return self.message.set("Pattern unavailable".into());
        }
        self.message.set(if source.is_none() && self.copy.get()? {
            "Independent copy placed. Click the new clip to edit its notes".into()
        } else {
            String::new()
        })
    }
}

impl Component for Timeline {
    fn take_children(&mut self) -> Vec<Element> {
        Vec::new()
    }
    fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let selected = cx.read(&self.selected)?;
        let start = cx.read(&self.start)?;
        self.playhead = cx
            .read_paint(&self.position)?
            .and_then(|at| at.as_u64().checked_sub(start.as_u64()))
            .filter(|tick| *tick < PAGE)
            .map(TickSpan::new);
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
        self.page = Some(page);
        let snapshot = self.owner.borrow().core.snapshot();
        self.meter = edit::regular_meter(&snapshot);
        self.rows.clear();
        if !self.meter {
            return Ok(());
        }
        for t in edit::tracks(&snapshot).skip(offset).take(usize::from(ROWS)) {
            let mut cells = Vec::new();
            for slot in slots(t.id, start) {
                let state = slot.occupancy(&snapshot);
                let mut clip = Clip {
                    slot,
                    state,
                    bar: None,
                    shared: false,
                    modified: false,
                    selected: false,
                };
                if let Occupancy::Clip(id, pattern) = state {
                    clip.selected = selected == Some(id);
                    // The ID and selection stay available for patterns outside the
                    // one-bar editor. The roll explains why editing is unavailable.
                    let mut references = 0;
                    for entry in &snapshot.document().data().placements {
                        let Placement::Pattern(p) = entry else {
                            continue;
                        };
                        if p.pattern != pattern {
                            continue;
                        }
                        references += 1;
                        if p.id == id {
                            clip.modified = p.transpose.as_semitones()
                                != synth_core_v2::Semitones::ZERO
                                || p.gain.as_gain() != synth_core_v2::Gain::UNITY
                                || p.loop_mode != LoopMode::Clip
                                || p.length_override.is_some()
                                || !p.node_bindings.is_empty();
                        }
                    }
                    clip.shared = references > 1;
                    if !clip.modified {
                        clip.bar = Bar::read(&snapshot, pattern).ok();
                    }
                }
                cells.push(clip);
            }
            self.rows.push(RowData {
                name: format!("T{}  {}", t.id.as_u64(), t.metadata.name),
                cells,
            });
        }
        Ok(())
    }
    fn measure(&self, _: &MeasureContext<'_>, _: Constraints) -> Result<Size, RuntimeError> {
        Ok(Size::new(560., 210.)?)
    }
    fn arrange(&self, _: &mut ArrangeContext<'_>, size: Size) -> Result<(), RuntimeError> {
        self.size.set(Some(size));
        Ok(())
    }
    fn pointer_input(
        &mut self,
        cx: &mut EventContext,
        event: PointerEvent,
    ) -> Result<InputOutcome, RuntimeError> {
        if event.kind() != PointerKind::Press(PointerButton::Primary) {
            return Ok(InputOutcome::Ignored);
        }
        let (Some(at), Some((w, h))) = (cx.to_local(event.position()), self.dimensions()) else {
            return Ok(InputOutcome::Ignored);
        };
        for (i, row) in self.rows.iter().enumerate() {
            let y = TOP + i as f32 * h;
            if at.y() < y || at.y() >= y + h {
                continue;
            }
            for (j, clip) in row.cells.iter().enumerate() {
                let x = LEFT + j as f32 * w;
                if at.x() >= x && at.x() < x + w {
                    self.choose(clip)?;
                    return Ok(InputOutcome::Handled);
                }
            }
        }
        Ok(InputOutcome::Ignored)
    }
    fn paint(&self, p: &mut Painter) -> Result<(), DrawError> {
        let ink = p.color(ColorRole::OnSurface);
        let Some((w, h)) = self.dimensions() else {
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
        for (i, row) in self.rows.iter().enumerate() {
            let y = TOP + i as f32 * h;
            let name: String = row.name.chars().take(17).collect();
            p.text(&name, None, pert_ui::TextStyle::Caption)?.paint(
                p,
                Point::new(6., y + 4.)?,
                ink,
            )?;
            for (j, clip) in row.cells.iter().enumerate() {
                let x = LEFT + j as f32 * w;
                if i == 0 {
                    let bar = clip.slot.start.as_u64() / BAR.as_u64() + 1;
                    p.text(&format!("Bar {bar}"), None, pert_ui::TextStyle::Caption)?
                        .paint(p, Point::new(x + 6., 2.)?, ink)?;
                }
                let rect = Rect::new(x + 1., y + 1., w - 2., h - 2.)?;
                let color = p.color(if clip.selected {
                    ColorRole::SurfaceHover
                } else {
                    ColorRole::SurfaceContainer
                });
                p.fill_rect(rect, color);
                let label = match clip.state {
                    Occupancy::Free => continue,
                    Occupancy::Complex => "Other clips".into(),
                    Occupancy::Clip(_, id) => format!(
                        "P{}{}{}",
                        id.as_u64(),
                        if clip.shared { " · linked" } else { "" },
                        if clip.modified {
                            " · modified"
                        } else if clip.bar.is_none() {
                            " · view only"
                        } else {
                            ""
                        }
                    ),
                };
                let accent = p.color(if i % 2 == 0 {
                    ColorRole::Primary
                } else {
                    ColorRole::Secondary
                });
                p.fill_rect(Rect::new(x + 1., y + 1., 3., h - 2.)?, accent);
                p.text(&label, None, pert_ui::TextStyle::Caption)?.paint(
                    p,
                    Point::new(x + 8., y + 2.)?,
                    ink,
                )?;
                if h > 32.
                    && let Some(bar) = &clip.bar
                {
                    for (_, n) in &bar.notes {
                        let left =
                            x + 6. + (w - 12.) * n.start.as_u64() as f32 / BAR.as_u64() as f32;
                        let length = (w - 12.) * n.length.as_u64() as f32 / BAR.as_u64() as f32;
                        let top = y
                            + 21.
                            + (h - 28.) * f32::from(HIGH.as_u8() - n.pitch.as_u8())
                                / f32::from(HIGH.as_u8() - LOW.as_u8());
                        p.fill_rect(Rect::new(left, top, length, 3.)?, accent);
                    }
                }
            }
        }
        if let Some(offset) = self.playhead {
            let x = LEFT + w * offset.as_u64() as f32 / BAR.as_u64() as f32;
            p.fill_line(Rect::new(x, 0., 2., TOP + h * self.rows.len() as f32)?, ink);
        }
        Ok(())
    }
}
