//! Patch-specific tree, canvas and local tool layout.
use super::{SongOwner, context::Instruments, palette, workspace::Navigation};
use crate::components::panels::{Browser, editor};
use crate::views::{outline, patch};
use pert_ui::{
    ListSelection, RegionLayout, SelectionMode, ToolEdge, ToolWindow, Tree, TreeController,
    TreeSource, prelude::*,
};
use std::rc::Rc;
pub(super) const PATCH_HELP: [&str; 4] = [
    "Right-click the background and choose New to add a module",
    "Drag module titles to move modules",
    "Middle-drag or scroll the wheel to pan",
    "Ctrl/Cmd+wheel to zoom · Home to reset · Esc to cancel",
];

pub(super) struct Patch {
    pub(super) revision: Signal<synth_project_v2::authoring::revision::RevisionOrdinal>,
    pub(super) view: Element,
    pub(super) projection: Rc<palette::Palette>,
    pub(super) instruments: Instruments,
}

pub(super) fn build(
    ui: &mut Runtime,
    owner: &SongOwner,
    nav: &Navigation,
) -> Result<Patch, RuntimeError> {
    let song = owner.borrow();
    let snapshot = song.core.snapshot();
    let data = snapshot.document().data();
    let selection = ListSelection::new(ui, SelectionMode::Single);
    let instrument_selection = ListSelection::new(ui, SelectionMode::Single);
    let panels = pert_ui::ToolWindowController::new();
    let navigation = outline::ModuleNavigation {
        icons: nav.icons.clone(),
        selection: selection.clone(),
        locate: ui.signal(None),
        trace: ui.signal(None),
        panels: panels.clone(),
    };
    // The Script the Script editor shows, by instrument and node.
    let editing = ui.signal(None::<palette::Editing>);
    let action_status = ui.signal(String::new());
    let mut inventory = Vec::new();
    let mut canvases = Vec::new();
    let mut editors = std::collections::BTreeMap::new();

    let project_title = if song.case.is_some() {
        "Connection lab".to_owned()
    } else {
        data.metadata.name.clone()
    };
    let default = data
        .instruments
        .iter()
        .find(|i| i.name == "Carpenter Pulse Bass")
        .or_else(|| data.instruments.first())
        .map(|i| i.id);
    let context = Instruments::new(
        ui,
        data.instruments
            .iter()
            .map(|i| (i.id, i.name.clone()))
            .collect(),
        default,
    );
    let default = default.map(Instruments::key);
    for instrument in &data.instruments {
        let key = Instruments::key(instrument.id);
        let layouts = crate::views::patch::saved_positions(data, instrument);
        let edit: crate::views::module::EditScript = {
            let (editing, panels, key) = (editing.clone(), panels.clone(), key.clone());
            std::rc::Rc::new(move |node| {
                // The Script already shown keeps its draft.
                let current = editing.get()?;
                if current
                    .as_ref()
                    .is_none_or(|shown| shown.instrument != key || shown.node != node)
                {
                    editing.set(Some(palette::Editing {
                        instrument: key.clone(),
                        node,
                        generation: current.map_or(0, |shown| shown.generation + 1),
                    }))?;
                }
                panels.expand("script").map(|_| ())
            })
        };
        let mut canvas = patch::instrument(
            ui,
            owner.clone(),
            instrument,
            &layouts,
            crate::views::patch::Surroundings {
                navigation: &navigation,
                edit: Some(edit.clone()),
                origin: crate::views::graph::Origin::of(&layouts),
            },
        )
        .map_err(pert_ui::ApplicationError::from)?;
        let actions = ui.signal(None);
        canvas.patch_tools(actions.clone());
        let modules = Rc::new(std::cell::RefCell::new(canvas.modules()));
        editors.insert(
            key.clone(),
            palette::InstrumentEditor {
                song: owner.clone(),
                id: instrument.id,
                settings: super::inspector::instrument::Settings::new(
                    ui,
                    owner,
                    &action_status,
                    instrument,
                )
                .map_err(pert_ui::ApplicationError::from)?,
                modules: modules.clone(),
                memory: canvas.session(),
                actions,
                edit,
            },
        );
        inventory.push(outline::BrowserInstrument {
            key: key.clone(),
            name: instrument.name.clone(),
            category: instrument.category,
            modules,
        });
        canvases.push(
            pert_ui::Container::new(Element::new(key.clone(), canvas)).key(format!("slot-{key}")),
        );
    }
    let patch_modules = inventory
        .iter()
        .find(|i| Some(&i.key) == default.as_ref())
        .map(|item| pert_ui::ListSource::new(item.modules.borrow().clone()))
        .unwrap_or_else(|| pert_ui::ListSource::new(outline::Modules::default()));
    let instrument_tree = outline::instruments(&nav.icons, &inventory);
    let groups = pert_ui::TreeItems::roots(&instrument_tree);
    let instruments = TreeController::new(
        ui,
        instrument_selection.clone(),
        TreeSource::new(instrument_tree.clone()),
    )?;
    for group in groups {
        instruments.set_expanded(&group, true)?;
    }
    instrument_selection.set_active(default.clone())?;
    let modules = ui.signal(patch_modules);
    let browser = modules.clone();
    let labels = context.clone();
    let fallback = if inventory.is_empty() {
        "No instruments"
    } else {
        "Select an instrument"
    };
    let heading = ReadSignal::combine(
        (&instrument_selection.active(), &context.names()),
        move |(key, names)| {
            labels
                .resolve(key.as_deref())
                .and_then(|id| names.get(&id))
                .map_or(fallback, String::as_str)
                .to_owned()
        },
    )?;
    let inventory = Rc::new(std::cell::RefCell::new(inventory));
    let projection = Rc::new(palette::Palette {
        icons: nav.icons.clone(),
        navigation: navigation.clone(),
        editing,
        feedback: ui.signal(None),
        action_status,
        roster: palette::Roster {
            context: context.clone(),
            tree: instruments.clone(),
            items: inventory.clone(),
            shown: std::cell::RefCell::new(instrument_tree),
        },
        catalogue: palette::catalogue(data.sampling.maps()),
        instruments: editors,
        root: nav.root.clone(),
        active: instrument_selection.active(),
        selection: selection.clone(),
        browser: modules.clone(),
        panels: panels.clone(),
    });
    let status = projection.action_status.clone();
    let palette = (!projection.instruments.is_empty())
        .then(|| projection.clone().element(ui))
        .transpose()?;
    let script_editor = projection.clone().script_editor();
    let choices = context.clone();
    let revision = ui.signal(snapshot.revision().ordinal());
    let (inspector, follow) =
        super::inspector::panel(ui, &projection, &context, revision.read_only())?;
    if !projection.instruments.is_empty() {
        canvases.push(patch_toolbar(&projection));
    }
    let canvas = InstrumentViews {
        follow,
        children: canvases,
        active: instrument_selection.active(),
        selected: default,
    };
    let module_list = navigation.browser(modules.read_only())?;
    let requests = projection.navigation.clone();
    let instrument_tree = Tree::new(&instruments, MetricRole::ControlHeight)?.on_selection_change(
        move |_, change| {
            choices.choose(change.active.as_deref())?;
            status.set(String::new())?;
            selection.clear()?;
            requests.trace.set(None)?;
            requests.locate.set(None)?;
            let source = inventory
                .borrow()
                .iter()
                .find(|item| Some(item.key.as_str()) == change.active.as_deref())
                .map(|item| pert_ui::ListSource::new(item.modules.borrow().clone()))
                .unwrap_or_else(|| pert_ui::ListSource::new(outline::Modules::default()));
            browser.set(source)
        },
    );
    let canvas = Element::new("canvas", canvas);
    let canvas = if projection.instruments.is_empty() {
        canvas
    } else {
        projection.context_menu(ui, canvas)?
    };
    let editor = editor(canvas, &panels)
        .detachable(true)
        .window(
            Browser::Graph
                .window(
                    "instruments",
                    "Instruments",
                    instrument_tree.key("instrument-tree"),
                    nav.icons.piano.clone(),
                )
                .expanded(true),
        )
        .window(
            Browser::Graph
                .window(
                    "modules",
                    "Modules",
                    module_list.key("module-tree"),
                    nav.icons.synth_module.clone(),
                )
                .group(pert_ui::StripeGroup::End)
                .expanded(true),
        )
        .window(inspector)
        .window(
            ToolWindow::new("script", "Script", script_editor)
                .edge(ToolEdge::Right)
                .icon(nav.icons.module("script"))
                .extent(Length::new(420.0)?),
        );
    let help = heading
        .map(move |name| format!("{project_title}  /  {name} · {}", PATCH_HELP.join(" · ")))?;
    let share = pert_ui::Track::weighted(1.)?;
    let summary = pert_ui::Dynamic::new(projection.action_status.read_only(), move |_, message| {
        let title = pert_ui::Tooltip::new(
            Label::new(heading.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("instrument"),
            help.clone(),
        )
        .key("patch-help");
        if message.is_empty() {
            return title;
        }
        let status = pert_ui::Tooltip::new(
            Label::new(message.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("cable-status"),
            message.clone(),
        )
        .key("cable-help");
        match pert_ui::Grid::new([share, share], [title, status]) {
            Ok(grid) => grid.key("feedback"),
            Err(error) => Label::new(error.to_string()).key("layout-error"),
        }
    });
    let panel_label = "Hide or restore Instruments and Modules";
    let toggle = Button::icon(nav.icons.sidebar_left.clone(), panel_label, move |_| {
        let pair = [
            ("instruments", pert_ui::StripeGroup::Start),
            ("modules", pert_ui::StripeGroup::End),
        ];
        // Preserve the recovery path for moved, floating and detached panels.
        let mut hide = true;
        for (key, group) in pair {
            let (edge, current, _) = panels.placement(key)?;
            hide &= (edge, current) == (ToolEdge::Left, group)
                && panels.mode(key)? == pert_ui::ToolWindowMode::Docked
                && !panels.is_overlay(key)?
                && panels.is_expanded(key)?;
        }
        for (key, group) in pair {
            if hide {
                panels.collapse(key)?;
                continue;
            }
            panels.move_to(key, ToolEdge::Left, group)?;
            panels.set_mode(key, pert_ui::ToolWindowMode::Docked)?;
            panels.set_overlay(key, false)?;
            panels.expand(key)?;
        }
        Ok(())
    })
    .frameless()
    .key("toggle-patch-panels");
    let header = pert_ui::Grid::new(
        [pert_ui::Track::CONTENT, share, pert_ui::Track::CONTENT],
        [
            pert_ui::Tooltip::new(toggle, panel_label).key("panel-help"),
            Container::new(
                Column::new([summary.key("summary")])
                    .justify(pert_ui::Justify::Center)
                    .align(pert_ui::Align::Stretch)
                    .key("title-row"),
            )
            .padding(5)
            .key("inset"),
            Row::new(palette).key("patch-actions"),
        ],
    )?;
    let patch = RegionLayout::new()
        .fixed()
        .top(header.key("patch-heading"))
        .center(editor.key("editor"));

    Ok(Patch {
        revision,
        view: patch.key("patch-view"),
        projection,
        instruments: context,
    })
}
struct InstrumentViews {
    follow: super::inspector::Follow,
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
        self.follow.update(cx)
    }
    fn deliver_notifications(
        &mut self,
        _: &mut pert_ui::component::EventContext,
    ) -> Result<(), RuntimeError> {
        self.follow.open()
    }
    fn stacks_children(&self) -> bool {
        true
    }
    fn child_stacking_priority(&self, key: &str) -> i32 {
        i32::from(key == "patch-tools")
    }
    fn child_visible(&self, key: &str) -> bool {
        if key == "patch-tools" {
            return self
                .selected
                .as_ref()
                .is_some_and(|key| key.starts_with("instrument-"));
        }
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
            let rect = if cx.measurement().key(i)? == "patch-tools" {
                let tools = cx.measure(i, pert_ui::component::Constraints::default())?;
                pert_ui::Rect::new(
                    (size.width() - tools.width() - 8.).max(0.),
                    8.,
                    tools.width(),
                    tools.height(),
                )?
            } else {
                pert_ui::Rect::from_size(size)
            };
            cx.place(i, rect)?;
        }
        Ok(())
    }
}

