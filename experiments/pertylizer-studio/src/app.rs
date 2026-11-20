use crate::views::patch::PatchCanvas;
use pert_ui::{
    Icon, InlineReadout, MenuBar, MenuItem, RegionLayout, ToolGroup, Toolbar, prelude::*,
    testing::*,
};

fn unavailable(key: &str, caption: &str, icon: Icon) -> Element {
    Button::icon(icon, caption, |_| Ok(()))
        .frameless()
        .enabled(false)
        .key(key)
}

pub(crate) fn mount(ui: &mut Runtime) -> Result<WidgetId, RuntimeError> {
    let tempo = ui.signal("120".to_owned());
    let meter = ui.signal("4/4".to_owned());
    let position = ui.signal("001:01".to_owned());
    let audio_status = ui.signal("Disconnected".to_owned());
    let transport = Toolbar::new(
        ui,
        [
            ToolGroup::new(
                "playback",
                [
                    unavailable("play", "Play", Icon::PlayArrow),
                    unavailable("stop", "Stop", Icon::Stop),
                    unavailable("record", "Record", Icon::Record),
                ],
            )
            .essential(),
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
                    InlineReadout::new(position.read_only())
                        .label("Position")
                        .width_hint("001:01")
                        .key("position"),
                ],
            ),
            ToolGroup::new(
                "audio",
                [InlineReadout::new(audio_status.read_only())
                    .label("Audio")
                    .width_hint("Disconnected")
                    .key("audio-status")],
            ),
        ],
    )?;
    let patch = RegionLayout::new()
        .top(Label::new("Warm Pad  /  Example patch").key("instrument"))
        .left(Column::new([
            Label::new("INSTRUMENTS").key("heading"),
            Label::new("Warm Pad").key("warm-pad"),
            Label::new("One example instrument").key("scope"),
        ]).key("instruments"))
        .left_resizable(true)
        .center(Element::new("canvas", PatchCanvas::new(ui)?))
        .bottom(Label::new("Drag module titles • Middle-drag / wheel to pan • Ctrl/Cmd+wheel to zoom • Home to reset • Esc to cancel").key("help"));
    let tabs = Tabs::new([
        Tab::new("start", "Start", Label::new("Pertylizer Studio\n\nA disposable workspace experiment.\nOpen Patch Editor to explore the example patch.\nDrag a view tab out to open its own window; close it to return.\n\nNo audio, project loading or saving is connected.").key("welcome")).detachable(false),
        Tab::new("patch", "Patch Editor", patch.key("patch-view")),
        Tab::new("piano-roll", "Piano Roll", Label::new("Piano Roll\n\nThis view is reserved for the next experiment.\nYou can detach it to try a multi-window workspace.").key("placeholder")),
        Tab::new("mixer", "Mixer", Label::new("Mixer\n\nThis view is reserved for the next experiment.\nNo meters or faders are connected.").key("placeholder")),
    ]).selected("patch").detachable(true);
    let workspace = RegionLayout::new()
        .fixed()
        .top(transport.key("transport"))
        .center(tabs.key("views"))
        .bottom(
            Label::new("UI experiment • Audio disconnected • Changes last for this session")
                .key("status"),
        );
    let menus = MenuBar::new(
        ui,
        vec![
            MenuItem::submenu(
                "file",
                "File",
                vec![
                    MenuItem::new("open", "Open…", |_| Ok(())).disabled(),
                    MenuItem::new("save", "Save", |_| Ok(())).disabled(),
                ],
            ),
            MenuItem::submenu(
                "edit",
                "Edit",
                vec![
                    MenuItem::new("undo", "Undo", |_| Ok(())).disabled(),
                    MenuItem::new("redo", "Redo", |_| Ok(())).disabled(),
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
                vec![MenuItem::new("about", "About Pertylizer Studio", |_| Ok(())).disabled()],
            ),
        ],
    )?
    .content(workspace.key("workspace"));
    ui.mount_tree(menus.key("studio"))
}

