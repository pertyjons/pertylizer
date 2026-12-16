//! Shared chrome and global tools. Editor content stays mounted inside the tabs.
use super::{Session, commands::Commands, keyboard, patch::PATCH_HELP, workspace::Editor};
use pert_ui::{
    EdgeMode, Icon, InlineReadout, MenuBar, MenuItem, RegionLayout, ToolEdge, ToolGroup,
    ToolWindowLayout, Toolbar, prelude::*,
};

fn unavailable(key: &str, caption: &str, icon: Icon) -> Element {
    Button::icon(icon, caption, |_| Ok(()))
        .frameless()
        .enabled(false)
        .key(key)
}

fn transport(ui: &Runtime, session: &Session) -> Result<Toolbar, RuntimeError> {
    let song = session.owner.borrow();
    let snapshot = song.core.snapshot();
    let data = snapshot.document().data();
    let nav = &session.nav;
    let transport = &data.transport;
    let bpm = transport.default_tempo.as_f64().to_string();
    let meter = format!(
        "{}/{}",
        transport.default_meter.numerator.as_u16(),
        transport.default_meter.denominator.as_u16()
    );
    let tempo = ui.signal(bpm);
    let meter = ui.signal(meter);
    let play = session.audition.clone();
    let stop = play.clone();
    let repeat = play.clone();
    let position = play.position().map(|tick| {
        let beat = tick.map_or(0, |tick| {
            tick.as_u64() / synth_project_v2::automation::SongTick::TICKS_PER_QUARTER
        });
        format!("{:03}:{:02}", beat / 4 + 1, beat % 4 + 1)
    })?;
    let audio = session.audition.clone();
    let panic = session.audition.clone();
    let transport = Toolbar::new(
        ui,
        [
            ToolGroup::new(
                "playback",
                [
                    Button::icon(Icon::PlayArrow, "Play arrangement", move |_| play.play())
                        .frameless()
                        .key("play"),
                    Button::icon(Icon::Stop, "Stop", move |_| stop.output_changed())
                        .frameless()
                        .key("stop"),
                    pert_ui::Toggle::new(repeat.repeat(), "Loop song")
                        .on_change(move |_, on| {
                            repeat.repeat_changed(on);
                            Ok(())
                        })
                        .key("loop-song"),
                    unavailable("record", "Record", Icon::Record),
                    Button::new("Panic", move |_| panic.stop()).key("audition-panic"),
                ],
            )
            .essential(),
            ToolGroup::new("navigation", [nav.navigator(ui)?]),
            ToolGroup::new(
                "tempo",
                [InlineReadout::new(tempo.read_only())
                    .label("BPM")
                    .width_hint("120")
                    .key("bpm")],
            )
            .essential(),
            ToolGroup::new(
                "song-position",
                [
                    InlineReadout::new(meter.read_only())
                        .label("Meter")
                        .width_hint("4/4")
                        .key("time-signature"),
                    InlineReadout::new(position)
                        .label("Position")
                        .width_hint("001:01")
                        .key("position"),
                ],
            ),
            ToolGroup::new(
                "audio",
                [pert_ui::Toggle::new(audio.audio(), "Audio")
                    .on_change(move |_, _| audio.output_changed())
                    .key("audio-status")],
            ),
        ],
    )?;

    Ok(transport)
}

pub(super) struct Messages {
    pub(super) file_status: Signal<String>,
    pub(super) history_warning: Signal<String>,
    pub(super) recovery_status: Signal<String>,
}

