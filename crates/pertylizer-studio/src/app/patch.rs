//! Patch-specific tree, canvas and local tool layout.
use super::{SongOwner, context::Instruments, palette, workspace::Navigation};
use crate::views::{outline, patch::PatchCanvas};
use pert_ui::{
    EdgeMode, Icon, ListSelection, RegionLayout, SelectionMode, ToolEdge, ToolWindow,
    ToolWindowLayout, Tree, TreeController, TreeSource, prelude::*,
};
use std::rc::Rc;
pub(super) const PATCH_HELP: [&str; 4] = [
    "Right-click the background to add a module",
    "Drag module titles to move modules",
    "Middle-drag or scroll the wheel to pan",
    "Ctrl/Cmd+wheel to zoom · Home to reset · Esc to cancel",
];

pub(super) struct Patch {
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
    let modules = std::rc::Rc::new(TreeController::new(
        ui,
        selection.clone(),
        TreeSource::new(outline::Outline::default()),
    )?);
    let panels = pert_ui::ToolWindowController::new();
    // The Script the Script editor shows, by instrument and node.
    let editing = ui.signal(None::<palette::Editing>);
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
        let canvas = PatchCanvas::instrument(
            ui,
            selection.clone(),
            owner.clone(),
            instrument,
            &layouts,
            crate::views::patch::Surroundings {
                browser: &modules,
                panels: &panels,
                edit: Some(edit.clone()),
            },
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
                edit,
            },
        );
        inventory.push(outline::BrowserInstrument {
            key: key.clone(),
            name: instrument.name.clone(),
            category: instrument.category,
            modules: tree,
        });
        canvases.push(
            pert_ui::Container::new(Element::new(key.clone(), canvas)).key(format!("slot-{key}")),
        );
    }
    let patch_modules = inventory
        .iter()
        .find(|i| Some(&i.key) == default.as_ref())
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
    instrument_selection.set_active(default.clone())?;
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
    let labels = context.clone();
    let heading = instrument_selection.active().map(move |key| {
        labels
            .resolve(key.as_deref())
            .and_then(|id| labels.name(id))
            .map_or_else(
                || project_title.to_owned(),
                |name| format!("{project_title}  /  {name}"),
            )
    })?;
    let projection = Rc::new(palette::Palette {
        editing,
        feedback: ui.signal(None),
        action_status: ui.signal(String::new()),
        catalogue: palette::catalogue(data.sampling.maps()),
        instruments: editors,
        root: nav.root.clone(),
        active: instrument_selection.active(),
        selection: selection.clone(),
        browser: modules.clone(),
        panels: panels.clone(),
    });
    let status = projection.action_status.clone();
    let palette = (!projection.instruments.is_empty()).then(|| projection.clone().element(ui));
    let script_editor = projection.clone().script_editor();
    let choices = context.clone();
    let canvas = InstrumentViews {
        children: canvases,
        active: instrument_selection.active(),
        selected: default,
    };
    let instrument_tree = Tree::new(&instruments, 26.0)?.on_selection_change(move |_, change| {
        choices.choose(change.active.as_deref())?;
        status.set(String::new())?;
        selection.clear()?;
        let source = inventory
            .iter()
            .find(|item| Some(item.key.as_str()) == change.active.as_deref())
            .map(|item| item.modules.borrow().clone())
            .unwrap_or_else(|| TreeSource::new(outline::Outline::default()));
        browser.set_source(source)
    });
    let canvas = Element::new("canvas", canvas);
    let canvas = if projection.instruments.is_empty() {
        canvas
    } else {
        projection.context_menu(ui, canvas)?
    };
    let editor = ToolWindowLayout::new(canvas)
        .detachable(true)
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
                Tree::new(&modules, MetricRole::ControlHeight)?.key("module-tree"),
            )
            .group(pert_ui::StripeGroup::End)
            .icon(Icon::Folder)
            .extent(Length::new(224.0)?)
            .expanded(true),
        )
        .edge(ToolEdge::Right, EdgeMode::Stripe)
        .window(
            ToolWindow::new("script", "Script", script_editor)
                .edge(ToolEdge::Right)
                .icon(Icon::Edit)
                .extent(Length::new(420.0)?),
        );
    let help = heading.map(|name| format!("{name} · {}", PATCH_HELP.join(" · ")))?;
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
    let show = Button::icon(
        ui.fonts().material_icon("view_sidebar")?,
        "Show both panels",
        move |_| {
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
        },
    )
    .frameless()
    .key("show-both-panels");
    let actions = Row::new(
        std::iter::once(pert_ui::Tooltip::new(show, "Show both panels").key("panel-help"))
            .chain(palette),
    );
    let header = pert_ui::Grid::new(
        [pert_ui::Track::weighted(1.)?, pert_ui::Track::CONTENT],
        [
            Container::new(
                Column::new([summary.key("summary")])
                    .justify(pert_ui::Justify::Center)
                    .align(pert_ui::Align::Stretch)
                    .key("title-row"),
            )
            .padding(5)
            .key("inset"),
            actions.key("patch-actions"),
        ],
    )?;
    let patch = RegionLayout::new()
        .fixed()
        .top(header.key("patch-heading"))
        .center(editor.key("editor"));

    Ok(Patch {
        view: patch.key("patch-view"),
        projection,
        instruments: context,
    })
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