pub(crate) fn capture(file: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Runtime::new();
    ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
    mount(&mut ui)?;
    Driver::new(&mut ui).settle()?;
    ui.set_capture_support(true);
    let pending = ui.request_capture(CaptureRequest::new(CaptureTarget::window(
        &ui.primary_window(),
    )));
    Driver::new(&mut ui).settle()?;
    CpuRenderer::new().serve_captures(&mut ui);
    let capture = pending.try_reply()?.value?;
    std::fs::write(file, capture.image.encode_png())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use pert_ui::host::HostIntegration;
    use pert_ui::{NativeWindowOptions, Point, PointerButton, PointerEvent, PointerKind};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    fn pointer(ui: &mut Runtime, point: Point, kind: PointerKind) -> TestResult {
        ui.pointer_input(PointerEvent::new(point, kind))?;
        Driver::new(ui).settle()?;
        Ok(())
    }

    #[test]
    fn filter_cables_meet_the_painted_ports_through_drag_and_zoom() -> TestResult {
        use pert_ui::{PathElement, component::DrawCommand};
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let filter = ui.find_descendant(&root, "filter")?.ok_or("filter")?;
        let input = ui
            .find_descendant(&filter, "input-0")?
            .ok_or("audio input")?;
        let output = ui
            .find_descendant(&filter, "output-0")?
            .ok_or("audio output")?;
        let verify = |ui: &mut Runtime| -> TestResult {
            let left = ui.bounds(&input)?.ok_or("input bounds")?;
            let right = ui.bounds(&output)?.ok_or("output bounds")?;
            for key in [
                "cutoff-knob",
                "cutoff-field",
                "model",
                "mode",
                "resonance",
                "drive",
                "morph",
                "key_tracking",
                "envelope_amount",
                "cutoff_mod",
            ] {
                let field = ui.find_descendant(&filter, key)?.ok_or("filter control")?;
                let body = ui.bounds(&field)?.ok_or("control bounds")?;
                assert!(
                    left.x() + left.width() <= body.x() && body.x() + body.width() <= right.x(),
                    "{key} outside middle column"
                );
            }
            let scene = ui.paint()?;
            let title = ui
                .find_descendant(&filter, "title")?
                .ok_or("filter title")?;
            let footer = ui
                .find_descendant(&filter, "footer")?
                .ok_or("filter footer")?;
            let title = ui.bounds(&title)?.ok_or("title bounds")?;
            let footer = ui.bounds(&footer)?.ok_or("footer bounds")?;
            for edge in [left.x() + left.width(), right.x()] {
                assert!(
                    scene
                        .commands()
                        .iter()
                        .any(|cmd| matches!(cmd,DrawCommand::FillRect {rect,..}
                            if rect.x() <= edge+0.1 && rect.x()+rect.width() >= edge-0.1
                            && rect.width() < 2.0 && rect.y()>title.y()+title.height()
                            && rect.y()<left.y() && rect.y()+rect.height()>left.y()+left.height()
                            && rect.y()+rect.height()<footer.y()
                        )),
                    "missing body divider"
                );
            }
            let socket_center = |hit: pert_ui::Rect| {
                scene.commands().iter().find_map(|command| {
                    let DrawCommand::DrawShape {
                        geometry: pert_ui::ShapeGeometry::Rect { rect, .. },
                        border: Some(_),
                        ..
                    } = command
                    else {
                        return None;
                    };
                    let x = rect.x() + rect.width() / 2.0;
                    let y = rect.y() + rect.height() / 2.0;
                    (rect.width() == rect.height() && hit.contains(Point::new(x, y).ok()?))
                        .then_some((x, y))
                })
            };
            let incoming = socket_center(left).ok_or("painted input ring")?;
            let outgoing = socket_center(right).ok_or("painted output ring")?;
            let mut found = [false; 2];
            for cmd in scene.commands() {
                let DrawCommand::DrawVector {
                    vector,
                    origin,
                    scale,
                    ..
                } = cmd
                else {
                    continue;
                };
                let geometry = scene.vector(*vector).ok_or("vector")?;
                let [
                    PathElement::Move(start),
                    PathElement::Line(_),
                    PathElement::Line(_),
                    PathElement::Line(end),
                ] = geometry.path().elements()
                else {
                    continue;
                };
                for (i, point, (x, y)) in [(0, end, incoming), (1, start, outgoing)] {
                    found[i] |= (origin.x() + point.x() * scale - x).abs() < 0.1
                        && (origin.y() + point.y() * scale - y).abs() < 0.1;
                }
            }
            assert_eq!(found, [true, true]);
            Ok(())
        };
        verify(&mut ui)?;
        let frame = ui.bounds(&filter)?.ok_or("frame")?;
        let start = Point::new(frame.x() + 40.0, frame.y() + 18.0)?;
        let end = Point::new(start.x() + 24.0, start.y() + 30.0)?;
        pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, end, PointerKind::Move)?;
        verify(&mut ui)?;
        pointer(&mut ui, end, PointerKind::Release(PointerButton::Primary))?;
        pointer(
            &mut ui,
            start,
            PointerKind::Pinch(pert_ui::Magnification::new(1.25)?),
        )?;
        assert!(ui.bounds(&filter)?.ok_or("zoomed frame")?.width() > frame.width());
        verify(&mut ui)?;
        let pan_start = Point::new(205.0, 180.0)?;
        let pan_end = Point::new(221.0, 189.0)?;
        pointer(
            &mut ui,
            pan_start,
            PointerKind::Press(PointerButton::Middle),
        )?;
        pointer(&mut ui, pan_end, PointerKind::Move)?;
        verify(&mut ui)?;
        pointer(
            &mut ui,
            pan_end,
            PointerKind::Release(PointerButton::Middle),
        )?;
        pointer(&mut ui, pan_end, PointerKind::Scroll(Point::new(5.0, 7.0)?))?;
        verify(&mut ui)?;
        Ok(())
    }

    #[test]
    fn compact_dial_drag_updates_the_readout_and_script_source() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let dial = ui.find_descendant(&root, "cutoff-knob")?.ok_or("dial")?;
        let field = ui.find_descendant(&root, "cutoff-field")?.ok_or("field")?;
        let source = ui.find_descendant(&root, "source")?.ok_or("source")?;
        let bounds = ui.bounds(&dial)?.ok_or("dial bounds")?;
        let readout = ui.bounds(&field)?.ok_or("value bounds")?;
        assert!(bounds.y() + bounds.height() <= readout.y());
        let driver = Driver::new(&mut ui);
        let initial = driver.semantics(&field)?.value;
        let initial_source = driver.semantics(&source)?.name;
        let start = Point::new(
            bounds.x() + bounds.width() / 2.0,
            bounds.y() + bounds.height() / 2.0,
        )?;
        let end = Point::new(start.x(), start.y() - 12.0)?;
        pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, end, PointerKind::Move)?;
        pointer(&mut ui, end, PointerKind::Release(PointerButton::Primary))?;
        let driver = Driver::new(&mut ui);
        assert_ne!(driver.semantics(&field)?.value, initial);
        assert_ne!(driver.semantics(&source)?.name, initial_source);
        Ok(())
    }

    #[test]
    fn cutoff_and_script_follow_committed_edits_and_declaration_order() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let find = |key| {
            ui.find_descendant(&root, key)?
                .ok_or(RuntimeError::Unmounted)
        };
        let field = find("cutoff-field")?;
        let knob = find("cutoff-knob")?;
        let readout = find("source")?;
        let depth = find("knob-0")?;
        let offset = find("knob-1")?;
        let swap = find("swap")?;
        let mut driver = Driver::new(&mut ui);
        let initial = driver.semantics(&knob)?.value;
        driver.click(&field)?;
        driver.type_text("1234")?;
        driver.key(KeyCode::Escape)?;
        assert_eq!(driver.semantics(&knob)?.value, initial);
        driver.click(&field)?;
        driver.type_text("1234")?;
        driver.key(KeyCode::Enter)?;
        assert_eq!(
            driver.semantics(&readout)?.name.as_deref(),
            Some("Filter cutoff: 1234 Hz")
        );
        assert_ne!(driver.semantics(&knob)?.value, initial);
        let default_depth = driver.semantics(&depth)?.value;
        let bounds = driver.runtime().bounds(&depth)?.ok_or("depth bounds")?;
        let point = Point::new(
            bounds.x() + bounds.width() - 12.0,
            bounds.y() + bounds.height() / 2.0,
        )?;
        pointer(&mut ui, point, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, point, PointerKind::Release(PointerButton::Primary))?;
        let mut driver = Driver::new(&mut ui);
        driver.type_text("0.75")?;
        driver.key(KeyCode::Enter)?;
        let accepted_depth = driver.semantics(&depth)?;
        assert_ne!(accepted_depth.value, default_depth);
        let above = |ui: &Runtime| -> Result<bool, Box<dyn std::error::Error>> {
            Ok(ui.bounds(&depth)?.ok_or("depth bounds")?.y()
                < ui.bounds(&offset)?.ok_or("offset bounds")?.y())
        };
        assert!(above(driver.runtime())?);
        driver.click(&swap)?;
        assert!(!above(driver.runtime())?);
        assert_eq!(driver.semantics(&depth)?.value, accepted_depth.value);
        assert_eq!(driver.semantics(&depth)?.name, accepted_depth.name);
        assert!(driver.runtime().validation_report().issues.is_empty());
        Ok(())
    }

    #[test]
    fn module_drag_survives_detach_and_redock() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let canvas = ui.find_descendant(&root, "canvas")?.ok_or("canvas")?;
        let oscillator = ui
            .find_descendant(&canvas, "oscillator")?
            .ok_or("oscillator")?;
        let before = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let start = Point::new(before.x() + 50.0, before.y() + 20.0)?;
        let end = Point::new(start.x() + 60.0, start.y() + 35.0)?;
        pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, end, PointerKind::Move)?;
        pointer(&mut ui, end, PointerKind::Release(PointerButton::Primary))?;
        let moved = ui.bounds(&oscillator)?.ok_or("moved")?;
        assert!((moved.x() - before.x() - 60.0).abs() < 0.01);
        assert!((moved.y() - before.y() - 35.0).abs() < 0.01);

        let tabs = ui.find_descendant(&root, "views")?.ok_or("tabs")?;
        ui.reveal_child(&tabs, "mixer")?;
        Driver::new(&mut ui).settle()?;
        ui.reveal_child(&tabs, "patch")?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.bounds(&oscillator)?, Some(moved));

        // Host-level simulation checks retained ownership, not native OS behavior.
        let patch = ui.find(&tabs, &["patch"])?.ok_or("patch tab")?;
        let prepared = ui.prepare_detach(&patch, NativeWindowOptions::new("Patch Editor")?)?;
        let window = ui.commit_detach(prepared)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.native_windows().len(), 2);
        assert_eq!(
            ui.find_descendant(&patch, "oscillator")?,
            Some(oscillator.clone())
        );
        ui.redock(&window)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.native_windows().len(), 1);
        assert_eq!(ui.bounds(&oscillator)?, Some(moved));
        Ok(())
    }

    #[test]
    fn interrupted_drag_restores_position_and_transport_is_disabled() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let oscillator = ui
            .find_descendant(&root, "oscillator")?
            .ok_or("oscillator")?;
        let before = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let start = Point::new(before.x() + 40.0, before.y() + 20.0)?;
        pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
        pointer(
            &mut ui,
            Point::new(start.x() + 70.0, start.y())?,
            PointerKind::Move,
        )?;
        ui.command_key_input(CommandKeyInput::new(
            KeyCode::Escape,
            KeyAction::Press,
            CommandKey::Named(KeyCode::Escape),
        ))?;
        ui.command_key_input(CommandKeyInput::new(
            KeyCode::Escape,
            KeyAction::Release,
            CommandKey::Named(KeyCode::Escape),
        ))?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.bounds(&oscillator)?, Some(before));
        for key in ["play", "stop", "record"] {
            let button = ui.find_descendant(&root, key)?.ok_or("transport button")?;
            assert!(Driver::new(&mut ui).semantics(&button)?.disabled);
        }
        Ok(())
    }

    #[test]
    fn pan_and_zoom_preserve_content_coordinates() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        assert!(ui.validation_report().issues.is_empty());
        let canvas = ui.find_descendant(&root, "canvas")?.ok_or("canvas")?;
        let oscillator = ui
            .find_descendant(&root, "oscillator")?
            .ok_or("oscillator")?;
        let before = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let bounds = ui.bounds(&canvas)?.ok_or("canvas bounds")?;
        let anchor = Point::new(bounds.x() + 10.0, bounds.y() + 10.0)?;
        let pan_end = Point::new(anchor.x() + 30.0, anchor.y() + 20.0)?;
        pointer(&mut ui, anchor, PointerKind::Press(PointerButton::Middle))?;
        pointer(&mut ui, pan_end, PointerKind::Move)?;
        pointer(
            &mut ui,
            pan_end,
            PointerKind::Release(PointerButton::Middle),
        )?;
        let panned = ui.bounds(&oscillator)?.ok_or("panned")?;
        assert!((panned.x() - before.x() - 30.0).abs() < 0.01);
        pointer(
            &mut ui,
            anchor,
            PointerKind::Pinch(pert_ui::Magnification::new(1.5)?),
        )?;
        let zoomed = ui.bounds(&oscillator)?.ok_or("zoomed")?;
        assert!((zoomed.width() - before.width() * 1.5).abs() < 0.01);
        let from = Point::new(zoomed.x() + 40.0, zoomed.y() + 20.0)?;
        let to = Point::new(from.x() + 60.0, from.y())?;
        pointer(&mut ui, from, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, to, PointerKind::Move)?;
        pointer(&mut ui, to, PointerKind::Release(PointerButton::Primary))?;
        let moved = ui.bounds(&oscillator)?.ok_or("moved")?;
        assert!((moved.x() - zoomed.x() - 60.0).abs() < 0.01);
        ui.command_key_input(CommandKeyInput::new(
            KeyCode::Home,
            KeyAction::Press,
            CommandKey::Named(KeyCode::Home),
        ))?;
        ui.command_key_input(CommandKeyInput::new(
            KeyCode::Home,
            KeyAction::Release,
            CommandKey::Named(KeyCode::Home),
        ))?;
        Driver::new(&mut ui).settle()?;
        let reset = ui.bounds(&oscillator)?.ok_or("reset")?;
        assert!((reset.x() - before.x() - 40.0).abs() < 0.01);
        assert_eq!(reset.width(), before.width());
        assert!(ui.validation_report().issues.is_empty());
        Ok(())
    }

    #[test]
    fn overlapping_modules_drag_the_module_painted_on_top() -> TestResult {
        use pert_ui::component::DrawCommand;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let oscillator = ui
            .find_descendant(&root, "oscillator")?
            .ok_or("oscillator")?;
        let filter = ui.find_descendant(&root, "filter")?.ok_or("filter")?;
        let bounds = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let from = Point::new(bounds.x() + 30.0, bounds.y() + 20.0)?;
        let to = Point::new(from.x() + 150.0, from.y())?;
        pointer(&mut ui, from, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, to, PointerKind::Move)?;
        pointer(&mut ui, to, PointerKind::Release(PointerButton::Primary))?;
        let oscillator_before = ui.bounds(&oscillator)?.ok_or("oscillator bounds")?;
        let filter_before = ui.bounds(&filter)?.ok_or("filter bounds")?;
        // Inspect actual painted heading glyph order, not the canvas's own
        // priority implementation: the later heading belongs to the top card.
        let scene = ui.paint()?;
        let heading = |bounds: pert_ui::Rect| {
            scene.commands().iter().position(|command| match command {
                DrawCommand::DrawMask { rect, .. } => {
                    rect.x() > bounds.x()
                        && rect.x() < bounds.x() + 35.0
                        && rect.y() > bounds.y()
                        && rect.y() < bounds.y() + 20.0
                }
                _ => false,
            })
        };
        assert!(
            heading(oscillator_before).ok_or("oscillator heading")?
                < heading(filter_before).ok_or("filter heading")?
        );
        let overlap = Point::new(filter_before.x() + 30.0, filter_before.y() + 20.0)?;
        let end = Point::new(overlap.x() + 30.0, overlap.y() + 20.0)?;
        pointer(&mut ui, overlap, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, end, PointerKind::Move)?;
        pointer(&mut ui, end, PointerKind::Release(PointerButton::Primary))?;
        assert_eq!(ui.bounds(&oscillator)?, Some(oscillator_before));
        let filter_after = ui.bounds(&filter)?.ok_or("moved filter")?;
        assert!((filter_after.x() - filter_before.x() - 30.0).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn module_content_and_menu_do_not_drag_the_title() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let module = ui.find_descendant(&root, "oscillator")?.ok_or("module")?;
        let before = ui.bounds(&module)?.ok_or("bounds")?;
        let from = Point::new(before.x() + 40.0, before.y() + 80.0)?;
        let to = Point::new(from.x() + 50.0, from.y() + 20.0)?;
        pointer(&mut ui, from, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, to, PointerKind::Move)?;
        pointer(&mut ui, to, PointerKind::Release(PointerButton::Primary))?;
        assert_eq!(ui.bounds(&module)?, Some(before));
        let menu = ui.find_descendant(&module, "options")?.ok_or("options")?;
        let footer = ui.find_descendant(&module, "footer")?.ok_or("footer")?;
        let status = ui.find_descendant(&footer, "status")?.ok_or("status")?;
        let visible = |ui: &Runtime| -> Result<bool, Box<dyn std::error::Error>> {
            let result = ui.query(&InspectionQuery::components(Selector::id(
                ui.inspection_id(&status)?,
            )));
            Ok(result
                .components
                .first()
                .ok_or("status inspection")?
                .visible)
        };
        let mut driver = Driver::new(&mut ui);
        let trigger = driver.exposed_part(&menu, "trigger")?;
        driver.click(&trigger)?;
        let items = driver.exposed_part(&menu, "items")?;
        driver.click_item(&items, 0)?;
        assert_eq!(driver.runtime().bounds(&module)?, Some(before));
        assert!(!visible(driver.runtime())?);
        driver.click(&trigger)?;
        driver.click_item(&items, 0)?;
        assert!(visible(driver.runtime())?);
        assert!(driver.runtime().validation_report().issues.is_empty());
        Ok(())
    }
}
