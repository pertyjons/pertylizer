//! The arrangement workspace around the timeline.
use super::*;

pub(in crate::app) fn view(ui: &Runtime, session: &Session) -> Result<Element, RuntimeError> {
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
