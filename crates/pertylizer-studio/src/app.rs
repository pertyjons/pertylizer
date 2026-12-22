mod arrangement;
pub(crate) use arrangement::lab as arrangement_lab;
mod audition;
mod commands;
mod context;
mod files;
#[cfg(test)]
pub(crate) mod global_tools;
mod grids;
mod inspector;
mod keyboard;
mod layout;
mod mixer;
mod objects;
pub(crate) mod palette;
mod patch;
mod phrase;
mod preferences;
mod preview;
mod recovery;
mod roll;
mod shell;
mod workspace;
use pert_ui::MenuItem;
use pert_ui::{prelude::*, testing::*};
use std::{path::PathBuf, rc::Rc};

pub(crate) fn mount(ui: &mut Runtime) -> Result<WidgetId, RuntimeError> {
    let song = crate::song::Song::open().map_err(pert_ui::ApplicationError::from)?;
    mount_workspace(ui, song)
}

pub(crate) fn mount_workspace(
    ui: &mut Runtime,
    song: crate::song::Song,
) -> Result<WidgetId, RuntimeError> {
    mount_document(ui, song, None, None, "studio".into())
}

#[cfg(test)]
pub(crate) fn mount_tracker_lab(
    ui: &mut Runtime,
    song: crate::song::Song,
    endpoint: Option<Rc<crate::mcp::Endpoint>>,
) -> Result<WidgetId, RuntimeError> {
    let commands = commands::Commands::new(ui)?;
    mount_startup(ui, song, None, endpoint, true, commands)
}

pub(crate) fn mount_native(
    ui: &mut Runtime,
    song: crate::song::Song,
    path: Option<PathBuf>,
    endpoint: Option<Rc<crate::mcp::Endpoint>>,
    tracker: bool,
) -> Result<Rc<preferences::Preferences>, RuntimeError> {
    let commands = commands::Commands::new(ui)?;
    let preferences = commands.preferences.clone();
    preferences.load(ui);
    mount_startup(ui, song, path, endpoint, tracker, commands)?;
    Ok(preferences)
}

fn mount_startup(
    ui: &mut Runtime,
    song: crate::song::Song,
    path: Option<PathBuf>,
    endpoint: Option<Rc<crate::mcp::Endpoint>>,
    tracker: bool,
    commands: commands::Commands,
) -> Result<WidgetId, RuntimeError> {
    let root = mount_with_commands(
        ui,
        Rc::new(std::cell::RefCell::new(song)),
        path,
        endpoint,
        "studio".into(),
        commands.clone(),
        None,
    )?;
    if tracker {
        let session = commands.session()?;
        session.pattern_tracker.set(true)?;
        session.nav.show(
            ui,
            workspace::Editor::Preview(preview::Workspace::Patterns),
            workspace::Visit::Open,
        )?;
    }
    Ok(root)
}

pub(crate) use phrase::lab as tracker_lab;

pub(crate) fn mount_document(
    ui: &mut Runtime,
    song: crate::song::Song,
    path: Option<PathBuf>,
    endpoint: Option<Rc<crate::mcp::Endpoint>>,
    root_key: String,
) -> Result<WidgetId, RuntimeError> {
    let commands = commands::Commands::new(ui)?;
    mount_with_commands(
        ui,
        Rc::new(std::cell::RefCell::new(song)),
        path,
        endpoint,
        root_key,
        commands,
        None,
    )
}

type SongOwner = Rc<std::cell::RefCell<crate::song::Song>>;

/// Retained by the mounted document. Runtime commands only borrow the active session.
struct Session {
    pattern_tracker: Signal<bool>,
    mixer: Rc<mixer::Mixer>,
    audition: Rc<audition::Controller>,
    owner: SongOwner,
    projection: Rc<palette::Palette>,
    instruments: context::Instruments,
    nav: workspace::Navigation,
    palette: pert_ui::CommandPaletteController,
}

fn mount_with_commands(
    ui: &mut Runtime,
    owner: SongOwner,
    path: Option<PathBuf>,
    endpoint: Option<Rc<crate::mcp::Endpoint>>,
    root_key: String,
    commands: commands::Commands,
    previous: Option<(&WidgetId, crate::document::CloseDocument)>,
) -> Result<WidgetId, RuntimeError> {
    let history_warning = commands.console.status(ui, crate::console::Source::History);
    owner.borrow_mut().history_warning = Some(history_warning.clone());
    let nav = workspace::Navigation::new(ui, &owner, commands.icons.clone())?;
    let audition =
        audition::Controller::new(ui, owner.borrow().core.snapshot(), &commands.console)?;
    owner.borrow_mut().dial_preview = Some(audition.dial_preview());
    let patch = patch::build(ui, &owner, &nav)?;
    let session = Rc::new(Session {
        pattern_tracker: ui.signal(false),
        mixer: mixer::Mixer::new(ui, &owner).map_err(crate::document::app_error)?,
        audition,
        owner: owner.clone(),
        projection: patch.projection,
        instruments: patch.instruments,
        nav,
        palette: pert_ui::CommandPaletteController::new(ui),
    });
    let mut live = crate::views::module::Live::default();
    let view = crate::views::module::project_parameters(ui, &owner, &mut live)?;
    let parameters = pert_ui::Container::new(Retained::new(view, live).key("other-graphs"))
        .key("parameter-host");

    let song = owner.borrow();
    let snapshot = song.core.snapshot();
    let report = song
        .import_report
        .as_ref()
        .map(|report| files::report_view(ui, &owner, report));
    let tabs = workspace::tabs(ui, &session, patch.view, parameters, report)?;
    let mut initial_status = match synth_native_render::owned_patch::jobs::inspect_arrangement(
        &snapshot,
        synth_core_v2::DeviceSampleRate::DVD_QUALITY,
    ) {
        Ok(()) => "Arrangement ready for WAV export".to_owned(),
        Err(reason) => {
            eprintln!("[studio] arrangement inspection failed: {reason}");
            format!("Editing only · {reason}")
        }
    };
    if let Some(report) = &song.import_report {
        initial_status = format!(
            "Imported V1 project · Unsaved · {} conversion report entries · {initial_status}",
            report.entries().count()
        );
    }
    if previous.is_none() && song.core.workspace.has_recovery() {
        match song.core.workspace.find_recovery() {
            Ok(message) if song.core.workspace.has_selected_offer() => {
                initial_status.push_str(&format!(" · {message} · Open File → Recovery"))
            }
            Err(error) => initial_status.push_str(&format!(" · Recovery discovery: {error}")),
            _ => {}
        }
    }
    let file_status = commands.console.status(ui, crate::console::Source::Project);
    file_status.set(initial_status)?;
    let recovery_status = commands
        .console
        .status(ui, crate::console::Source::Recovery);

    drop(song);
    let mcp_document = endpoint
        .as_ref()
        .map(|_| crate::mcp::OpenDocument::new(owner.clone()));
    let files = files::Files::new(
        ui,
        owner.clone(),
        path,
        file_status.clone(),
        recovery_status.clone(),
        mcp_document.clone(),
    )?;
    let mut file_items = files.menu(&session.instruments)?;
    if owner.borrow().core.workspace.has_recovery() {
        file_items.push(recovery::menu(
            &owner,
            &session.nav.root,
            endpoint.clone(),
            &file_status,
            &commands,
        ));
    }

    let messages = shell::Messages {
        file_status: file_status.binding(),
        history_warning: history_warning.binding(),
        recovery_status: recovery_status.binding(),
    };
    let content = shell::build(ui, &session, &commands, tabs, file_items, messages)?;
    let element = files.wrap(
        ui,
        content,
        commands.clone(),
        session.clone(),
        endpoint.clone(),
        root_key,
    );
    let prior = previous.as_ref().map(|(root, _)| layout::capture(ui, root));
    let root = ui.mount_tree(element)?;
    let mut warning = None;
    if let Some((previous, close)) = previous {
        let retirement = ui
            .children(previous)
            .and_then(|_| close.finish().map_err(crate::document::app_error));
        match retirement {
            Err(error) => {
                if let Err(rollback) = ui.unmount(&root) {
                    return Err(pert_ui::ApplicationError::from(format!(
                        "Retirement failed ({error}). Candidate view cleanup failed ({rollback})."
                    ))
                    .into());
                }
                return Err(error);
            }
            Ok(cleanup) => {
                warning = cleanup;
                if let Err(error) = ui.unmount(previous) {
                    warning = Some(format!(
                        "Previous document closed. Its view could not be removed ({error}). {}",
                        warning.unwrap_or_default()
                    ));
                }
            }
        }
    }
    if let Err(error) = session.nav.defaults.mount(ui, &root, prior) {
        let detail = format!("Could not restore the full panel layout. {error}");
        warning = Some(match warning {
            Some(previous) => format!("{previous} {detail}"),
            None => detail,
        });
    }
    let revision = patch.revision;
    let selections = session.nav.objects.observer(session.nav.status.clone());
    let mixer = Rc::downgrade(&session.mixer);
    let audition = Rc::downgrade(&session.audition);
    let projection = Rc::downgrade(&session.projection);
    owner.borrow_mut().core.projection = Some(Box::new(move |snapshot| {
        let cancelled = audition
            .upgrade()
            .map(|controller| controller.changed(snapshot))
            .transpose();
        let refreshed = selections(snapshot);
        let mixed = mixer.upgrade().map_or(Ok(()), |m| m.follow(snapshot));
        let followed = projection
            .upgrade()
            .map_or(Ok(()), |palette| palette.follow(snapshot));
        revision.set(snapshot.revision().ordinal())?;
        cancelled?;
        followed?;
        mixed?;
        refreshed
    }));
    commands.attach(&session);
    if let (Some(endpoint), Some(mcp_document)) = (&endpoint, &mcp_document) {
        endpoint.attach(mcp_document);
    }
    session.nav.root.replace(Some(root.clone()));
    owner
        .borrow()
        .core
        .workspace
        .set_feedback(file_status.clone());
    owner.borrow_mut().core.status = Some(file_status.clone());
    if let Some(warning) = warning
        && let Err(error) = file_status.set(warning.clone())
    {
        eprintln!("Studio document replacement: {warning}. Status update failed: {error}");
    }
    Ok(root)
}