pub(super) fn build(
    ui: &Runtime,
    session: &Session,
    commands: &Commands,
    tabs: Tabs,
    file_items: Vec<MenuItem>,
    messages: Messages,
) -> Result<Element, RuntimeError> {
    let Messages {
        file_status,
        history_warning,
        recovery_status,
    } = messages;
    let transport = transport(ui, session)?;
    let global = session.nav.defaults.global.clone();
    let (keys, history) = keyboard::panels(
        ui,
        session.instruments.clone(),
        global.clone(),
        session.audition.clone(),
    )?;
    let nav = &session.nav;
    let keyboard_open = nav.defaults.keyboard_open.clone();
    let history_open = nav.defaults.history_open.clone();
    let tool_button = |key: &'static str, name: &'static str, icon, open: Signal<bool>| {
        let tools = global.clone();
        pert_ui::InlineToggle::new(open, name)
            .icon(icon)
            .on_change(move |_, visible| {
                if visible {
                    tools.expand(key)?;
                } else {
                    tools.collapse(key)?;
                }
                Ok(())
            })
            .key(format!("toggle-{key}"))
    };
    let status = ReadSignal::combine(
        (
            &file_status,
            &nav.status,
            &history_warning,
            &nav.window_status,
            &recovery_status,
        ),
        |(file, navigation, warning, window, recovery)| {
            [warning, navigation, window, recovery, file]
                .into_iter()
                .filter(|s| !s.is_empty())
                .map(String::as_str)
                .collect::<Vec<_>>()
                .join(" · ")
        },
    )?;
    let status = ReadSignal::combine((&session.audition.status(), &status), |(preview, other)| {
        if preview.is_empty() {
            other.clone()
        } else {
            format!("{preview} · {other}")
        }
    })?;
    let footer = Toolbar::new(
        ui,
        [ToolGroup::new(
            "global-tools",
            [
                tool_button(
                    "keyboard",
                    "Keyboard",
                    ui.fonts().material_icon("piano")?,
                    keyboard_open.clone(),
                ),
                tool_button(
                    "note-history",
                    "Note history",
                    ui.fonts().material_icon("queue_music")?,
                    history_open.clone(),
                ),
            ],
        )
        .essential()],
    )?;
    let message = Label::new(status.clone())
        .overflow(pert_ui::TextOverflow::Ellipsis)
        .key("status");
    let footer = pert_ui::Grid::new(
        [pert_ui::Track::CONTENT, pert_ui::Track::weighted(1.)?],
        [
            footer.key("tools"),
            Column::new([pert_ui::Tooltip::new(message, status).key("status-help")])
                .justify(pert_ui::Justify::Center)
                .align(pert_ui::Align::Stretch)
                .key("status-row"),
        ],
    )?;
    let viewport = ScrollArea::new(Element::new(
        "editor-space",
        super::layout::EditorSpace(vec![tabs.key("views")]),
    ));
    let audition = session.audition.clone();
    let tools = ToolWindowLayout::new(viewport.key("editor-viewport"))
        .center_min_height(Length::new(144.)?)
        .controller(&global)
        .on_change(move |_, change| match change.key.as_str() {
            "keyboard" => {
                if !change.expanded || change.kind == pert_ui::ToolWindowChangeKind::Mode {
                    if audition.playing_arrangement() {
                        audition.hold().set(false)?;
                    } else {
                        audition.stop()?;
                    }
                }
                keyboard_open.set(change.expanded)
            }
            "note-history" => history_open.set(change.expanded),
            _ => Ok(()),
        })
        .edge(ToolEdge::Bottom, EdgeMode::Panels)
        .window(keys)
        .window(history);
    let workspace = RegionLayout::new()
        .fixed()
        .top(transport.key("transport"))
        .center(tools.key("global-tools-layout"))
        .bottom(footer.key("status-bar"));
    let keyboard_mode = |key, label, mode| {
        let tools = global.clone();
        MenuItem::new(key, label, move |_| keyboard::show(&tools, mode))
    };
    let dock_history = global.clone();
    let menus = MenuBar::new(
        ui,
        vec![
            MenuItem::submenu("file", "File", file_items),
            MenuItem::submenu("edit", "Edit", commands.menu(ui)?),
            MenuItem::submenu(
                "view",
                "View",
                vec![
                    MenuItem::submenu("previews", "Workspace previews", commands.previews(ui)?),
                    MenuItem::submenu("layout", "Layout", super::layout::menu(nav)),
                    keyboard_mode("dock", "Dock keyboard", pert_ui::ToolWindowMode::Docked),
                    keyboard_mode("float", "Float keyboard", pert_ui::ToolWindowMode::Floating),
                    keyboard_mode(
                        "window",
                        "Open keyboard in separate window",
                        pert_ui::ToolWindowMode::Window,
                    ),
                    MenuItem::new("hide", "Hide keyboard", move |_| {
                        global.collapse("keyboard").map(|_| ())
                    }),
                    MenuItem::new("dock-history", "Dock note history", move |_| {
                        dock_history.set_mode("note-history", pert_ui::ToolWindowMode::Docked)?;
                        dock_history.set_overlay("note-history", false)?;
                        dock_history.expand("note-history").map(|_| ())
                    }),
                ],
            ),
            MenuItem::submenu(
                "settings",
                "Settings",
                vec![MenuItem::new("audio", "Audio…", |_| Ok(())).disabled()],
            ),
            MenuItem::submenu(
                "help",
                "Help",
                vec![
                    MenuItem::submenu(
                        "patch-help",
                        "Patch controls",
                        PATCH_HELP
                            .into_iter()
                            .enumerate()
                            .map(|(i, line)| {
                                MenuItem::new(format!("hint-{i}"), line, |_| Ok(())).disabled()
                            })
                            .chain([MenuItem::new(
                                "open-patch",
                                "Open Patch Editor",
                                nav.open(Editor::Patch),
                            )])
                            .collect::<Vec<_>>(),
                    ),
                    MenuItem::new("about", "About Pertylizer Studio", |_| Ok(())).disabled(),
                ],
            ),
        ],
    )?
    .content(workspace.key("workspace"));

    Ok(Element::new(
        "window-feedback",
        super::layout::WindowFeedback {
            defaults: nav.defaults.clone(),
            requests: nav.requests.clone(),
            status: nav.window_status.clone(),
            children: vec![
                pert_ui::CommandPalette::new(session.palette.clone(), menus.key("menu"))
                    .key("command-palette"),
            ],
        },
    ))
}
