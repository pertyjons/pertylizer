//! The pattern workspace and its editor surface.
use super::*;

pub(in crate::app) fn view(ui: &Runtime, session: &Session) -> Result<Element, RuntimeError> {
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

pub(in crate::app) fn editor(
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