fn patch_toolbar(palette: &Rc<palette::Palette>) -> Element {
    use crate::views::graph::PatchAction;
    use pert_ui::{ColorRole, Tooltip};
    let zoom = |action: PatchAction| {
        let palette = palette.clone();
        move |_: &mut pert_ui::EventContext| {
            if let Some(key) = palette.active.get()?
                && let Some(editor) = palette.instruments.get(&key)
            {
                editor.actions.set(Some(action.clone()))?;
            }
            Ok(())
        }
    };
    let icons = &palette.icons;
    let arrange = palette.clone();
    let controls = Row::new([
        Tooltip::new(
            Button::icon(
                icons.zoom_out.clone(),
                "Zoom out",
                zoom(PatchAction::ZoomOut),
            )
            .frameless()
            .key("patch-zoom-out"),
            "Zoom out",
        )
        .key("out-help"),
        Tooltip::new(
            Button::icon(icons.zoom_in.clone(), "Zoom in", zoom(PatchAction::ZoomIn))
                .frameless()
                .key("patch-zoom-in"),
            "Zoom in",
        )
        .key("in-help"),
        Tooltip::new(
            Button::icon(
                icons.zoom_actual_size.clone(),
                "Reset patch zoom (1:1)",
                zoom(PatchAction::ActualSize),
            )
            .frameless()
            .key("patch-zoom-reset"),
            "Reset patch zoom to 100%",
        )
        .key("reset-help"),
        Tooltip::new(
            Button::icon(icons.auto_arrange.clone(), "Auto arrange", move |_| {
                if let Some(key) = arrange.active.get()?
                    && let Some(editor) = arrange.instruments.get(&key)
                {
                    let result = arrange.arrange(editor);
                    arrange.action_status.set(match result {
                        Ok(()) => String::new(),
                        Err(error) => format!("Could not arrange modules. {error}"),
                    })?;
                }
                Ok(())
            })
            .frameless()
            .key("patch-auto-arrange"),
            "Auto arrange modules",
        )
        .key("arrange-help"),
    ])
    .gap(0)
    .key("controls");
    pert_ui::Container::new(controls)
        .background_role(ColorRole::SurfaceContainer)
        .border_role(ColorRole::Outline)
        .key("patch-tools")
}
