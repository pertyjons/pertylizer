mod files;
pub(crate) mod palette;
use crate::views::{outline, patch::PatchCanvas};
use pert_ui::{
    EdgeMode, Icon, InlineReadout, ListSelection, MenuBar, MenuItem, RegionLayout, SelectionMode,
    ToolEdge, ToolGroup, ToolWindow, ToolWindowLayout, Toolbar, Tree, TreeController, TreeSource,
    prelude::*, testing::*,
};
use std::{path::PathBuf, rc::Rc};

fn unavailable(key: &str, caption: &str, icon: Icon) -> Element {
    Button::icon(icon, caption, |_| Ok(()))
        .frameless()
        .enabled(false)
        .key(key)
}

pub(crate) fn mount(ui: &mut Runtime) -> Result<WidgetId, RuntimeError> {
    let song = crate::song::Song::open().map_err(pert_ui::ApplicationError::from)?;
    mount_workspace(ui, Some(song))
}

pub(crate) fn mount_workspace(
    ui: &mut Runtime,
    song: Option<crate::song::Song>,
) -> Result<WidgetId, RuntimeError> {
    mount_document(ui, song, None, None, "studio".into())
}

pub(crate) fn mount_document(
    ui: &mut Runtime,
    song: Option<crate::song::Song>,
    path: Option<PathBuf>,
    endpoint: Option<Rc<crate::mcp::Endpoint>>,
    root_key: String,
) -> Result<WidgetId, RuntimeError> {
    let owner = song.map(|song| Rc::new(std::cell::RefCell::new(song)));
    let song = owner.as_ref().map(|owner| owner.borrow());
    let (bpm, meter) = song.as_ref().map_or_else(
        || ("120".to_owned(), "4/4".to_owned()),
        |s| {
            let snapshot = s.core.snapshot();
            let tr = &snapshot.document().data().transport;
            (
                tr.default_tempo.as_f64().to_string(),
                format!(
                    "{}/{}",
                    tr.default_meter.numerator.as_u16(),
                    tr.default_meter.denominator.as_u16()
                ),
            )
        },
    );
    let tempo = ui.signal(bpm);
    let meter = ui.signal(meter);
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
    let selection = ListSelection::new(ui, SelectionMode::Single);
    let instrument_selection = ListSelection::new(ui, SelectionMode::Single);
    let modules = std::rc::Rc::new(TreeController::new(
        ui,
        selection.clone(),
        TreeSource::new(outline::Outline::default()),
    )?);
    let panels = pert_ui::ToolWindowController::new();
    let mut inventory = Vec::new();
    let mut canvases = Vec::new();
    let mut editors = std::collections::BTreeMap::new();
    let mounted = std::rc::Rc::new(std::cell::RefCell::new(None));
    let default;
    let project_title;
    if let Some(song) = song.as_ref() {
        project_title = if song.case.is_some() {
            "Connection lab".to_owned()
        } else {
            song.core.snapshot().document().data().metadata.name.clone()
        };
        let owner = owner.as_ref().ok_or(RuntimeError::Unmounted)?;
        let snapshot = song.core.snapshot();
        let data = snapshot.document().data();
        default = data
            .instruments
            .iter()
            .find(|i| i.name == "Carpenter Pulse Bass")
            .or_else(|| data.instruments.first())
            .map(|i| format!("instrument-{}", i.id.as_u64()))
            .unwrap_or_default();
        for instrument in &data.instruments {
            let key = format!("instrument-{}", instrument.id.as_u64());
            let layouts: Vec<_> = data
                .editor
                .layouts
                .iter()
                .filter(|layout| match layout.scope {
                    synth_project_v2::editor::EditorLayoutScope::Instrument { instrument: id } => {
                        id == instrument.id
                    }
                    synth_project_v2::editor::EditorLayoutScope::Graph { graph } => {
                        graph == instrument.patch.graph.id || graph == instrument.channel.inserts.id
                    }
                })
                .flat_map(|l| l.nodes.iter().cloned())
                .collect();
            let canvas = PatchCanvas::instrument(
                ui,
                selection.clone(),
                owner.clone(),
                instrument,
                &layouts,
                &modules,
                &panels,
            )
            .map_err(pert_ui::ApplicationError::from)?;
            let tree = std::rc::Rc::new(std::cell::RefCell::new(canvas.module_tree()));
            editors.insert(
                key.clone(),
                palette::InstrumentEditor {
                    song: owner.clone(),
                    id: instrument.id,
                    layouts,
                    tree: tree.clone(),
                    memory: canvas.session(),
                },
            );
            inventory.push(outline::BrowserInstrument {
                key: key.clone(),
                name: instrument.name.clone(),
                category: instrument.category,
                modules: tree,
            });
            canvases.push(
                pert_ui::Container::new(Element::new(key.clone(), canvas))
                    .key(format!("slot-{key}")),
            );
        }
    } else {
        project_title = "Control Lab".to_owned();
        default = outline::WARM_PAD.to_owned();
        let canvas = PatchCanvas::new(ui, selection.clone())?;
        inventory.push(outline::BrowserInstrument {
            key: default.clone(),
            name: "Warm Pad".into(),
            category: synth_project_v2::document::InstrumentCategory::Pad,
            modules: std::rc::Rc::new(std::cell::RefCell::new(canvas.module_tree())),
        });
        canvases.push(Element::new(default.clone(), canvas));
    }
    let patch_modules = inventory
        .iter()
        .find(|i| i.key == default)
        .map(|item| item.modules.borrow().clone())
        .unwrap_or_else(|| TreeSource::new(outline::Outline::default()));
    let instrument_tree = outline::instruments(&inventory);
    let groups = pert_ui::TreeItems::roots(&instrument_tree);
    let instruments = TreeController::new(
        ui,
        instrument_selection.clone(),
        TreeSource::new(instrument_tree),
    )?;
    for group in groups {
        instruments.set_expanded(&group, true)?;
    }
    instrument_selection.set_active(Some(default.clone()))?;
    modules.set_source(patch_modules)?;
    for group in [
        "Generators",
        "Processors",
        "Modulators",
        "Outputs",
        "Inserts",
    ] {
        modules.set_expanded(group, true)?;
    }
    let browser = modules.clone();
    let names: std::collections::BTreeMap<_, _> = inventory
        .iter()
        .map(|i| (i.key.clone(), i.name.clone()))
        .collect();
    let heading = instrument_selection.active().map(move |key| {
        key.as_ref().and_then(|k| names.get(k)).map_or_else(
            || project_title.to_owned(),
            |name| format!("{project_title}  /  {name}"),
        )
    })?;

    let projection = Rc::new(palette::Palette {
        instruments: editors,
        root: mounted.clone(),
        active: instrument_selection.active(),
        selection: selection.clone(),
        browser: modules.clone(),
        panels: panels.clone(),
    });
    let palette = (!projection.instruments.is_empty()).then(|| projection.clone().element(ui));
    let mcp_document = endpoint.as_ref().and_then(|_| {
        owner
            .as_ref()
            .map(|owner| crate::mcp::OpenDocument::new(owner.clone(), projection.clone()))
    });
    let canvas = InstrumentViews {
        children: canvases,
        active: instrument_selection.active(),
        selected: Some(default.clone()),
    };
    let instrument_tree = Tree::new(&instruments, 26.0)?.on_selection_change(move |_, change| {
        selection.clear()?;
        let source = inventory
            .iter()
            .find(|item| Some(item.key.as_str()) == change.active.as_deref())
            .map(|item| item.modules.borrow().clone())
            .unwrap_or_else(|| TreeSource::new(outline::Outline::default()));
        browser.set_source(source)
    });
    let editor = ToolWindowLayout::new(Element::new("canvas", canvas))
        .controller(&panels)
        .edge(ToolEdge::Left, EdgeMode::Stripe)
        .window(
            ToolWindow::new(
                "instruments",
                "Instruments",
                instrument_tree.key("instrument-tree"),
            )
            .icon(Icon::Tune)
            .extent(Length::new(224.0)?)
            .expanded(true),
        )
        .window(
            ToolWindow::new(
                "modules",
                "Modules",
                Tree::new(&modules, 32.0)?.key("module-tree"),
            )
            .group(pert_ui::StripeGroup::End)
            .icon(Icon::Folder)
            .extent(Length::new(224.0)?)
            .expanded(true),
        );
    let header = vec![
        Label::new(heading).key("instrument"),
        Button::new("Show both panels", move |_| {
            for (key, group) in [
                ("instruments", pert_ui::StripeGroup::Start),
                ("modules", pert_ui::StripeGroup::End),
            ] {
                panels.move_to(key, ToolEdge::Left, group)?;
                panels.set_mode(key, pert_ui::ToolWindowMode::Docked)?;
                panels.set_overlay(key, false)?;
                panels.expand(key)?;
            }
            Ok(())
        })
        .frameless()
        .key("show-both-panels"),
    ];
    let patch = RegionLayout::new()
        .top(Row::new(header.into_iter().chain(palette).collect::<Vec<_>>()).key("patch-heading"))
        .center(editor.key("editor"))
        .bottom(Label::new("Drag module titles • Middle-drag / wheel to pan • Ctrl/Cmd+wheel to zoom • Home to reset • Esc to cancel").key("help"));
    let mut tab_views = vec![
        Tab::new("start", "Start", Label::new("Pertylizer Studio\n\nA disposable workspace experiment.\nOpen Patch Editor to explore the example patch.\nDrag a view tab out to open its own window; close it to return.\n\nOpen and save native V2 projects from the File menu.").key("welcome")).detachable(false),
        Tab::new("patch", "Patch Editor", patch.key("patch-view")),
        Tab::new("piano-roll", "Piano Roll", Label::new("Piano Roll\n\nThis view is reserved for the next experiment.\nYou can detach it to try a multi-window workspace.").key("placeholder")),
        Tab::new("mixer", "Mixer", Label::new("Mixer\n\nThis view is reserved for the next experiment.\nNo meters or faders are connected.").key("placeholder")),
    ];
    if let Some(owner) = owner.as_ref() {
        let view = crate::views::parameter_browser::other_graphs(ui, owner.clone())?;
        tab_views.push(Tab::new(
            "parameters",
            "Project parameters",
            pert_ui::Container::new(view).key("other-graphs"),
        ));
    }
    let tabs = Tabs::new(tab_views).selected("patch").detachable(true);
    let file_status = ui.signal("Audio disconnected".to_owned());
    let workspace = RegionLayout::new()
        .fixed()
        .top(transport.key("transport"))
        .center(tabs.key("views"))
        .bottom(Label::new(file_status.read_only()).key("status"));
    drop(song);
    let files = owner
        .map(|owner| files::Files::new(ui, owner, path, file_status, mcp_document.clone()))
        .transpose()?;
    let file_items = files.as_ref().map(files::Files::menu).unwrap_or_else(|| {
        vec![
            MenuItem::new("open", "Open…", |_| Ok(())).disabled(),
            MenuItem::new("save", "Save", |_| Ok(())).disabled(),
        ]
    });
    let menus = MenuBar::new(
        ui,
        vec![
            MenuItem::submenu("file", "File", file_items),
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
    let element = match files {
        Some(files) => files.wrap(
            ui,
            menus.key("menu"),
            mounted.clone(),
            endpoint.clone(),
            root_key,
        ),
        None => menus.key(root_key),
    };
    let root = ui.mount_tree(element)?;
    if let (Some(endpoint), Some(mcp_document)) = (&endpoint, &mcp_document) {
        endpoint.attach(mcp_document);
    }
    mounted.replace(Some(root.clone()));
    Ok(root)
}

struct InstrumentViews {
    children: Vec<Element>,
    active: ReadSignal<Option<String>>,
    selected: Option<String>,
}
impl pert_ui::component::Component for InstrumentViews {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.children)
    }
    fn update(&mut self, cx: &mut pert_ui::component::UpdateContext) -> Result<(), RuntimeError> {
        self.selected = cx.read(&self.active)?;
        Ok(())
    }
    fn child_visible(&self, key: &str) -> bool {
        self.selected.as_deref() == Some(key.strip_prefix("slot-").unwrap_or(key))
    }
    fn measure(
        &self,
        _: &pert_ui::component::MeasureContext<'_>,
        space: pert_ui::component::Constraints,
    ) -> Result<Size, RuntimeError> {
        Ok(Size::new(
            space.width().unwrap_or(1000.0),
            space.height().unwrap_or(600.0),
        )?)
    }
    fn arrange(
        &self,
        cx: &mut pert_ui::component::ArrangeContext<'_>,
        size: Size,
    ) -> Result<(), RuntimeError> {
        for i in 0..cx.len() {
            cx.place(i, pert_ui::Rect::from_size(size))?;
        }
        Ok(())
    }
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
    fn stockholm_new_oscillator_and_filter_reach_the_existing_amplifier() -> TestResult {
        let song = crate::song::Song::open().map_err(|e| e as Box<dyn std::error::Error>)?;
        let initial = song.core.snapshot();
        let bass = initial
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.name == "Carpenter Pulse Bass")
            .ok_or("bass")?;
        let amp = bass
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| {
                matches!(
                    n.definition,
                    synth_project_v2::graph::NodeDefinition::Amplifier(_)
                )
            })
            .ok_or("amp")?
            .id;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1650., 1000., 1.)?)?;
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        let choose = |ui: &mut Runtime, button: &str, query: &str| -> TestResult {
            let action = ui.find_descendant(&root, button)?.ok_or("action")?;
            let mut d = Driver::new(ui);
            d.click(&action)?;
            d.type_text(query)?;
            d.key(KeyCode::Enter)?;
            d.settle()?;
            Ok(())
        };
        let selected = |ui: &Runtime| {
            ui.inspect().components.into_iter().find_map(|c| {
                match c.details.properties.get("selected_module") {
                    Some(pert_ui::InspectValue::Text(s)) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                }
            })
        };
        choose(&mut ui, "add-module", "Oscillator")?;
        let osc = selected(&ui).ok_or("new oscillator")?;
        choose(&mut ui, "add-module", "Filter")?;
        let filter = selected(&ui).ok_or("new filter")?;
        let socket = |card: &str, key: &str| -> Result<Point, Box<dyn std::error::Error>> {
            let card = ui.find_descendant(&root, card)?.ok_or("card")?;
            let port = ui.find_descendant(&card, key)?.ok_or("socket")?;
            let r = ui.bounds(&port)?.ok_or("socket bounds")?;
            Ok(Point::new(r.x() + r.width() / 2., r.y() + r.height() / 2.)?)
        };
        let origin = socket(&osc, "output-0")?;
        let target = socket(&filter, "input-0")?;
        let filter_out = socket(&filter, "output-2")?;
        let amplifier_in = socket(&format!("node-{}", amp.as_u64()), "input-0")?;
        pointer(&mut ui, origin, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, target, PointerKind::Move)?;
        pointer(
            &mut ui,
            target,
            PointerKind::Release(PointerButton::Primary),
        )?;
        let status = ui.find_descendant(&root, "cable-status")?.ok_or("status")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&status)?.name.as_deref(),
            Some("Connected")
        );
        choose(&mut ui, "connections", "→ Amplifier 1 · In")?;
        let base_count = bass.patch.graph.edges.len() + bass.channel.inserts.edges.len();
        let count = |ui: &Runtime| -> Result<usize, Box<dyn std::error::Error>> {
            let slot = ui
                .find_descendant(&root, &format!("slot-instrument-{}", bass.id.as_u64()))?
                .ok_or("slot")?;
            let id = ui
                .children(&slot)?
                .into_iter()
                .next()
                .ok_or("empty patch slot")?;
            let details = ui
                .inspect()
                .components
                .into_iter()
                .find(|c| Some(c.key.as_str()) == ui.key(&id).ok())
                .ok_or("patch")?
                .details;
            match details.properties.get("cable_count") {
                Some(pert_ui::InspectValue::Text(n)) => Ok(n.parse()?),
                _ => Err("cable count".into()),
            }
        };
        assert_eq!(count(&ui)?, base_count);
        pointer(
            &mut ui,
            filter_out,
            PointerKind::Press(PointerButton::Primary),
        )?;
        pointer(&mut ui, amplifier_in, PointerKind::Move)?;
        pointer(
            &mut ui,
            amplifier_in,
            PointerKind::Release(PointerButton::Primary),
        )?;
        assert_eq!(count(&ui)?, base_count + 1);
        // A second drag to the filter input must now be refused without replacing the cable.
        pointer(&mut ui, origin, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, target, PointerKind::Move)?;
        pointer(
            &mut ui,
            target,
            PointerKind::Release(PointerButton::Primary),
        )?;
        assert!(
            Driver::new(&mut ui)
                .semantics(&status)?
                .name
                .unwrap_or_default()
                .contains("already connected")
        );
        assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("cable_count"),Some(pert_ui::InspectValue::Text(n)) if n == &(bass.patch.graph.edges.len()+bass.channel.inserts.edges.len()+1).to_string())));
        Ok(())
    }

    #[test]
    fn drag_between_free_sockets_creates_a_project_connection() -> TestResult {
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let case = &song.case.as_ref().ok_or("fixture")?.cable;
        let source = format!("node-{}", case.from.node.as_u64());
        let target = format!("node-{}", case.to.node.as_u64());
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1440., 900., 1.)?)?;
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        let socket = |module: &str, port: &str| -> Result<Point, Box<dyn std::error::Error>> {
            let card = ui.find_descendant(&root, module)?.ok_or("card")?;
            let socket = ui.find_descendant(&card, port)?.ok_or("port")?;
            let r = ui.bounds(&socket)?.ok_or("port bounds")?;
            Ok(Point::new(r.x() + r.width() / 2., r.y() + r.height() / 2.)?)
        };
        let start = socket(&source, "output-0")?;
        let stop = socket(&target, "input-0")?;
        let cv = socket(&target, "input-1")?;
        for (end, expected) in [(cv, "3"), (stop, "4")] {
            pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
            pointer(&mut ui, end, PointerKind::Move)?;
            pointer(&mut ui, end, PointerKind::Release(PointerButton::Primary))?;
            let status = ui
                .find_descendant(&root, "cable-status")?
                .ok_or("feedback")?;
            let message = Driver::new(&mut ui).semantics(&status)?.name;
            assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("cable_count"),Some(pert_ui::InspectValue::Text(n)) if n==expected)), "{message:?}");
            assert!(message.unwrap_or_default().contains(if expected == "3" {
                "Unsupported"
            } else {
                "Connected"
            }));
        }
        Ok(())
    }
    #[test]
    fn a_failed_canvas_projection_can_retry_the_same_project_edit() -> TestResult {
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let session = u128::from_be_bytes(song.core.snapshot().revision().instance().as_bytes());
        let node = song.case.as_ref().ok_or("missing fixture")?.cable.to.node;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1440., 900., 1.)?)?;
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        // Reserve one identity in the next projection so the canvas rebuild fails
        // after the first Connect commits. The original canvas stays interactive.
        let conflict = pert_ui::ParameterId::new(session, u128::from(node.as_u64()), "cutoff")?
            .next_incarnation()?;
        let held = ui.remote_parameter(
            conflict,
            pert_ui::ParameterSpec::new("Conflicting binding", 20., 20000., 1200.)?,
        )?;
        let button = ui
            .find_descendant(&root, "connections")?
            .ok_or("connections")?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&button)?;
        driver.type_text("Connect Oscillator")?;
        // A refused pending choice reopens the same picker and keeps the query.
        for expected in ["3", "4"] {
            let mut driver = Driver::new(&mut ui);
            driver.key(KeyCode::Enter)?;
            driver.settle()?;
            assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("cable_count"),Some(pert_ui::InspectValue::Text(n)) if n==expected)), "expected {expected} cables");
        }
        drop(held);
        Ok(())
    }

    #[test]
    fn choose_create_edit_and_connect_on_the_rendered_fixture() -> TestResult {
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1440., 900., 1.)?)?;
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        for (button, query, count) in [
            (
                "connections",
                "Connect Oscillator 1 · Out → Filter 1 · In",
                "4",
            ),
            (
                "connections",
                "Disconnect Oscillator 1 · Out → Filter 1 · In",
                "3",
            ),
            ("add-module", "modulation", "3"),
        ] {
            let action = ui
                .find_descendant(&root, button)?
                .ok_or("missing patch action")?;
            let mut driver = Driver::new(&mut ui);
            driver.click(&action)?;
            driver.type_text(query)?;
            driver.key(KeyCode::Enter)?;
            driver.settle()?;
            assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("cable_count"),Some(pert_ui::InspectValue::Text(n)) if n==count)), "{query}");
        }
        let tree = ui
            .find_descendant(&root, "module-tree")?
            .ok_or("module tree")?;
        let selected = ui
            .inspect()
            .components
            .into_iter()
            .find_map(|c| match c.details.properties.get("selected_module") {
                Some(pert_ui::InspectValue::Text(k)) if !k.is_empty() => Some(k.clone()),
                _ => None,
            })
            .ok_or("created module selection")?;
        assert!(ui.find(&tree, &[&format!("module-{selected}")])?.is_some());
        let canvas = ui.find_descendant(&root, "canvas")?.ok_or("canvas")?;
        let card = ui
            .find_descendant(&canvas, &selected)?
            .ok_or("created LFO")?;
        let rate = ui.find_descendant(&card, "rate-help")?.ok_or("rate help")?;
        let text = ui.find_descendant(&rate, "value")?.ok_or("rate input")?;

        for rate in ["128", "0", "0.125"] {
            let mut driver = Driver::new(&mut ui);
            driver.click(&text)?;
            driver.type_text(rate)?;
            driver.key(KeyCode::Enter)?;
            driver.settle()?;
            assert_eq!(
                driver.semantics(&text)?.value,
                Some(pert_ui::SemanticValue::Text(rate.to_owned()))
            );
        }
        let knob = ui.find_descendant(&rate, "knob")?.ok_or("rate knob")?;
        for double_click in [false, true] {
            ui.focus(&knob)?;
            let mut driver = Driver::new(&mut ui);
            if double_click {
                driver.click(&knob)?;
                driver.click(&knob)?;
            } else {
                driver.key(KeyCode::Backspace)?;
            }
            driver.settle()?;
            assert_eq!(
                driver.semantics(&text)?.value,
                Some(pert_ui::SemanticValue::Text("1".into()))
            );
            driver.click(&text)?;
            driver.type_text("0.125")?;
            driver.key(KeyCode::Enter)?;
            driver.settle()?;
            assert_eq!(
                driver.semantics(&text)?.value,
                Some(pert_ui::SemanticValue::Text("0.125".into()))
            );
        }

        let wave = ui
            .find_descendant(&card, "wave-selector")?
            .ok_or("wave selector")?;
        let mut driver = Driver::new(&mut ui);
        let control = driver.exposed_part(&wave, "control")?;
        let options = driver.exposed_part(&wave, "options")?;
        driver.click(&control)?;
        use synth_core::params::LfoWaveform;
        for highlighted in [LfoWaveform::Sine, LfoWaveform::Triangle] {
            if highlighted == LfoWaveform::Triangle {
                driver.key(KeyCode::ArrowDown)?;
            }
            let items = driver.semantics(&options)?.items;
            let row = items
                .iter()
                .find(|row| row.selected)
                .ok_or("highlighted waveform")?;
            assert_eq!(row.description.as_deref(), Some(highlighted.description()));
        }
        driver.key(KeyCode::Escape)?;
        let reset = ui
            .find_descendant(&root, "reset-parameter")?
            .ok_or("reset")?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&reset)?;
        driver.type_text("Modulation rate")?;
        driver.key(KeyCode::Enter)?;
        driver.settle()?;
        let card = ui
            .find_descendant(&canvas, &selected)?
            .ok_or("created LFO")?;
        let rate = ui.find_descendant(&card, "rate-help")?.ok_or("rate help")?;
        let text = ui.find_descendant(&rate, "value")?.ok_or("rate input")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&text)?.value,
            Some(pert_ui::SemanticValue::Text("1".to_owned()))
        );
        Ok(())
    }

    #[test]
    fn cutoff_links_trace_the_incoming_edges_independently_of_value_editing() -> TestResult {
        let song = crate::song::Song::open().map_err(|e| e as Box<dyn std::error::Error>)?;
        let snapshot = song.core.snapshot();
        let bass = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .find(|i| i.name == "Carpenter Pulse Bass")
            .ok_or("bass")?;
        let filter = bass
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| {
                matches!(
                    n.definition,
                    synth_project_v2::graph::NodeDefinition::Filter(_)
                )
            })
            .ok_or("filter")?;
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        let views = ui.find_descendant(&root, "canvas")?.ok_or("canvases")?;
        let canvas = ui
            .find_descendant(&views, &format!("instrument-{}", bass.id.as_u64()))?
            .ok_or("bass canvas")?;
        let module = format!("node-{}", filter.id.as_u64());
        let frame = ui.find(&canvas, &[&module])?.ok_or("filter frame")?;
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        let readout = ui
            .find_descendant(&frame, "cutoff-field")?
            .ok_or("cutoff")?;
        let badge = ui
            .find_descendant(&frame, "cutoff-links")?
            .ok_or("link count")?;
        let dial = ui
            .find_descendant(&frame, "cutoff-knob")?
            .ok_or("cutoff knob")?;
        let reference = ui
            .find_descendant(&frame, "resonance-knob")?
            .ok_or("resonance knob")?;
        assert_eq!(
            ui.bounds(&dial)?.map(|r| r.width()),
            ui.bounds(&reference)?.map(|r| r.width())
        );
        let trace = |ui: &Runtime, count: &str, selected: &str| -> TestResult {
            let info = ui
                .inspect()
                .components
                .into_iter()
                .find(|c| {
                    c.key == format!("instrument-{}", bass.id.as_u64())
                        && c.details.properties.contains_key("highlighted_cables")
                })
                .ok_or("canvas details")?;
            for (key, value) in [("highlighted_cables", count), ("selected_module", selected)] {
                assert_eq!(
                    info.details.properties.get(key),
                    Some(&pert_ui::InspectValue::Text(value.to_owned()))
                );
            }
            Ok(())
        };
        let mut driver = Driver::new(&mut ui);
        driver.click(&readout)?;
        driver.type_text("860")?;
        driver.key(KeyCode::Enter)?;
        trace(&ui, "0", &module)?;
        Driver::new(&mut ui).click(&badge)?;
        trace(&ui, "2", &module)?;
        let group = format!("module-{module}/connections/cutoff_cv");
        let edges: Vec<_> = bass
            .patch
            .graph
            .edges
            .iter()
            .filter(|e| e.to.node == filter.id && e.to.port.as_str() == "cutoff_cv")
            .collect();
        assert_eq!(edges.len(), 2);
        for e in edges {
            let key = format!("{group}/{}", e.id.as_u64());
            let row = ui.find(&modules, &[&key])?.ok_or("cutoff source row")?;
            ui.reveal(&row)?;
            Driver::new(&mut ui).settle()?;
            Driver::new(&mut ui).click(&row)?;
            trace(&ui, "1", &format!("node-{}", e.from.node.as_u64()))?;
        }
        let params = ui
            .find(&modules, &[&format!("module-{module}/parameters")])?
            .ok_or("parameters")?;
        ui.reveal(&params)?;
        Driver::new(&mut ui).settle()?;
        Driver::new(&mut ui).click(&params)?;
        ui.focus(&modules)?;
        Driver::new(&mut ui).key(KeyCode::ArrowRight)?;
        let tree_badge = ui
            .find_descendant(&modules, "cutoff-links")?
            .ok_or("tree link count")?;
        ui.reveal(&tree_badge)?;
        Driver::new(&mut ui).settle()?;
        Driver::new(&mut ui).click(&tree_badge)?;
        trace(&ui, "2", &module)?;
        assert!(matches!(
            Driver::new(&mut ui).semantics(&readout)?.value,
            Some(pert_ui::SemanticValue::Text(value)) if value=="860"
        ));
        let connections = ui
            .find_descendant(&root, "connections")?
            .ok_or("Connections picker")?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&connections)?;
        driver.type_text("Disconnect LFO")?;
        driver.key(KeyCode::Enter)?;
        driver.settle()?;
        let frame = ui
            .find_descendant(&views, &module)?
            .ok_or("updated filter")?;
        let badge = ui
            .find_descendant(&frame, "cutoff-links")?
            .ok_or("remaining cutoff cable")?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&badge)?;
        let remaining = bass
            .patch
            .graph
            .edges
            .iter()
            .find(|e| {
                e.to.node == filter.id
                    && e.to.port.as_str() == "cutoff_cv"
                    && bass.patch.graph.nodes.iter().any(|n| {
                        n.id == e.from.node
                            && matches!(
                                n.definition,
                                synth_project_v2::graph::NodeDefinition::Envelope(_)
                            )
                    })
            })
            .ok_or("envelope cable")?;
        let row = ui
            .find(&modules, &[&format!("{group}/{}", remaining.id.as_u64())])?
            .ok_or("surviving edge identity")?;
        ui.reveal(&row)?;
        Driver::new(&mut ui).settle()?;
        Driver::new(&mut ui).click(&row)?;
        let value = ui
            .find_descendant(&frame, "cutoff-field")?
            .ok_or("updated cutoff")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&value)?.value,
            Some(pert_ui::SemanticValue::Text("860".into()))
        );
        Ok(())
    }

    #[test]
    fn reopen_both_left_panels_from_the_stripe() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let stripe = ui
            .find_descendant(&root, "stripe-left")?
            .ok_or("left stripe")?;
        let visible = |ui: &Runtime, key: &str| {
            ui.inspect()
                .components
                .iter()
                .any(|c| c.key == key && c.visible)
        };
        for (top, instruments, modules) in [
            (true, false, true),
            (false, false, false),
            (true, true, false),
            (false, true, true),
        ] {
            let bounds = ui.bounds(&stripe)?.ok_or("stripe bounds")?;
            let point = Point::new(
                bounds.x() + 12.0,
                if top {
                    bounds.y() + 12.0
                } else {
                    bounds.y() + bounds.height() - 12.0
                },
            )?;
            pointer(&mut ui, point, PointerKind::Press(PointerButton::Primary))?;
            pointer(&mut ui, point, PointerKind::Release(PointerButton::Primary))?;
            assert_eq!(
                (visible(&ui, "instrument-tree"), visible(&ui, "module-tree")),
                (instruments, modules)
            );
        }
        for key in ["instruments", "modules"] {
            let panel = ui.find_descendant(&root, key)?.ok_or("panel")?;
            let hide = ui.find_descendant(&panel, "hide")?.ok_or("hide button")?;
            Driver::new(&mut ui).click(&hide)?;
        }
        assert!(!visible(&ui, "instrument-tree") && !visible(&ui, "module-tree"));
        let restore = ui
            .find_descendant(&root, "show-both-panels")?
            .ok_or("restore")?;
        Driver::new(&mut ui).click(&restore)?;
        assert!(visible(&ui, "instrument-tree") && visible(&ui, "module-tree"));
        Ok(())
    }
    #[test]
    fn stockholm_cards_fit_their_rows_and_ports_without_overlapping() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let song = crate::song::Song::open().map_err(|e| e as Box<dyn std::error::Error>)?;
        let snapshot = song.core.snapshot();
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        let tree = ui
            .find_descendant(&root, "instrument-tree")?
            .ok_or("missing instrument tree")?;
        let canvas = ui
            .find_descendant(&root, "canvas")?
            .ok_or("missing canvas")?;
        let mut checked = 0;
        for instrument in &snapshot.document().data().instruments {
            let key = format!("instrument-{}", instrument.id.as_u64());
            let row = ui.find(&tree, &[&key])?.ok_or("missing instrument")?;
            ui.reveal(&row)?;
            Driver::new(&mut ui).settle()?;
            Driver::new(&mut ui).click(&row)?;
            let patch = ui.find_descendant(&canvas, &key)?.ok_or("missing patch")?;
            let mut placed: Vec<Rect> = Vec::new();
            for card in ui.children(&patch)? {
                let frame = ui.bounds(&card)?.ok_or("missing card bounds")?;
                let footer = ui.find(&card, &["footer"])?.ok_or("missing footer")?;
                let footer = ui.bounds(&footer)?.ok_or("missing footer bounds")?;
                let body = ui.find(&card, &["content"])?.ok_or("missing controls")?;
                for row in ui.children(&body)? {
                    let r = ui.bounds(&row)?.ok_or("missing row bounds")?;
                    assert!(
                        r.x() >= frame.x() - 0.01
                            && r.x() + r.width() <= frame.x() + frame.width() + 0.01
                            && r.y() + r.height() <= footer.y() + 0.01,
                        "{} row {}",
                        ui.key(&card)?,
                        ui.key(&row)?
                    );
                }
                for child in ui.children(&card)? {
                    let key = ui.key(&child)?;
                    if key.starts_with("input-") || key.starts_with("output-") {
                        let port = ui.bounds(&child)?.ok_or("missing port bounds")?;
                        assert!(port.y() + port.height() <= footer.y());
                    }
                }
                for other in &placed {
                    assert!(
                        frame.x() >= other.x() + other.width()
                            || other.x() >= frame.x() + frame.width()
                            || frame.y() >= other.y() + other.height()
                            || other.y() >= frame.y() + frame.height(),
                        "overlap in {}",
                        instrument.name
                    );
                }
                placed.push(frame);
                checked += 1;
            }
        }
        assert_eq!(checked, 70);
        Ok(())
    }

    #[test]
    fn stockholm_switches_both_views_and_keeps_filter_edits() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let song = crate::song::Song::open().map_err(|e| e as Box<dyn std::error::Error>)?;
        let snapshot = song.core.snapshot();
        let instruments = &snapshot.document().data().instruments;
        let key = |name: &str| {
            instruments
                .iter()
                .find(|i| i.name == name)
                .map(|i| format!("instrument-{}", i.id.as_u64()))
                .ok_or("missing instrument")
        };
        let bass = key("Carpenter Pulse Bass")?;
        let strings = key("Carpenter Strings")?;
        let bass_instrument = instruments
            .iter()
            .find(|i| i.name == "Carpenter Pulse Bass")
            .ok_or("bass")?;
        let oscillator_keys = bass_instrument
            .patch
            .graph
            .nodes
            .iter()
            .filter(|n| {
                matches!(
                    n.definition,
                    synth_project_v2::graph::NodeDefinition::Oscillator(_)
                )
            })
            .map(|n| format!("node-{}", n.id.as_u64()))
            .collect::<Vec<_>>();
        let [first, second] = oscillator_keys.as_slice() else {
            return Err("expected two oscillators".into());
        };
        let root = mount_workspace(&mut ui, Some(song))?;
        Driver::new(&mut ui).settle()?;
        let tree = ui
            .find_descendant(&root, "instrument-tree")?
            .ok_or("instruments")?;
        let canvas = ui.find_descendant(&root, "canvas")?.ok_or("canvas")?;
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        let target = ui.find_descendant(&canvas, &bass)?.ok_or("bass canvas")?;
        let cutoff = ui
            .find_descendant(&target, "cutoff-field")?
            .ok_or("cutoff")?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&cutoff)?;
        driver.type_text("812")?;
        driver.key(KeyCode::Enter)?;
        let second_row = format!("module-{second}");
        for key in [second_row.clone(), format!("{second_row}/parameters")] {
            let row = ui.find(&modules, &[&key])?.ok_or("oscillator tree row")?;
            Driver::new(&mut ui).click(&row)?;
            ui.focus(&modules)?;
            Driver::new(&mut ui).key(KeyCode::ArrowRight)?;
        }
        let waveform = ui
            .find_descendant(&modules, "waveform-selector")?
            .ok_or("tree waveform")?;
        let anchor = ui
            .find_descendant(&waveform, "select")?
            .ok_or("tree selector anchor")?;
        ui.reveal(&anchor)?;
        Driver::new(&mut ui).settle()?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&anchor)?;
        driver.key(KeyCode::ArrowDown)?;
        driver.key(KeyCode::Enter)?;
        let osc = ui.find(&target, &[second])?.ok_or("second oscillator")?;
        let selector = ui
            .find_descendant(&osc, "waveform-selector")?
            .ok_or("canvas waveform selector")?;
        let wave = ui
            .find_descendant(&selector, "select")?
            .ok_or("canvas waveform")?;
        assert!(
            matches!(Driver::new(&mut ui).semantics(&wave)?.value,Some(pert_ui::SemanticValue::Choice {label:Some(label),..}) if label=="Triangle")
        );
        for (field, text) in [("frequency-field", "512.5"), ("pulse-width-field", "37.5")] {
            let tree_editor = ui
                .find_descendant(&modules, field)?
                .ok_or("numeric tree editor")?;
            ui.reveal(&tree_editor)?;
            Driver::new(&mut ui).settle()?;
            let mut driver = Driver::new(&mut ui);
            driver.click(&tree_editor)?;
            driver.type_text(text)?;
            driver.key(KeyCode::Enter)?;
            let canvas_editor = ui
                .find_descendant(&osc, field)?
                .ok_or("numeric canvas editor")?;
            assert_eq!(
                Driver::new(&mut ui).semantics(&canvas_editor)?.value,
                Some(pert_ui::SemanticValue::Text(text.into()))
            );
        }
        for (instrument, nodes) in [(&strings, 12), (&bass, 8)] {
            let row = ui
                .find(&tree, &[instrument.as_str()])?
                .ok_or("instrument row")?;
            ui.reveal(&row)?;
            Driver::new(&mut ui).settle()?;
            Driver::new(&mut ui).click(&row)?;
            let patch = ui
                .find_descendant(&canvas, instrument)?
                .ok_or("selected patch")?;
            assert_eq!(ui.children(&patch)?.len(), nodes);
            let heading = ui.find_descendant(&root, "instrument")?.ok_or("heading")?;
            let text = Driver::new(&mut ui)
                .semantics(&heading)?
                .name
                .ok_or("heading text")?;
            assert!(text.ends_with(if instrument == &strings {
                "Carpenter Strings"
            } else {
                "Carpenter Pulse Bass"
            }));
            ui.focus(&modules)?;
            Driver::new(&mut ui).key(KeyCode::End)?;
            assert_eq!(
                ui.find(&modules, &["Inserts"])?.is_some(),
                instrument == &strings
            );
        }
        for (key, expected) in [(first, "Pulse"), (second, "Triangle")] {
            let osc = ui.find(&target, &[key])?.ok_or("oscillator")?;
            let selector = ui
                .find_descendant(&osc, "waveform-selector")?
                .ok_or("waveform selector")?;
            let wave = ui.find_descendant(&selector, "select")?.ok_or("waveform")?;
            assert!(
                matches!(Driver::new(&mut ui).semantics(&wave)?.value,Some(pert_ui::SemanticValue::Choice {label:Some(label),..}) if label==expected)
            );
        }
        assert!(matches!(
            Driver::new(&mut ui).semantics(&cutoff)?.value,
            Some(pert_ui::SemanticValue::Text(value)) if value=="812"
        ));
        Ok(())
    }

    #[test]
    fn instrument_and_module_browsers_share_the_left_edge() -> TestResult {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount_workspace(&mut ui, None)?;
        Driver::new(&mut ui).settle()?;
        let canvas = ui
            .find_descendant(
                &ui.find_descendant(&root, "canvas")?.ok_or("canvas views")?,
                outline::WARM_PAD,
            )?
            .ok_or("canvas")?;
        let tree = ui
            .find_descendant(&root, "instrument-tree")?
            .ok_or("tree")?;
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        let row = |ui: &Runtime,
                   tree: &WidgetId,
                   key: &str|
         -> Result<WidgetId, Box<dyn std::error::Error>> {
            for child in ui.children(tree)? {
                if ui.key(&child)? == key {
                    return Ok(child);
                }
            }
            Err(format!("missing {key}").into())
        };
        let instrument = row(&ui, &tree, outline::WARM_PAD)?;
        assert!(row(&ui, &tree, "module-filter").is_err());
        let module = row(&ui, &modules, "module-filter")?;
        Driver::new(&mut ui).click(&module)?;
        let category = row(&ui, &tree, "category-Pad")?;
        Driver::new(&mut ui).click(&category)?;
        assert!(row(&ui, &modules, "module-filter").is_err());
        Driver::new(&mut ui).click(&instrument)?;
        let filter = row(&ui, &modules, "module-filter")?;
        Driver::new(&mut ui).click(&filter)?;
        ui.focus(&modules)?;
        Driver::new(&mut ui).key(pert_ui::KeyCode::ArrowRight)?;
        for branch in ["parameters", "connections", "properties"] {
            row(&ui, &modules, &format!("module-filter/{branch}"))?;
        }
        let params = row(&ui, &modules, "module-filter/parameters")?;
        Driver::new(&mut ui).click(&params)?;
        ui.focus(&modules)?;
        Driver::new(&mut ui).key(KeyCode::ArrowRight)?;
        let editor = ui
            .find_descendant(&modules, "tree-cutoff-field")?
            .ok_or("tree cutoff")?;
        let field = ui
            .find_descendant(&canvas, "cutoff-field")?
            .ok_or("canvas cutoff")?;
        let source = ui
            .find_descendant(&canvas, "source")?
            .ok_or("script binding")?;
        ui.reveal(&editor)?;
        Driver::new(&mut ui).settle()?;
        let initial = Driver::new(&mut ui).semantics(&field)?.value;
        let bounds = ui.bounds(&editor)?.ok_or("tree editor bounds")?;
        let point = Point::new(
            bounds.x() + bounds.width() - 12.0,
            bounds.y() + bounds.height() / 2.0,
        )?;
        let click_value = |ui: &mut Runtime| -> TestResult {
            pointer(ui, point, PointerKind::Press(PointerButton::Primary))?;
            pointer(ui, point, PointerKind::Release(PointerButton::Primary))
        };
        click_value(&mut ui)?;
        let mut driver = Driver::new(&mut ui);
        driver.type_text("-1")?;
        driver.key(KeyCode::Enter)?;
        assert!(driver.semantics(&editor)?.invalid);
        assert_eq!(driver.semantics(&field)?.value, initial);
        driver.key(KeyCode::Escape)?;
        click_value(&mut ui)?;
        let mut driver = Driver::new(&mut ui);
        driver.type_text("1777")?;
        driver.key(KeyCode::Escape)?;
        assert_eq!(driver.semantics(&field)?.value, initial);
        click_value(&mut ui)?;
        let mut driver = Driver::new(&mut ui);
        driver.type_text("50000")?;
        driver.key(KeyCode::Enter)?;
        assert_eq!(
            driver.semantics(&source)?.name.as_deref(),
            Some("Filter cutoff: 50000 Hz")
        );
        driver.click(&field)?;
        driver.type_text("224.07744")?;
        driver.key(KeyCode::Enter)?;
        assert_eq!(
            driver.semantics(&editor)?.value,
            Some(pert_ui::SemanticValue::Text("224.07744".to_owned()))
        );
        assert!(ui.bounds(&canvas)?.is_some());
        Ok(())
    }

    #[test]
    fn filter_cables_meet_the_painted_ports_through_drag_and_zoom() -> TestResult {
        use pert_ui::{PathElement, component::DrawCommand};
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount_workspace(&mut ui, None)?;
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
        let root = mount_workspace(&mut ui, None)?;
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
        let root = mount_workspace(&mut ui, None)?;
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
        let root = mount_workspace(&mut ui, None)?;
        Driver::new(&mut ui).settle()?;
        let canvas = ui
            .find_descendant(
                &ui.find_descendant(&root, "canvas")?.ok_or("canvas views")?,
                outline::WARM_PAD,
            )?
            .ok_or("canvas")?;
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
        let root = mount_workspace(&mut ui, None)?;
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
        let root = mount_workspace(&mut ui, None)?;
        Driver::new(&mut ui).settle()?;
        assert!(ui.validation_report().issues.is_empty());
        let canvas = ui
            .find_descendant(
                &ui.find_descendant(&root, "canvas")?.ok_or("canvas views")?,
                outline::WARM_PAD,
            )?
            .ok_or("canvas")?;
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
        let root = mount_workspace(&mut ui, None)?;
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
        let heading = |commands: &[DrawCommand], bounds: pert_ui::Rect| {
            commands.iter().position(|command| match command {
                DrawCommand::DrawMask { rect, .. } => {
                    rect.x() > bounds.x()
                        && rect.x() < bounds.x() + 35.0
                        && rect.y() > bounds.y()
                        && rect.y() < bounds.y() + 20.0
                }
                _ => false,
            })
        };
        let scene = ui.paint()?;
        assert!(
            heading(scene.commands(), oscillator_before).ok_or("oscillator heading")?
                > heading(scene.commands(), filter_before).ok_or("filter heading")?
        );
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        let row = ui.find(&modules, &["module-filter"])?.ok_or("filter row")?;
        Driver::new(&mut ui).click(&row)?;
        let scene = ui.paint()?;
        assert!(
            heading(scene.commands(), oscillator_before).ok_or("oscillator heading")?
                < heading(scene.commands(), filter_before).ok_or("filter heading")?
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
        let root = mount_workspace(&mut ui, None)?;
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