/// Keeps the bindings behind a view for as long as the view is mounted.
struct Retained {
    child: Vec<Element>,
    _live: crate::views::module::Live,
}
impl Retained {
    fn new(child: Element, live: crate::views::module::Live) -> Self {
        Self {
            child: vec![child],
            _live: live,
        }
    }
}
impl pert_ui::component::Component for Retained {
    fn take_children(&mut self) -> Vec<Element> {
        std::mem::take(&mut self.child)
    }
    fn update(&mut self, _: &mut pert_ui::component::UpdateContext) -> Result<(), RuntimeError> {
        Ok(())
    }
    fn measure(
        &self,
        cx: &pert_ui::component::MeasureContext<'_>,
        space: pert_ui::component::Constraints,
    ) -> Result<Size, RuntimeError> {
        cx.measure(0, space)
    }
    fn arrange(
        &self,
        cx: &mut pert_ui::component::ArrangeContext<'_>,
        size: Size,
    ) -> Result<(), RuntimeError> {
        cx.place(0, pert_ui::Rect::from_size(size))
    }
}

pub(crate) fn capture(file: &std::path::Path) -> Result<(), Box<dyn std::error::Error>> {
    let mut ui = Runtime::with_fonts(pert_ui::system_fonts());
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
    mod audition_ui;
    mod console_ui;
    mod grids;
    mod navigation;
    mod ui_pilot;
    mod wishlist;
    use super::*;
    use pert_ui::host::HostIntegration;
    use pert_ui::{NativeWindowOptions, Point, PointerButton, PointerEvent, PointerKind};

    type TestResult = Result<(), Box<dyn std::error::Error>>;

    /// A part of the control that edits one field.
    fn within(
        ui: &Runtime,
        owner: &WidgetId,
        field: &str,
        part: &str,
    ) -> Result<Option<WidgetId>, RuntimeError> {
        match ui.find_descendant(owner, field)? {
            Some(control) => ui.find_descendant(&control, part),
            None => Ok(None),
        }
    }

    /// A small document with free room around its cards.
    fn lab(ui: &mut Runtime) -> Result<WidgetId, Box<dyn std::error::Error>> {
        ui.set_viewport(Viewport::new(1800.0, 1100.0, 1.0)?)?;
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let root = mount_workspace(ui, song)?;
        Driver::new(ui).settle()?;
        Ok(root)
    }

    fn pointer(ui: &mut Runtime, point: Point, kind: PointerKind) -> TestResult {
        Driver::new(ui).pointer(point, kind)?;
        Ok(())
    }

    // Saved cards may overlap. Expose both sockets before testing a cable gesture.
    fn move_card(ui: &mut Runtime, root: &WidgetId, key: &str, dx: f32, dy: f32) -> TestResult {
        let card = ui.find_descendant(root, key)?.ok_or("card")?;
        let bounds = ui.bounds(&card)?.ok_or("card bounds")?;
        let title = Point::new(bounds.x() + 28., bounds.y() + 10.)?;
        Driver::new(ui).drag(title, title.offset(dx, dy)?)?;
        Ok(())
    }

    #[test]
    fn background_menu_adds_an_effect_at_the_pointer() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let menu = ui
            .find_descendant(&root, "module-context")?
            .ok_or("context")?;
        let canvas = ui.find_descendant(&menu, "canvas")?.ok_or("canvas")?;
        let bounds = ui.bounds(&canvas)?.ok_or("canvas bounds")?;
        let point = Point::new(bounds.x() + 10., bounds.y() + 10.)?;
        pointer(&mut ui, point, PointerKind::Press(PointerButton::Secondary))?;
        pointer(
            &mut ui,
            point,
            PointerKind::Release(PointerButton::Secondary),
        )?;
        let mut driver = Driver::new(&mut ui);
        let top = driver.exposed_part(&menu, "items")?;
        let first = driver.semantics(&top)?.items;
        assert_eq!(first.len(), 1);
        assert_eq!(first[0].name.as_deref(), Some("New"));
        driver.click_item(&top, 0)?;
        let new = driver.exposed_part(&menu, "submenu/new")?;
        let groups = driver.exposed_part(&new, "items")?;
        let items = driver.semantics(&groups)?.items;
        assert_eq!(
            items.len(),
            synth_project_v2::authoring::presentation::Category::ALL.len()
        );
        let index = items
            .iter()
            .position(|i| i.name.as_deref() == Some("Effect"))
            .ok_or("Effects group")?;
        driver.click_item(&groups, index)?;
        let effects = driver.exposed_part(&new, "submenu/Effect")?;
        let list = driver.exposed_part(&effects, "items")?;
        let index = driver
            .semantics(&list)?
            .items
            .iter()
            .position(|i| i.name.as_deref() == Some("BBD delay"))
            .ok_or("BBD delay")?;
        driver.click_item(&list, index)?;
        driver.settle()?;
        let selected = ui
            .inspect()
            .components
            .into_iter()
            .find_map(|c| match c.details.properties.get("selected_module") {
                Some(pert_ui::InspectValue::Text(k)) if !k.is_empty() => Some(k.clone()),
                _ => None,
            })
            .ok_or("new effect selected")?;
        let card = ui
            .find_descendant(&canvas, &selected)?
            .ok_or("effect card")?;
        let card = ui.bounds(&card)?.ok_or("card bounds")?;
        assert_eq!((card.x(), card.y()), (point.x(), point.y()));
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
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1650., 1000., 1.)?)?;
        let root = mount_workspace(&mut ui, song)?;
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
        move_card(&mut ui, &root, &filter, 0., 180.)?;
        let socket = |card: &str, key: &str| -> Result<Point, Box<dyn std::error::Error>> {
            let card = ui.find_descendant(&root, card)?.ok_or("card")?;
            let port = ui.find_descendant(&card, key)?.ok_or("socket")?;
            let r = ui.bounds(&port)?.ok_or("socket bounds")?;
            Ok(r.center())
        };
        let origin = socket(&osc, "out-out")?;
        let target = socket(&filter, "in-in")?;
        let filter_out = socket(&filter, "out-out")?;
        let amplifier_in = socket(&format!("node-{}", amp.as_u64()), "in-in")?;
        Driver::new(&mut ui).drag(origin, target)?;
        let heading = ui.find_descendant(&root, "instrument")?.ok_or("heading")?;
        assert!(
            Driver::new(&mut ui)
                .semantics(&heading)?
                .name
                .is_some_and(|name| name.contains(&bass.name))
        );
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
        Driver::new(&mut ui).drag(filter_out, amplifier_in)?;
        assert_eq!(count(&ui)?, base_count + 1);
        // A second drag to the filter input must now be refused without replacing the cable.
        Driver::new(&mut ui).drag(origin, target)?;
        let status = ui
            .find_descendant(&root, "cable-status")?
            .ok_or("refusal")?;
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
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1440., 900., 1.)?)?;
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        move_card(&mut ui, &root, &target, 50., 0.)?;
        let socket = |module: &str, port: &str| -> Result<Point, Box<dyn std::error::Error>> {
            let card = ui.find_descendant(&root, module)?.ok_or("card")?;
            let socket = ui.find_descendant(&card, port)?.ok_or("port")?;
            let r = ui.bounds(&socket)?.ok_or("port bounds")?;
            Ok(r.center())
        };
        let start = socket(&source, "out-out")?;
        let stop = socket(&target, "in-in")?;
        let cv = socket(&target, "in-cutoff_cv")?;
        for (end, expected) in [(cv, "3"), (stop, "4")] {
            Driver::new(&mut ui).drag(start, end)?;
            let status = ui
                .find_descendant(&root, "cable-status")?
                .ok_or("feedback")?;
            let message = Driver::new(&mut ui).semantics(&status)?.name;
            assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("cable_count"),Some(pert_ui::InspectValue::Text(n)) if n==expected)), "{message:?}");
            assert!(message.unwrap_or_default().contains(if expected == "3" {
                "Unverified"
            } else {
                "Connected"
            }));
        }
        for (chord, count) in [
            (pert_ui::KeyChord::primary('z'), "3"),
            (pert_ui::KeyChord::primary('z').shifted(), "4"),
        ] {
            let mut driver = Driver::new(&mut ui);
            driver.chord(chord, KeyCode::KeyZ)?;
            driver.settle()?;
            assert!(ui.find_descendant(&root, "cable-status")?.is_none());
            assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("cable_count"),Some(pert_ui::InspectValue::Text(n)) if n==count)), "expected {count} cables");
        }
        Ok(())
    }
    /// A Script's source is checked as it is typed, its reference bound by
    /// confirming a proposal and both applied as one edit; a source that does
    /// not compile may be applied, and Revert reads the document again.
    #[test]
    fn a_script_is_edited_bound_and_applied_from_its_card() -> TestResult {
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1650., 1000., 1.)?)?;
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        let selected = |ui: &Runtime| {
            ui.inspect().components.into_iter().find_map(|c| {
                match c.details.properties.get("selected_module") {
                    Some(pert_ui::InspectValue::Text(s)) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                }
            })
        };
        let add = |ui: &mut Runtime, kind: &str| -> TestResult {
            let add = ui.find_descendant(&root, "add-module")?.ok_or("add")?;
            let mut d = Driver::new(ui);
            d.click(&add)?;
            d.type_text(kind)?;
            d.key(KeyCode::Enter)?;
            d.settle()?;
            Ok(())
        };
        add(&mut ui, "LFO")?;
        add(&mut ui, "Script")?;
        let script = selected(&ui).ok_or("new Script")?;
        let card = ui.find_descendant(&root, &script)?.ok_or("Script card")?;
        let edit = ui.find_descendant(&card, "edit-script")?.ok_or("edit")?;
        Driver::new(&mut ui).click(&edit)?;
        Driver::new(&mut ui).settle()?;
        let named =
            |ui: &mut Runtime, path: &[&str]| -> Result<String, Box<dyn std::error::Error>> {
                let session = ui.find_descendant(&root, "session")?.ok_or("session")?;
                let found = ui.find(&session, path)?.ok_or(path.join("/"))?;
                Ok(Driver::new(ui).semantics(&found)?.name.unwrap_or_default())
            };
        let status = |ui: &mut Runtime| named(ui, &["editor", "status", "text"]);
        let chosen =
            |ui: &mut Runtime, path: &[&str]| -> Result<String, Box<dyn std::error::Error>> {
                let session = ui.find_descendant(&root, "session")?.ok_or("session")?;
                let select = ui.find(&session, path)?.ok_or(path.join("/"))?;
                let d = Driver::new(ui);
                let control = d.exposed_part(&select, "control")?;
                // A closed dropdown shows a grouped choice as "Group › Label".
                let Some(pert_ui::SemanticValue::Choice {
                    label: Some(label),
                    group,
                    ..
                }) = d.semantics(&control)?.value
                else {
                    return Ok(String::new());
                };
                Ok(group.map_or_else(|| label.clone(), |group| format!("{group} › {label}")))
            };
        assert!(status(&mut ui)?.starts_with("Compiles · 1 parameter · 0 references"));
        // Typing checks the draft; a reference names a module lexically.
        let session = ui.find_descendant(&root, "session")?.ok_or("session")?;
        let source = ui.find(&session, &["editor", "source"])?.ok_or("source")?;
        let mut d = Driver::new(&mut ui);
        d.click(&source)?;
        d.chord(pert_ui::KeyChord::primary('a'), KeyCode::KeyA)?;
        d.type_text("param rate = 2 [0, 10] \"Rate\"")?;
        d.key(KeyCode::Enter)?;
        d.type_text("src wobble = lfo-1.ou")?;
        d.key(KeyCode::Enter)?; // Accept the member before starting the next line.
        d.key(KeyCode::Enter)?;
        d.type_text("out1 = wobble * ")?;
        d.settle()?;
        assert!(
            status(&mut ui)?.starts_with("Line 3, column"),
            "{}",
            status(&mut ui)?
        );
        let mut d = Driver::new(&mut ui);
        d.type_text("rate")?;
        d.settle()?;
        assert_eq!(
            status(&mut ui)?,
            "Compiles · 1 parameter · 1 reference · 1 unbound"
        );
        let reference = ["editor", "bindings", "rows", "reference-0", "row"];
        let at = |leaf: &[&'static str]| -> Vec<&'static str> {
            reference
                .iter()
                .copied()
                .chain(leaf.iter().copied())
                .collect()
        };
        assert_eq!(named(&mut ui, &at(&["line", "reference"]))?, "lfo-1.out");
        assert_eq!(
            named(&mut ui, &at(&["state", "proposal", "text"]))?,
            "Unbound"
        );
        // The name match is a proposal the user confirms.
        let session = ui.find_descendant(&root, "session")?.ok_or("session")?;
        let suggest = ui
            .find(&session, &at(&["state", "proposal", "suggest", "button"]))?
            .ok_or("suggestion")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&suggest)?.name.as_deref(),
            Some("Use LFO 1 › Out")
        );
        Driver::new(&mut ui).click(&suggest)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(status(&mut ui)?, "Compiles · 1 parameter · 1 reference");
        let apply = ui
            .find(&session, &["editor", "actions", "apply"])?
            .ok_or("apply")?;
        Driver::new(&mut ui).click(&apply)?;
        Driver::new(&mut ui).settle()?;
        let feedback = ui.find_descendant(&root, "feedback")?.ok_or("feedback")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&feedback)?.name.as_deref(),
            Some("Applied.")
        );
        // The editor reads the Script again: the document holds the source
        // and the binding, and the card the new parameter.
        assert_eq!(status(&mut ui)?, "Compiles · 1 parameter · 1 reference");
        assert_eq!(chosen(&mut ui, &at(&["line", "target"]))?, "LFO 1 › Out");
        assert_eq!(selected(&ui).as_deref(), Some(script.as_str()));
        // Every name on the Script's card.
        let card = ui.find_descendant(&root, &script)?.ok_or("Script card")?;
        let mut on_card = Vec::new();
        let mut open = vec![card];
        while let Some(widget) = open.pop() {
            open.extend(ui.children(&widget)?);
            // A widget without semantics, such as a layout, names nothing.
            if let Ok(pert_ui::testing::Semantics {
                name: Some(name), ..
            }) = Driver::new(&mut ui).semantics(&widget)
            {
                on_card.push(name);
            }
        }
        assert!(on_card.iter().any(|n| n == "Rate"), "{on_card:?}");
        assert!(!on_card.iter().any(|n| n == "Depth"), "{on_card:?}");

        // A source that does not compile may be applied, with a warning, and
        // Revert reads the document again.
        let session = ui.find_descendant(&root, "session")?.ok_or("session")?;
        let source = ui.find(&session, &["editor", "source"])?.ok_or("source")?;
        let mut d = Driver::new(&mut ui);
        d.click(&source)?;
        d.chord(pert_ui::KeyChord::primary('a'), KeyCode::KeyA)?;
        d.type_text("out1 = ")?;
        d.settle()?;
        let revert = ui
            .find(&session, &["editor", "actions", "revert"])?
            .ok_or("revert")?;
        Driver::new(&mut ui).click(&revert)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(status(&mut ui)?, "Compiles · 1 parameter · 1 reference");
        let session = ui.find_descendant(&root, "session")?.ok_or("session")?;
        let source = ui.find(&session, &["editor", "source"])?.ok_or("source")?;
        let mut d = Driver::new(&mut ui);
        d.click(&source)?;
        d.chord(pert_ui::KeyChord::primary('a'), KeyCode::KeyA)?;
        d.type_text("out1 = ")?;
        d.settle()?;
        let apply = ui
            .find(&session, &["editor", "actions", "apply"])?
            .ok_or("apply")?;
        Driver::new(&mut ui).click(&apply)?;
        Driver::new(&mut ui).settle()?;
        let feedback = ui.find_descendant(&root, "feedback")?.ok_or("feedback")?;
        let said = Driver::new(&mut ui)
            .semantics(&feedback)?
            .name
            .unwrap_or_default();
        assert!(
            said.starts_with("Applied. The source does not compile"),
            "{said}"
        );
        assert!(status(&mut ui)?.starts_with("Line 1, column"));
        // The binding stays with the Script while its source does not compile.
        assert_eq!(chosen(&mut ui, &at(&["line", "target"]))?, "LFO 1 › Out");

        // An unrelated edit and its undo preserve the compile warning.
        add(&mut ui, "Filter")?;
        let focus = global_tools::stripe(&ui, &root)?;
        ui.focus(&focus)?;
        let mut driver = Driver::new(&mut ui);
        driver.chord(pert_ui::KeyChord::primary('z'), KeyCode::KeyZ)?;
        driver.settle()?;
        assert_eq!(
            driver.semantics(&feedback)?.name.as_deref(),
            Some(said.as_str())
        );
        // Undoing Apply leaves the private draft intact and warns about it.
        driver.chord(pert_ui::KeyChord::primary('z'), KeyCode::KeyZ)?;
        driver.settle()?;
        assert!(
            driver
                .semantics(&feedback)?
                .name
                .unwrap_or_default()
                .starts_with("Script changed.")
        );
        assert!(status(&mut ui)?.starts_with("Line 1, column"));

        // Another Script opens without the first one's outcome.
        add(&mut ui, "Script")?;
        let other = selected(&ui).ok_or("second Script")?;
        assert_ne!(other, script);
        let card = ui.find_descendant(&root, &other)?.ok_or("second card")?;
        // Wide enough that the open editor panel does not cover the card.
        ui.set_viewport(Viewport::new(2600., 1000., 1.)?)?;
        Driver::new(&mut ui).settle()?;
        let edit = ui.find_descendant(&card, "edit-script")?.ok_or("edit")?;
        Driver::new(&mut ui).click(&edit)?;
        Driver::new(&mut ui).settle()?;
        let feedback = ui.find_descendant(&root, "feedback")?.ok_or("feedback")?;
        let said = Driver::new(&mut ui)
            .semantics(&feedback)?
            .name
            .unwrap_or_default();
        assert_eq!(
            named(&mut ui, &["editor", "heading"])?,
            "Source of Script 2 · Ctrl+Space for suggestions"
        );
        assert_eq!(said, "");
        Ok(())
    }

    /// An LFO dropped on Filter Cutoff CV now connects directly under Stage 8,
    /// while an LFO dropped on Amplifier Pan CV, which takes no direct cable on
    /// the owned-patch path, becomes a route in a matrix added for it. The same
    /// drop again is refused without an edit; another source shares the matrix.
    #[test]
    fn dragging_a_modulator_onto_a_cv_input_adds_a_matrix_route() -> TestResult {
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let case = &song.case.as_ref().ok_or("fixture")?.cable;
        let filter = format!("node-{}", case.to.node.as_u64());
        let amplifier = "node-45";
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1650., 1000., 1.)?)?;
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        let add = ui.find_descendant(&root, "add-module")?.ok_or("add")?;
        let mut d = Driver::new(&mut ui);
        d.click(&add)?;
        d.type_text("LFO")?;
        d.key(KeyCode::Enter)?;
        d.settle()?;
        let selected = |ui: &Runtime| {
            ui.inspect().components.into_iter().find_map(|c| {
                match c.details.properties.get("selected_module") {
                    Some(pert_ui::InspectValue::Text(s)) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                }
            })
        };
        let lfo = selected(&ui).ok_or("new LFO")?;
        move_card(&mut ui, &root, &lfo, 320., 255.)?;
        let socket =
            |ui: &Runtime, module: &str, port: &str| -> Result<Point, Box<dyn std::error::Error>> {
                let card = ui.find_descendant(&root, module)?.ok_or("card")?;
                let socket = ui.find_descendant(&card, port)?.ok_or("port")?;
                let r = ui.bounds(&socket)?.ok_or("port bounds")?;
                Ok(r.center())
            };
        let status = |ui: &mut Runtime| -> Result<String, Box<dyn std::error::Error>> {
            let status = ui
                .find_descendant(&root, "cable-status")?
                .ok_or("feedback")?;
            Ok(Driver::new(ui).semantics(&status)?.name.unwrap_or_default())
        };
        let hint = |ui: &Runtime| {
            ui.inspect().components.into_iter().find_map(|c| {
                match c.details.properties.get("cable_hint") {
                    Some(pert_ui::InspectValue::Text(s)) if !s.is_empty() => Some(s.clone()),
                    _ => None,
                }
            })
        };
        // Drags from a module's output to a target socket, returning the hint
        // shown before release.
        let drag_to = |ui: &mut Runtime,
                       from: &str,
                       to: &str,
                       port: &str|
         -> Result<Option<String>, Box<dyn std::error::Error>> {
            let (start, end) = (socket(ui, from, "out-out")?, socket(ui, to, port)?);
            let mut driver = Driver::new(ui);
            let mut drag = driver.begin_drag(start)?;
            drag.move_to(end)?;
            let shown = hint(drag.runtime());
            drag.release()?;
            Ok(shown)
        };
        // Under Stage 8, LFO out → Filter cutoff_cv connects directly as a cable.
        assert_eq!(
            drag_to(&mut ui, &lfo, &filter, "in-cutoff_cv")?.as_deref(),
            Some("Release to connect")
        );
        assert_eq!(status(&mut ui)?, "Connected");

        // Amplifier Pan CV takes no direct cable, so the drop adds a Mod Matrix route.
        let drag = |ui: &mut Runtime, from: &str| drag_to(ui, from, amplifier, "in-pan_cv");
        assert_eq!(
            drag(&mut ui, &lfo)?.as_deref(),
            Some("Release to add a Mod matrix route")
        );
        assert_eq!(status(&mut ui)?, "Added a Mod matrix route");
        let matrix = selected(&ui).ok_or("matrix selected")?;
        let card = ui.find_descendant(&root, &matrix)?.ok_or("matrix card")?;
        let route = ui.find_descendant(&card, "route-0")?.ok_or("route")?;
        let heading = ui.find_descendant(&route, "heading")?.ok_or("heading")?;
        let text = ui.find_descendant(&heading, "text")?.ok_or("text")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&text)?.name.as_deref(),
            Some("Route 1")
        );
        let route_status = ui.find_descendant(&route, "status")?.ok_or("status")?;
        let text = ui.find_descendant(&route_status, "text")?.ok_or("text")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&text)?.name.as_deref(),
            Some("Zero amount")
        );

        // The same route again is refused before release and makes no edit.
        assert_eq!(
            drag(&mut ui, &lfo)?.as_deref(),
            Some("This route already exists")
        );
        assert_eq!(status(&mut ui)?, "This route already exists");

        // Another source takes the next slot of the same matrix.
        let envelope = "node-44";
        assert!(ui.find_descendant(&root, envelope)?.is_some());
        assert_eq!(
            drag(&mut ui, envelope)?.as_deref(),
            Some("Release to add a Mod matrix route")
        );
        assert_eq!(status(&mut ui)?, "Added a Mod matrix route");
        assert_eq!(selected(&ui).as_deref(), Some(matrix.as_str()));
        let card = ui.find_descendant(&root, &matrix)?.ok_or("matrix card")?;
        let route = ui.find_descendant(&card, "route-1")?.ok_or("route")?;
        let heading = ui.find_descendant(&route, "heading")?.ok_or("heading")?;
        let text = ui.find_descendant(&heading, "text")?.ok_or("text")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&text)?.name.as_deref(),
            Some("Route 2")
        );
        // Both sources' sockets and the destination's dial carry the matrix mark.
        let property = |ui: &Runtime,
                        widget: &WidgetId,
                        name: &str|
         -> Result<String, Box<dyn std::error::Error>> {
            let id = ui.inspection_id(widget)?;
            let found = ui.query(
                &pert_ui::InspectionQuery::components(pert_ui::Selector::id(id))
                    .detail(pert_ui::Detail::Full),
            );
            match found
                .components
                .first()
                .and_then(|c| c.details.properties.get(name))
            {
                Some(pert_ui::InspectValue::Text(text)) => Ok(text.clone()),
                _ => Err(format!("no {name}").into()),
            }
        };
        let outputs = |ui: &Runtime, card: &str| -> Result<String, Box<dyn std::error::Error>> {
            let card = ui.find_descendant(&root, card)?.ok_or("card")?;
            property(ui, &card, "routed_outputs")
        };
        let pan = |ui: &Runtime| -> Result<String, Box<dyn std::error::Error>> {
            let card = ui.find_descendant(&root, amplifier)?.ok_or("amp card")?;
            let cell = within(ui, &card, "pan", "cell")?.ok_or("pan cell")?;
            property(ui, &cell, "marks")
        };
        assert_eq!(outputs(&ui, &lfo)?, "out-out");
        assert_eq!(outputs(&ui, envelope)?, "out-out");
        assert!(pan(&ui)?.contains("matrix"));

        // Showing a route outlines the cards it joins.
        let action = |ui: &mut Runtime, slot: usize, part: &str| -> TestResult {
            let card = ui.find_descendant(&root, &matrix)?.ok_or("matrix card")?;
            let route = ui
                .find_descendant(&card, &format!("route-{slot}"))?
                .ok_or("route")?;
            let part = ui.find_descendant(&route, part)?.ok_or("action")?;
            let button = ui.find_descendant(&part, "button")?.ok_or("button")?;
            let mut d = Driver::new(ui);
            d.click(&button)?;
            d.settle()?;
            Ok(())
        };
        let outlined = |ui: &Runtime| {
            ui.inspect()
                .components
                .into_iter()
                .filter(|c| c.visible)
                .find_map(|c| match c.details.properties.get("route_modules") {
                    Some(pert_ui::InspectValue::Text(s)) => Some(s.clone()),
                    _ => None,
                })
        };
        action(&mut ui, 0, "show")?;
        assert_eq!(selected(&ui).as_deref(), Some(matrix.as_str()));
        assert_eq!(outlined(&ui), Some(format!("{lfo} {amplifier}")));

        // Removing a route takes its marks at once; the dial keeps the
        // envelope route's mark until that route goes too.
        action(&mut ui, 0, "remove")?;
        assert_eq!(outputs(&ui, &lfo)?, "");
        assert_eq!(outlined(&ui).as_deref(), Some(""));
        assert!(pan(&ui)?.contains("matrix"));
        action(&mut ui, 1, "remove")?;
        assert_eq!(outputs(&ui, envelope)?, "");
        assert!(!pan(&ui)?.contains("matrix"));
        Ok(())
    }

    #[test]
    fn a_failed_canvas_projection_can_retry_the_same_project_edit() -> TestResult {
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let session = u128::from_be_bytes(song.core.snapshot().revision().instance().as_bytes());
        let node = song.case.as_ref().ok_or("missing fixture")?.cable.to.node;
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1440., 900., 1.)?)?;
        let root = mount_workspace(&mut ui, song)?;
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
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1440., 900., 1.)?)?;
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        let reset = ui
            .find_descendant(&root, "reset-parameter")?
            .ok_or("reset")?;
        assert!(Driver::new(&mut ui).semantics(&reset)?.disabled);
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
            ("add-module", "LFO", "3"),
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
            .ok_or("module list")?;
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
        let rate = ui.find_descendant(&card, "rate")?.ok_or("rate help")?;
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

        // Enter activates the newly created module even though it is already selected.
        ui.focus(&tree)?;
        Driver::new(&mut ui).key(KeyCode::Enter)?;
        Driver::new(&mut ui).settle()?;
        let wave = ui
            .find_descendant(
                &root,
                &format!("inspect-module-{selected}/parameters/waveform"),
            )?
            .ok_or("waveform row")?;
        ui.reveal(&wave)?;
        Driver::new(&mut ui).settle()?;
        let wave = ui
            .find_descendant(&wave, "selector")?
            .ok_or("waveform selector")?;
        let mut driver = Driver::new(&mut ui);
        let control = driver.exposed_part(&wave, "control")?;
        let options = driver.exposed_part(&wave, "options")?;
        driver.click(&control)?;
        use synth_project_v2::choices::LfoWaveform;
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
        assert!(!driver.semantics(&reset)?.disabled);
        driver.click(&reset)?;
        driver.type_text("Modulation rate")?;
        driver.key(KeyCode::Enter)?;
        driver.settle()?;
        let card = ui
            .find_descendant(&canvas, &selected)?
            .ok_or("created LFO")?;
        let rate = ui.find_descendant(&card, "rate")?.ok_or("rate help")?;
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
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        let views = ui.find_descendant(&root, "canvas")?.ok_or("canvases")?;
        let canvas = ui
            .find_descendant(&views, &format!("instrument-{}", bass.id.as_u64()))?
            .ok_or("bass canvas")?;
        let module = format!("node-{}", filter.id.as_u64());
        let frame = ui.find(&canvas, &[&module])?.ok_or("filter frame")?;
        let readout = within(&ui, &frame, "cutoff", "value")?.ok_or("cutoff")?;
        let badge = within(&ui, &frame, "cutoff", "port-links")?.ok_or("link count")?;
        let dial = within(&ui, &frame, "cutoff", "knob")?.ok_or("cutoff knob")?;
        let reference = within(&ui, &frame, "resonance", "knob")?.ok_or("resonance knob")?;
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

        let edges: Vec<_> = bass
            .patch
            .graph
            .edges
            .iter()
            .filter(|e| e.to.node == filter.id && e.to.port.as_str() == "cutoff_cv")
            .collect();
        assert_eq!(edges.len(), 2);
        for e in edges {
            let key = format!("edge-{}", e.id.as_u64());
            let row = ui
                .find_descendant(&root, &key)?
                .ok_or("cutoff source row")?;
            ui.reveal(&row)?;
            Driver::new(&mut ui).settle()?;
            Driver::new(&mut ui).click(&row)?;
            trace(&ui, "1", &format!("node-{}", e.from.node.as_u64()))?;
            let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
            let filter = ui
                .find(&modules, &[&format!("module-{module}")])?
                .ok_or("filter")?;
            Driver::new(&mut ui).click(&filter)?;
            Driver::new(&mut ui).click(&badge)?;
            trace(&ui, "2", &module)?;
        }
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
        let badge = within(&ui, &frame, "cutoff", "port-links")?.ok_or("remaining cutoff cable")?;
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
            .find_descendant(&root, &format!("edge-{}", remaining.id.as_u64()))?
            .ok_or("surviving edge identity")?;
        ui.reveal(&row)?;
        Driver::new(&mut ui).settle()?;
        Driver::new(&mut ui).click(&row)?;
        let value = within(&ui, &frame, "cutoff", "value")?.ok_or("updated cutoff")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&value)?.value,
            Some(pert_ui::SemanticValue::Text("860".into()))
        );
        Ok(())
    }

    #[test]
    fn reopen_both_left_panels_from_the_stripe() -> TestResult {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        let patch = ui.find_descendant(&root, "patch-view")?.ok_or("patch")?;
        let stripe = ui
            .find_descendant(&patch, "stripe-left")?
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
            Driver::new(&mut ui).click_at(point)?;
            assert_eq!(
                (visible(&ui, "instrument-tree"), visible(&ui, "module-tree")),
                (instruments, modules)
            );
        }
        for key in ["instruments", "modules"] {
            let panel = ui.find_descendant(&patch, key)?.ok_or("panel")?;
            let hide = ui.find_descendant(&panel, "hide")?.ok_or("hide button")?;
            Driver::new(&mut ui).click(&hide)?;
        }
        assert!(!visible(&ui, "instrument-tree") && !visible(&ui, "module-tree"));
        let restore = ui
            .find_descendant(&root, "toggle-patch-panels")?
            .ok_or("restore")?;
        Driver::new(&mut ui).click(&restore)?;
        assert!(visible(&ui, "instrument-tree") && visible(&ui, "module-tree"));
        Ok(())
    }
    #[test]
    fn stockholm_cards_contain_their_rows_and_ports() -> TestResult {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let song = crate::song::Song::open().map_err(|e| e as Box<dyn std::error::Error>)?;
        let snapshot = song.core.snapshot();
        let root = mount_workspace(&mut ui, song)?;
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
            for card in ui.children(&patch)? {
                let frame = ui.bounds(&card)?.ok_or("missing card bounds")?;
                let footer = ui.find(&card, &["footer"])?.ok_or("missing footer")?;
                let footer = ui.bounds(&footer)?.ok_or("missing footer bounds")?;
                let body = ui.find(&card, &["content"])?.ok_or("missing controls")?;
                // Keep subpixel tolerance at the card and footer edges.
                let content = Rect::new(
                    frame.x() - 0.01,
                    frame.y() - 0.01,
                    frame.width() + 0.02,
                    footer.y() - frame.y() + 0.02,
                )?;
                for row in ui.children(&body)? {
                    let r = ui.bounds(&row)?.ok_or("missing row bounds")?;
                    assert!(
                        content.contains_rect(r),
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
                checked += 1;
            }
        }
        assert_eq!(checked, 70);
        Ok(())
    }

    #[test]
    fn stockholm_switches_both_views_and_keeps_filter_edits() -> TestResult {
        let mut ui = crate::test_runtime();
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
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        let tree = ui
            .find_descendant(&root, "instrument-tree")?
            .ok_or("instruments")?;
        let canvas = ui.find_descendant(&root, "canvas")?.ok_or("canvas")?;
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        let target = ui.find_descendant(&canvas, &bass)?.ok_or("bass canvas")?;
        let cutoff = within(&ui, &target, "cutoff", "value")?.ok_or("cutoff")?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&cutoff)?;
        driver.type_text("812")?;
        driver.key(KeyCode::Enter)?;
        let second_row = format!("module-{second}");
        let row = ui.find(&modules, &[&second_row])?.ok_or("oscillator row")?;
        Driver::new(&mut ui).click(&row)?;
        Driver::new(&mut ui).settle()?;
        let waveform = ui
            .find_descendant(&root, &format!("inspect-{second_row}/parameters/waveform"))?
            .ok_or("inspector waveform")?;
        let anchor = ui
            .find_descendant(&waveform, "select")?
            .ok_or("inspector selector anchor")?;
        ui.reveal(&anchor)?;
        Driver::new(&mut ui).settle()?;
        let mut driver = Driver::new(&mut ui);
        driver.click(&anchor)?;
        driver.key(KeyCode::ArrowDown)?;
        driver.key(KeyCode::Enter)?;
        let osc = ui.find(&target, &[second])?.ok_or("second oscillator")?;
        let shapes = ui
            .find_descendant(&osc, "waveform-editor")?
            .ok_or("canvas waveform editor")?;
        let wave = ui
            .find_descendant(&shapes, "editor")?
            .ok_or("canvas waveform")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&wave)?.value,
            Some(pert_ui::SemanticValue::Text("Triangle".into()))
        );
        for (field, text) in [("frequency", "512.5"), ("pulse_width", "37.5")] {
            let inspector_editor = ui
                .find_descendant(
                    &ui.find_descendant(
                        &root,
                        &format!("inspect-{second_row}/parameters/{field}"),
                    )?
                    .ok_or("numeric inspector row")?,
                    "value",
                )?
                .ok_or("numeric inspector editor")?;
            ui.reveal(&inspector_editor)?;
            Driver::new(&mut ui).settle()?;
            let mut driver = Driver::new(&mut ui);
            driver.click(&inspector_editor)?;
            driver.type_text(text)?;
            driver.key(KeyCode::Enter)?;
            let canvas_editor =
                within(&ui, &osc, field, "value")?.ok_or("numeric canvas editor")?;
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
            let last = ui.children(&patch)?.last().cloned().ok_or("last module")?;
            let key = format!("module-{}", ui.key(&last)?);
            assert!(ui.find(&modules, &[&key])?.is_some(), "{key}");
        }
        for (key, expected) in [(first, "Pulse"), (second, "Triangle")] {
            let osc = ui.find(&target, &[key])?.ok_or("oscillator")?;
            let shapes = ui
                .find_descendant(&osc, "waveform-editor")?
                .ok_or("waveform editor")?;
            let wave = ui.find_descendant(&shapes, "editor")?.ok_or("waveform")?;
            assert_eq!(
                Driver::new(&mut ui).semantics(&wave)?.value,
                Some(pert_ui::SemanticValue::Text(expected.into()))
            );
        }
        assert!(matches!(
            Driver::new(&mut ui).semantics(&cutoff)?.value,
            Some(pert_ui::SemanticValue::Text(value)) if value=="812"
        ));
        Ok(())
    }

    #[test]
    fn amplifier_cables_meet_the_painted_ports_through_drag_and_zoom() -> TestResult {
        use pert_ui::{PathElement, component::DrawCommand};
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let amplifier = ui.find_descendant(&root, "node-45")?.ok_or("amplifier")?;
        let input = ui
            .find_descendant(&amplifier, "in-in")?
            .ok_or("audio input")?;
        let output = ui
            .find_descendant(&amplifier, "out-out")?
            .ok_or("audio output")?;
        let labels = |ui: &Runtime,
                      keys: &[&str]|
         -> Result<Vec<pert_ui::Rect>, Box<dyn std::error::Error>> {
            keys.iter()
                .map(|key| {
                    let label = ui
                        .find_descendant(&amplifier, &format!("name-{key}"))?
                        .ok_or("socket label")?;
                    Ok(ui.bounds(&label)?.ok_or("label bounds")?)
                })
                .collect()
        };
        let verify = |ui: &mut Runtime| -> TestResult {
            let left = ui.bounds(&input)?.ok_or("input bounds")?;
            let right = ui.bounds(&output)?.ok_or("output bounds")?;
            // The controls sit between the widest labels on either side.
            let inner_left = labels(ui, &["in-in", "in-in_l", "in-in_r", "in-cv", "in-pan_cv"])?
                .iter()
                .map(|r| r.x() + r.width())
                .fold(f32::MIN, f32::max);
            let inner_right = labels(ui, &["out-out", "out-out_l", "out-out_r"])?
                .iter()
                .map(|r| r.x())
                .fold(f32::MAX, f32::min);
            let mut body_left = f32::MAX;
            let mut body_right = f32::MIN;
            for key in ["level", "pan", "cv_bipolar"] {
                let field = ui
                    .find_descendant(&amplifier, key)?
                    .ok_or("amplifier control")?;
                let body = ui.bounds(&field)?.ok_or("control bounds")?;
                assert!(
                    inner_left <= body.x() && body.x() + body.width() <= inner_right,
                    "{key} outside middle column"
                );
                body_left = body_left.min(body.x());
                body_right = body_right.max(body.x() + body.width());
            }
            let scene = ui.paint()?;
            let title = ui
                .find_descendant(&amplifier, "title")?
                .ok_or("amplifier title")?;
            let footer = ui
                .find_descendant(&amplifier, "footer")?
                .ok_or("amplifier footer")?;
            let title = ui.bounds(&title)?.ok_or("title bounds")?;
            let footer = ui.bounds(&footer)?.ok_or("footer bounds")?;
            for (from, to) in [(inner_left, body_left), (body_right, inner_right)] {
                assert!(
                    scene
                        .commands()
                        .iter()
                        .any(|cmd| matches!(cmd,DrawCommand::FillRect {rect,..}
                            if rect.x() >= from - 0.1 && rect.x() + rect.width() <= to + 0.1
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
                    let center = rect.center();
                    (rect.width() == rect.height() && hit.contains(center))
                        .then_some((center.x(), center.y()))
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
        let frame = ui.bounds(&amplifier)?.ok_or("frame")?;
        let start = Point::new(frame.x() + 40.0, frame.y() + 18.0)?;
        let end = start.offset(24.0, 30.0)?;
        pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, end, PointerKind::Move)?;
        verify(&mut ui)?;
        pointer(&mut ui, end, PointerKind::Release(PointerButton::Primary))?;
        pointer(
            &mut ui,
            start,
            PointerKind::Pinch(pert_ui::Magnification::new(1.25)?),
        )?;
        assert!(ui.bounds(&amplifier)?.ok_or("zoomed frame")?.width() > frame.width());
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
    fn missing_preview_reports_the_window_title() -> TestResult {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(640., 480., 1.)?)?;
        use workspace::{Editor, Navigation};
        let owner = Rc::new(std::cell::RefCell::new(
            crate::song::Song::connection_lab().map_err(crate::document::app_error)?,
        ));
        let nav = Navigation::new(&ui, &owner, crate::icons::Icons::register(&ui)?)?;
        let missing = Editor::Preview(preview::Workspace::Analyze);
        let root = ui.mount_tree(Button::new("Try", nav.open(missing)).key("try"))?;
        nav.root.replace(Some(root.clone()));
        nav.visit(missing)?;
        nav.visit(Editor::Patch)?;
        let entry = nav.history.back()?.ok_or("no previous entry")?;
        nav.show(&mut ui, *entry.value(), workspace::Visit::Replay)?;
        assert_eq!(
            nav.history.current().get()?.ok_or("current")?.value(),
            &Editor::Patch
        );
        nav.status.set(String::new())?;
        let mut driver = Driver::new(&mut ui);
        driver.settle()?;
        driver.click(&root)?;
        driver.settle()?;
        assert!(nav.status.get()?.contains("Analyze"));
        Ok(())
    }

    #[test]
    fn preview_links_keep_global_tools_and_return_to_the_pattern() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let tabs = ui.find_descendant(&root, "views")?.ok_or("tabs")?;
        let keys = ui.find_descendant(&root, "piano-keys")?.ok_or("keys")?;
        let initial = ui.bounds(&keys)?;
        let focus = global_tools::stripe(&ui, &root)?;
        ui.focus(&focus)?;
        let mut driver = Driver::new(&mut ui);
        driver.settle()?;
        for key in [
            KeyCode::F10,
            KeyCode::ArrowRight,
            KeyCode::ArrowRight,
            KeyCode::ArrowDown,
            KeyCode::Home,
            KeyCode::ArrowRight,
            KeyCode::Home,
            KeyCode::Enter,
        ] {
            driver.key(key)?;
        }
        Driver::new(&mut ui).settle()?;
        let visible = |ui: &Runtime, key: &str| {
            ui.inspect()
                .components
                .iter()
                .any(|c| c.visible && c.key == key)
        };
        assert!(visible(&ui, "embedded-roll") && visible(&ui, "timeline"));
        let mut current = "arrangement";
        for next in [
            "piano-roll",
            "note-grid",
            "piano-roll",
            "mod-grid",
            "mixer",
            "analyze",
            "samples",
            "analyze",
        ] {
            let tab = ui.find(&tabs, &[current])?.ok_or("source")?;
            let button = ui
                .find_descendant(&tab, &format!("open-{next}"))?
                .ok_or("destination")?;
            Driver::new(&mut ui).click(&button)?;
            Driver::new(&mut ui).settle()?;
            assert!(visible(&ui, next), "{next}");
            assert_eq!(ui.bounds(&keys)?, initial);
            current = next;
        }
        let toggle = ui.find_descendant(&root, "compare")?.ok_or("compare")?;
        Driver::new(&mut ui).click(&toggle)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&toggle)?.value,
            Some(pert_ui::SemanticValue::Bool(false))
        );
        let mut driver = Driver::new(&mut ui);
        for key in [
            KeyCode::F10,
            KeyCode::End,
            KeyCode::ArrowDown,
            KeyCode::Home,
            KeyCode::ArrowRight,
        ] {
            driver.key(key)?;
        }
        assert!(visible(&ui, "submenu/patch-help"));
        Driver::new(&mut ui).key(KeyCode::Enter)?;
        assert!(visible(&ui, "patch"));
        Ok(())
    }

    #[test]
    fn replacement_switches_commands_only_after_the_original_closes() -> TestResult {
        use crate::song::Song;
        use std::cell::RefCell;
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280., 820., 1.)?)?;
        let commands = commands::Commands::new(&mut ui)?;
        let owner = Rc::new(RefCell::new(
            Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?,
        ));
        let root = mount_with_commands(
            &mut ui,
            owner.clone(),
            None,
            None,
            "original".into(),
            commands.clone(),
            None,
        )?;
        Driver::new(&mut ui).settle()?;
        let pin = ui.find_descendant(&root, "pin-instrument")?.ok_or("pin")?;
        Driver::new(&mut ui).click(&pin)?;
        assert!(commands.session()?.instruments.pin().get()?.is_some());
        let stale = owner
            .borrow()
            .core
            .close_intent()
            .map_err(|e| e as Box<dyn std::error::Error>)?;
        {
            let mut song = owner.borrow_mut();
            let revision = song.core.snapshot().revision();
            let (_, node, _) = song
                .parameter_nodes()
                .map_err(|e| e as Box<dyn std::error::Error>)?
                .into_iter()
                .find(|(_, _, kind)| kind == "envelope")
                .ok_or("envelope")?;
            song.write_field_json(revision.expected(), node, "/attack", "1.25")
                .map_err(|e| e as Box<dyn std::error::Error>)?;
        }
        let replace = |ui: &mut Runtime, close| {
            let next = Song::connection_lab().map_err(crate::document::app_error)?;
            mount_with_commands(
                ui,
                Rc::new(RefCell::new(next)),
                None,
                None,
                "replacement".into(),
                commands.clone(),
                Some((&root, close)),
            )
        };
        assert!(replace(&mut ui, stale).is_err());
        let show_analyze = |ui: &mut Runtime, root: &WidgetId| -> TestResult {
            let focus = global_tools::stripe(ui, root)?;
            ui.focus(&focus)?;
            let mut driver = Driver::new(ui);
            driver.chord(pert_ui::KeyChord::primary('p').shifted(), KeyCode::KeyP)?;
            driver.type_text("Analyze")?;
            driver.key(KeyCode::Enter)?;
            driver.settle()?;
            let tabs = ui.find_descendant(root, "views")?.ok_or("views")?;
            let analyze = ui.find(&tabs, &["analyze"])?.ok_or("analyze")?;
            assert!(ui.bounds(&analyze)?.is_some());
            Ok(())
        };
        Driver::new(&mut ui).settle()?;
        assert!(commands.session()?.instruments.pin().get()?.is_some());
        show_analyze(&mut ui, &root)?;
        assert!(commands.session()?.nav.history.state().get()?.can_go_back());
        let close = owner
            .borrow()
            .core
            .close_intent()
            .map_err(|e| e as Box<dyn std::error::Error>)?;
        global_tools::click(&mut ui, &root, "Keyboard")?;
        let panels = layout::capture(&ui, &root).map_err(crate::document::app_error)?;
        let next = replace(&mut ui, close)?;
        Driver::new(&mut ui).settle()?;
        assert!(ui.children(&root).is_err());
        assert!(commands.session()?.instruments.pin().get()?.is_none());
        assert!(!commands.session()?.nav.history.state().get()?.can_go_back());
        assert_eq!(
            layout::capture(&ui, &next).map_err(crate::document::app_error)?,
            panels
        );
        let visible = |ui: &Runtime| {
            ui.inspect()
                .components
                .iter()
                .any(|c| c.key == "piano-keys" && c.visible)
        };
        assert!(!visible(&ui));
        let indicator = global_tools::stripe(&ui, &next)?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&indicator)?.items[0].expanded,
            Some(false)
        );
        for expected in [true, false] {
            global_tools::click(&mut ui, &next, "Keyboard")?;
            assert_eq!(visible(&ui), expected);
        }
        commands
            .session()?
            .nav
            .defaults
            .reset(&mut ui, &next)
            .map_err(crate::document::app_error)?;
        Driver::new(&mut ui).settle()?;
        assert!(visible(&ui));
        assert_eq!(
            Driver::new(&mut ui).semantics(&indicator)?.items[0].expanded,
            Some(true)
        );
        show_analyze(&mut ui, &next)?;
        Ok(())
    }

    #[test]
    fn registered_editors_match_the_mounted_document() -> TestResult {
        use workspace::Editor;
        let mut keys = std::collections::BTreeSet::new();
        for editor in Editor::all() {
            let (key, title) = editor.destination();
            assert!(keys.insert(key), "{key}");
            assert!(!title.is_empty());
        }
        for imported in [false, true] {
            let mut ui = crate::test_runtime();
            ui.set_viewport(Viewport::new(1280., 820., 1.)?)?;
            let song = if imported {
                crate::song::Song::import_v1(
                    &std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
                        .join("../../corpus/v2-reference/projects/subtractive-voice.ptz"),
                )
            } else {
                crate::song::Song::connection_lab()
            }
            .map_err(crate::document::app_error)?;
            let root = mount_workspace(&mut ui, song)?;
            Driver::new(&mut ui).settle()?;
            let tabs = ui.find_descendant(&root, "views")?.ok_or("tabs")?;
            let context = ui.command_context(pert_ui::CommandSource::Programmatic);
            let report = ui
                .commands_for(&context)?
                .into_iter()
                .find(|row| row.name == "Conversion report")
                .ok_or("report command")?;
            assert_eq!(report.enabled?, imported);
            for editor in Editor::all() {
                let key = editor.destination().0;
                assert_eq!(
                    ui.find(&tabs, &[key])?.is_some(),
                    imported || editor != Editor::Report,
                    "{key}"
                );
            }
            if imported {
                let focus = global_tools::stripe(&ui, &root)?;
                ui.focus(&focus)?;
                let mut driver = Driver::new(&mut ui);
                driver.chord(pert_ui::KeyChord::primary('p').shifted(), KeyCode::KeyP)?;
                driver.type_text("Conversion report")?;
                driver.key(KeyCode::Enter)?;
                driver.settle()?;
                assert!(
                    ui.inspect()
                        .components
                        .iter()
                        .any(|c| c.visible && c.key == "conversion-report")
                );
            }
        }
        Ok(())
    }

    #[test]
    fn command_palette_and_navigation_history_restore_editors() -> TestResult {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280., 820., 1.)?)?;
        let commands = commands::Commands::new(&mut ui)?;
        let owner = Rc::new(std::cell::RefCell::new(
            crate::song::Song::connection_lab().map_err(crate::document::app_error)?,
        ));
        let root = mount_with_commands(
            &mut ui,
            owner.clone(),
            None,
            None,
            "history".into(),
            commands,
            None,
        )?;
        Driver::new(&mut ui).settle()?;
        let state = || -> Result<_, RuntimeError> {
            let song = owner.borrow();
            Ok((
                song.core.snapshot().revision(),
                song.core
                    .history_position()
                    .map_err(crate::document::app_error)?,
            ))
        };
        let before = state()?;
        let focus = global_tools::stripe(&ui, &root)?;
        ui.focus(&focus)?;
        let mut driver = Driver::new(&mut ui);
        driver.chord(pert_ui::KeyChord::primary('p').shifted(), KeyCode::KeyP)?;
        driver.type_text("Analyze")?;
        driver.key(KeyCode::Enter)?;
        driver.settle()?;
        let visible = |ui: &Runtime, key: &str| {
            ui.inspect()
                .components
                .iter()
                .any(|c| c.visible && c.key == key)
        };
        assert!(visible(&ui, "analyze"));
        let nav = ui
            .find_descendant(&root, "navigator")?
            .ok_or("navigation")?;
        for (action, view) in [("back", "patch"), ("forward", "analyze")] {
            let button = ui.find_descendant(&nav, action)?.ok_or("button")?;
            let mut driver = Driver::new(&mut ui);
            driver.click(&button)?;
            driver.settle()?;
            assert!(visible(&ui, view), "{view}");
            assert_eq!(state()?, before);
        }
        Ok(())
    }

    #[test]
    fn compact_patch_keeps_both_trees_interactive() -> TestResult {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(640., 480., 1.)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        for key in ["instrument-tree", "module-tree", "status-bar"] {
            let id = ui.find_descendant(&root, key)?.ok_or("control")?;
            let r = ui.bounds(&id)?.ok_or("bounds")?;
            assert!(r.height() >= 12. && r.width() >= 12., "{key} {r:?}");
        }
        assert!(
            ui.validation_report().issues.is_empty(),
            "{:?}",
            ui.validation_report().issues
        );
        Ok(())
    }

    #[test]
    fn global_tools_share_the_bottom_and_record_key_presses() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let find = |ui: &Runtime, key: &str| -> Result<WidgetId, Box<dyn std::error::Error>> {
            ui.find_descendant(&root, key)?
                .ok_or_else(|| format!("missing {key}").into())
        };
        let keys = find(&ui, "piano-keys")?;
        let plot = find(&ui, "note-plot")?;
        let left = ui.bounds(&keys)?.ok_or("keyboard bounds")?;
        let right = ui.bounds(&plot)?.ok_or("history bounds")?;
        assert!(left.x() + left.width() <= right.x() && (left.y() - right.y()).abs() < 0.1);
        let point = Point::new(left.x() + 7., left.y() + 10.)?;
        pointer(&mut ui, point, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, point, PointerKind::Release(PointerButton::Primary))?;
        let populated = |ui: &Runtime| {
            ui.inspect().components.iter().any(|c| {
            matches!(c.details.properties.get("notes"), Some(pert_ui::InspectValue::Text(notes)) if !notes.is_empty())
        })
        };
        assert!(populated(&ui));
        let clear = find(&ui, "clear-history")?;
        Driver::new(&mut ui).click(&clear)?;
        Driver::new(&mut ui).settle()?;
        assert!(!populated(&ui));
        let start = Point::new((left.x() + left.width() + right.x()) / 2., left.y() + 20.)?;
        let end = start.offset(100., 0.)?;
        Driver::new(&mut ui).drag(start, end)?;
        assert!(ui.bounds(&keys)?.ok_or("resized keys")?.width() > left.width());
        assert!(ui.bounds(&plot)?.ok_or("resized history")?.width() < right.width());
        global_tools::click(&mut ui, &root, "Note history")?;
        assert!(ui.bounds(&keys)?.ok_or("full keyboard")?.width() >= left.width() + right.width());
        Ok(())
    }

    #[test]
    fn bottom_stripe_restores_both_tools_after_their_headers_hide_them() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let stripe = global_tools::stripe(&ui, &root)?;
        for key in ["keyboard", "note-history"] {
            let panel = ui.find_descendant(&root, key)?.ok_or("panel")?;
            let hide = ui.find_descendant(&panel, "hide")?.ok_or("hide")?;
            Driver::new(&mut ui).click(&hide)?;
            Driver::new(&mut ui).settle()?;
        }
        let items = Driver::new(&mut ui).semantics(&stripe)?.items;
        assert_eq!(items.len(), 3);
        assert!(items.iter().all(|item| item.expanded == Some(false)));
        for title in ["Keyboard", "Note history"] {
            global_tools::click(&mut ui, &root, title)?;
        }
        let items = Driver::new(&mut ui).semantics(&stripe)?.items;
        assert_eq!(
            items
                .iter()
                .filter(|item| item.expanded == Some(true))
                .count(),
            2
        );
        for key in ["piano-keys", "note-plot"] {
            assert!(
                ui.inspect()
                    .components
                    .iter()
                    .any(|c| c.key == key && c.visible)
            );
        }
        Ok(())
    }

    #[test]
    fn held_key_keeps_its_instrument_when_following_changes() -> TestResult {
        use synth_project_v2::identity::InstrumentId;
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1200., 500., 1.)?)?;
        let a = InstrumentId::try_from(23)?;
        let b = InstrumentId::try_from(24)?;
        let context = context::Instruments::new(
            &ui,
            [(a, "Bass".into()), (b, "Bass".into())].into(),
            Some(a),
        );
        let tools = pert_ui::ToolWindowController::new();
        let audition = audition::Controller::new(
            &ui,
            crate::song::Song::connection_lab()
                .map_err(crate::document::app_error)?
                .core
                .snapshot(),
            &crate::console::Console::new(&ui),
        )?;
        let (keyboard, history) = keyboard::panels(
            &ui,
            crate::icons::Icons::register(&ui)?.as_ref(),
            context.clone(),
            tools.clone(),
            audition.clone(),
        )?;
        let root = ui.mount_tree(
            pert_ui::ToolWindowLayout::new(Label::new("Editor").key("center"))
                .controller(&tools)
                .edge(pert_ui::ToolEdge::Bottom, pert_ui::EdgeMode::Panels)
                .window(keyboard)
                .window(history)
                .key("tools"),
        )?;
        Driver::new(&mut ui).settle()?;
        let pin = ui.find_descendant(&root, "pin-instrument")?.ok_or("pin")?;
        Driver::new(&mut ui).click(&pin)?;
        context.choose(Some("instrument-24"))?;
        assert_eq!(context.target()?.get()?, Some(a));
        let keys = ui.find_descendant(&root, "piano-keys")?.ok_or("keys")?;
        let bounds = ui.bounds(&keys)?.ok_or("bounds")?;
        let at = Point::new(bounds.x() + 7., bounds.y() + 10.)?;
        pointer(&mut ui, at, PointerKind::Press(PointerButton::Primary))?;
        context.toggle_pin()?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(context.target()?.get()?, Some(b));
        let held = |ui: &Runtime, key: &str| {
            ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("held_instrument"),Some(pert_ui::InspectValue::Text(value)) if value==key))
        };
        assert!(held(&ui, "instrument-23"));
        let outside = Point::new(10., 10.)?;
        assert!(!bounds.contains(outside));
        pointer(&mut ui, outside, PointerKind::Move)?;
        assert!(held(&ui, "instrument-23"));
        pointer(
            &mut ui,
            outside,
            PointerKind::Release(PointerButton::Primary),
        )?;
        assert!(held(&ui, ""));
        let wait_for_refusal = |ui: &mut Runtime| -> TestResult {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            while !audition.status().get()?.contains("Cannot preview") {
                assert!(std::time::Instant::now() < deadline);
                Driver::new(ui).settle()?;
                std::thread::sleep(std::time::Duration::from_millis(2));
            }
            Ok(())
        };
        wait_for_refusal(&mut ui)?;
        pointer(&mut ui, at, PointerKind::Press(PointerButton::Primary))?;
        assert!(held(&ui, "instrument-24"));
        wait_for_refusal(&mut ui)?;
        ui.cancel_input()?;
        assert!(held(&ui, ""));
        pointer(&mut ui, at, PointerKind::Press(PointerButton::Primary))?;
        assert!(held(&ui, "instrument-24"));
        pointer(&mut ui, at, PointerKind::Release(PointerButton::Primary))?;
        assert!(held(&ui, ""));
        Ok(())
    }

    #[test]
    fn global_keyboard_follows_tabs_and_can_leave_the_main_window() -> TestResult {
        use pert_ui::{PresentationAction, PresentationStatus};
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let keys = ui.find_descendant(&root, "piano-keys")?.ok_or("keys")?;
        let tabs = ui.find_descendant(&root, "views")?.ok_or("views")?;
        let initial = ui.bounds(&keys)?.ok_or("keyboard bounds")?;
        let held = |ui: &Runtime| {
            ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("held_key"),Some(pert_ui::InspectValue::Text(note)) if !note.is_empty()))
        };
        pointer(
            &mut ui,
            Point::new(initial.x() + 7., initial.y() + 10.)?,
            PointerKind::Press(PointerButton::Primary),
        )?;
        assert!(held(&ui));
        assert!(ui.inspect().components.iter().any(|c|matches!(c.details.properties.get("held_instrument"),Some(pert_ui::InspectValue::Text(key)) if key=="instrument-23")));
        pointer(
            &mut ui,
            Point::new(60., 60.)?,
            PointerKind::Release(PointerButton::Primary),
        )?;
        assert!(!held(&ui));
        for tab in ["arrangement", "piano-roll", "mixer", "parameters", "patch"] {
            ui.reveal_child(&tabs, tab)?;
            Driver::new(&mut ui).settle()?;
            assert_eq!(ui.bounds(&keys)?, Some(initial));
        }
        let detach = ui
            .find_descendant(&root, "detach-keyboard")?
            .ok_or("detach")?;
        let primary = ui.primary_window();
        Driver::new(&mut ui).click(&detach)?;
        Driver::new(&mut ui).settle()?;
        let mut detached = None;
        for request in ui.take_presentation_requests()? {
            if let PresentationAction::Detach { view, options } = request.action() {
                let prepared = ui.prepare_detach(view, options.clone())?;
                let window = ui.commit_detach(prepared)?;
                request.complete(PresentationStatus::Presented(window.clone()))?;
                detached = Some(window);
            }
        }
        let window = detached.ok_or("no detach request")?;
        ui.select_window(&primary)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.window_of(&keys)?, window);
        assert_eq!(ui.window_of(&tabs)?, primary);
        ui.redock(&window)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.window_of(&keys)?, primary);
        Ok(())
    }

    #[test]
    fn module_drag_survives_detach_and_redock() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let canvas = ui
            .find_descendant(
                &ui.find_descendant(&root, "canvas")?.ok_or("canvas views")?,
                "instrument-23",
            )?
            .ok_or("canvas")?;
        let oscillator = ui.find_descendant(&canvas, "node-42")?.ok_or("node-42")?;
        let before = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let start = Point::new(before.x() + 50.0, before.y() + 20.0)?;
        let end = start.offset(60.0, 35.0)?;
        Driver::new(&mut ui).drag(start, end)?;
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
            ui.find_descendant(&patch, "node-42")?,
            Some(oscillator.clone())
        );
        ui.redock(&window)?;
        Driver::new(&mut ui).settle()?;
        assert_eq!(ui.native_windows().len(), 1);
        assert_eq!(ui.bounds(&oscillator)?, Some(moved));
        Ok(())
    }

    #[test]
    fn interrupted_drag_restores_position_and_only_record_is_disabled() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let oscillator = ui.find_descendant(&root, "node-42")?.ok_or("node-42")?;
        let before = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let start = Point::new(before.x() + 40.0, before.y() + 20.0)?;
        pointer(&mut ui, start, PointerKind::Press(PointerButton::Primary))?;
        pointer(&mut ui, start.offset(70.0, 0.)?, PointerKind::Move)?;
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
        for key in ["play", "stop", "loop-song", "record"] {
            let button = ui.find_descendant(&root, key)?.ok_or("transport button")?;
            assert_eq!(
                Driver::new(&mut ui).semantics(&button)?.disabled,
                key == "record"
            );
        }
        Ok(())
    }

    #[test]
    fn pan_and_zoom_preserve_content_coordinates() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        // Start from the view Home returns to.
        let views = ui.find_descendant(&root, "canvas")?.ok_or("canvas views")?;
        let focus = ui
            .find_descendant(&views, "instrument-23")?
            .ok_or("patch canvas")?;
        ui.focus(&focus)?;
        Driver::new(&mut ui).key(KeyCode::Home)?;
        assert!(ui.validation_report().issues.is_empty());
        let canvas = ui
            .find_descendant(
                &ui.find_descendant(&root, "canvas")?.ok_or("canvas views")?,
                "instrument-23",
            )?
            .ok_or("canvas")?;
        let oscillator = ui.find_descendant(&root, "node-42")?.ok_or("node-42")?;
        let before = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let bounds = ui.bounds(&canvas)?.ok_or("canvas bounds")?;
        let anchor = Point::new(bounds.x() + 10.0, bounds.y() + 10.0)?;
        let pan_end = anchor.offset(30.0, 20.0)?;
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
        let to = from.offset(60.0, 0.)?;
        Driver::new(&mut ui).drag(from, to)?;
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
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let oscillator = ui.find_descendant(&root, "node-42")?.ok_or("node-42")?;
        let filter = ui.find_descendant(&root, "node-43")?.ok_or("filter")?;
        let bounds = ui.bounds(&oscillator)?.ok_or("bounds")?;
        let from = Point::new(bounds.x() + 30.0, bounds.y() + 20.0)?;
        let to = from.offset(150.0, 0.)?;
        Driver::new(&mut ui).drag(from, to)?;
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
        let row = ui
            .find(&modules, &["module-node-43"])?
            .ok_or("filter row")?;
        Driver::new(&mut ui).click(&row)?;
        let oscillator_before = ui.bounds(&oscillator)?.ok_or("centered oscillator")?;
        let filter_before = ui.bounds(&filter)?.ok_or("centered filter")?;
        let scene = ui.paint()?;
        assert!(
            heading(scene.commands(), oscillator_before).ok_or("oscillator heading")?
                < heading(scene.commands(), filter_before).ok_or("filter heading")?
        );
        let overlap = Point::new(filter_before.x() + 30.0, filter_before.y() + 20.0)?;
        let end = overlap.offset(30.0, 20.0)?;
        Driver::new(&mut ui).drag(overlap, end)?;
        assert_eq!(ui.bounds(&oscillator)?, Some(oscillator_before));
        let filter_after = ui.bounds(&filter)?.ok_or("moved filter")?;
        assert!((filter_after.x() - filter_before.x() - 30.0).abs() < 0.01);
        Ok(())
    }

    #[test]
    fn module_content_and_menu_do_not_drag_the_title() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let module = ui.find_descendant(&root, "node-42")?.ok_or("module")?;
        let before = ui.bounds(&module)?.ok_or("bounds")?;
        let from = Point::new(before.x() + 40.0, before.y() + 80.0)?;
        let to = from.offset(50.0, 20.0)?;
        Driver::new(&mut ui).drag(from, to)?;
        assert_eq!(ui.bounds(&module)?, Some(before));
        let menu = ui.find(&module, &["options"])?.ok_or("options")?;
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

    #[test]
    fn a_category_clears_the_module_browser_and_an_instrument_fills_it() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let tree = ui
            .find_descendant(&root, "instrument-tree")?
            .ok_or("tree")?;
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        let shown = |ui: &Runtime| ui.find(&modules, &["module-node-43"]);
        assert!(shown(&ui)?.is_some());
        let category = ui
            .children(&tree)?
            .into_iter()
            .find(|id| ui.key(id).is_ok_and(|key| key.starts_with("category-")))
            .ok_or("category")?;
        Driver::new(&mut ui).click(&category)?;
        assert!(shown(&ui)?.is_none());
        let instrument = ui.find(&tree, &["instrument-23"])?.ok_or("instrument")?;
        Driver::new(&mut ui).click(&instrument)?;
        let filter = shown(&ui)?.ok_or("filter row")?;
        Driver::new(&mut ui).click(&filter)?;
        ui.focus(&modules)?;
        Driver::new(&mut ui).key(KeyCode::ArrowRight)?;
        for branch in ["parameters", "connections", "properties"] {
            assert!(
                ui.find(&modules, &[&format!("module-node-43/{branch}")])?
                    .is_none(),
                "{branch}"
            );
        }
        Ok(())
    }

    /// What the patch canvas reports: cables lit and the selected card.
    fn canvas_trace(ui: &Runtime) -> Result<(String, String), Box<dyn std::error::Error>> {
        let info = ui
            .inspect()
            .components
            .into_iter()
            .find(|c| c.details.properties.contains_key("highlighted_cables"))
            .ok_or("canvas details")?;
        let text = |key: &str| match info.details.properties.get(key) {
            Some(pert_ui::InspectValue::Text(text)) => Ok(text.clone()),
            _ => Err(format!("missing {key}")),
        };
        Ok((text("highlighted_cables")?, text("selected_module")?))
    }

    /// Every socket a type declares is on its card with its short name,
    /// whether or not a cable uses it.
    #[test]
    fn every_declared_socket_is_drawn_with_its_name() -> TestResult {
        use synth_project_v2::authoring::{parameter_fields::ParameterOwner, presentation};
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let snapshot = song.core.snapshot();
        let graph = &snapshot.document().data().instruments[0].patch.graph;
        let mut drawn = 0;
        for node in &graph.nodes {
            let variant = ParameterOwner::Native(&node.definition)
                .variant()
                .map_err(|e| e.to_string())?;
            let card = ui
                .find_descendant(&root, &format!("node-{}", node.id.as_u64()))?
                .ok_or("card")?;
            for port in presentation::ports(&variant) {
                let side = match port.direction {
                    presentation::PortDirection::Input => "in",
                    presentation::PortDirection::Output => "out",
                };
                let key = format!("{side}-{}", port.key);
                assert!(
                    ui.find_descendant(&card, &key)?.is_some(),
                    "{variant} {key}"
                );
                let label = ui
                    .find_descendant(&card, &format!("name-{key}"))?
                    .ok_or("socket label")?;
                let label = ui.find_descendant(&label, "label")?.ok_or("label text")?;
                assert_eq!(
                    Driver::new(&mut ui).semantics(&label)?.name.as_deref(),
                    Some(port.short_name),
                    "{variant} {key}"
                );
                drawn += 1;
            }
        }
        // Oscillator 9, Filter 4, Envelope 3, Amplifier 8 and Output 6.
        assert_eq!(drawn, 30);
        Ok(())
    }

    /// A field an input modulates links to that input's cables. Following a
    /// cable's row leads to the card at its other end.
    #[test]
    fn a_modulated_field_links_to_its_cables_and_a_cable_row_leads_on() -> TestResult {
        let mut ui = crate::test_runtime();
        let root = lab(&mut ui)?;
        let song =
            crate::song::Song::connection_lab().map_err(|e| e as Box<dyn std::error::Error>)?;
        let snapshot = song.core.snapshot();
        let graph = &snapshot.document().data().instruments[0].patch.graph;
        let edge = graph
            .edges
            .iter()
            .find(|e| e.to.port.as_str() == "cv")
            .ok_or("envelope to amplifier cable")?;
        let amplifier = format!("node-{}", edge.to.node.as_u64());
        let envelope = format!("node-{}", edge.from.node.as_u64());
        let card = ui.find_descendant(&root, &amplifier)?.ok_or("amplifier")?;
        let badge = within(&ui, &card, "level", "port-links")?.ok_or("level links")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&badge)?.name.as_deref(),
            Some("1")
        );
        assert!(within(&ui, &card, "pan", "port-links")?.is_none());
        Driver::new(&mut ui).click(&badge)?;
        assert_eq!(canvas_trace(&ui)?, ("1".into(), amplifier.clone()));
        let row = ui
            .find_descendant(&root, &format!("edge-{}", edge.id.as_u64()))?
            .ok_or("cable row")?;
        ui.reveal(&row)?;
        Driver::new(&mut ui).settle()?;
        Driver::new(&mut ui).click(&row)?;
        assert_eq!(canvas_trace(&ui)?, ("1".into(), envelope));
        Ok(())
    }

    /// A cable on a socket its type does not declare keeps a socket of its own.
    #[test]
    fn an_undeclared_socket_name_is_kept_and_drawn() -> TestResult {
        let mut project =
            crate::song::Song::fixture().map_err(|e| e as Box<dyn std::error::Error>)?;
        let edges = project["instruments"][0]["patch"]["graph"]["edges"]
            .as_array_mut()
            .ok_or("edges")?;
        let edge = edges
            .iter_mut()
            .find(|e| e["to"]["port"] == "cv")
            .ok_or("cv cable")?;
        edge["to"]["port"] = "mystery".into();
        // The card's own parts must not collide with any port name.
        let mut heading = edge.clone();
        heading["id"] = "91".into();
        heading["to"]["port"] = "heading".into();
        let mut outlet = edge.clone();
        outlet["id"] = "92".into();
        outlet["from"]["port"] = "heading".into();
        outlet["to"]["port"] = "pan_cv".into();
        let amplifier = format!("node-{}", edge["to"]["node"].as_str().ok_or("node")?);
        let envelope = format!("node-{}", edge["from"]["node"].as_str().ok_or("node")?);
        edges.extend([heading, outlet]);
        project["allocation"]["high_water"] = "100".into();
        let song = crate::song::Song::of(serde_json::from_value(project)?)
            .map_err(|e| e as Box<dyn std::error::Error>)?;
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1800.0, 1100.0, 1.0)?)?;
        let root = mount_workspace(&mut ui, song)?;
        Driver::new(&mut ui).settle()?;
        let card = ui.find_descendant(&root, &amplifier)?.ok_or("amplifier")?;
        assert!(ui.find_descendant(&card, "in-cv")?.is_some());
        assert!(ui.find_descendant(&card, "in-heading")?.is_some());
        assert!(ui.find_descendant(&card, "rail-in")?.is_some());
        let source = ui.find_descendant(&root, &envelope)?.ok_or("envelope")?;
        assert!(ui.find_descendant(&source, "out-heading")?.is_some());
        assert!(ui.find_descendant(&source, "rail-out")?.is_some());
        let label = ui
            .find_descendant(&card, "name-in-mystery")?
            .ok_or("kept socket")?;
        let label = ui.find_descendant(&label, "label")?.ok_or("label text")?;
        assert_eq!(
            Driver::new(&mut ui).semantics(&label)?.name.as_deref(),
            Some("mystery")
        );
        Ok(())
    }

    #[test]
    fn stockholm_mounts_without_validation_issues_and_scales_module_rows_with_density() -> TestResult
    {
        let mut ui = crate::test_runtime();
        ui.set_viewport(Viewport::new(1280.0, 820.0, 1.0)?)?;
        let root = mount(&mut ui)?;
        Driver::new(&mut ui).settle()?;
        assert!(
            ui.validation_report().issues.is_empty(),
            "{:?}",
            ui.validation_report().issues
        );
        let modules = ui.find_descendant(&root, "module-tree")?.ok_or("modules")?;
        for density in [
            pert_ui::Density::Compact,
            pert_ui::Density::Standard,
            pert_ui::Density::Comfortable,
        ] {
            ui.theme().set_density(density)?;
            Driver::new(&mut ui).settle()?;
            assert!(
                ui.validation_report().issues.is_empty(),
                "{density:?}: {:?}",
                ui.validation_report().issues
            );
            let expected = ui
                .theme()
                .metrics(density)?
                .metric(MetricRole::ControlHeight);
            let row = ui
                .children(&modules)?
                .into_iter()
                .next()
                .ok_or("module list row")?;
            let height = ui.bounds(&row)?.ok_or("row bounds")?.height();
            assert!(
                (height - expected).abs() < 0.01,
                "{density:?}: got {height}, expected {expected}"
            );
        }
        Ok(())
    }
}
