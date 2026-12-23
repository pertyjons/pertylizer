//! Project IDs own list selection independently of row order or duplicate names.
use super::*;
use crate::components::panels::{self, Browser};
use pert_ui::{
    ChangeOrigin, ListItems, ListSelection, ListSource, RowItem, SelectionMode, Tab, Tabs,
    VirtualList,
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Item {
    Sample(SampleId),
    Map(SampleMapId),
}
impl Item {
    fn key(self) -> String {
        match self {
            Self::Sample(id) => format!("sample-{}", id.as_u64()),
            Self::Map(id) => format!("map-{}", id.as_u64()),
        }
    }
}
struct Rows {
    entries: Vec<(Item, String)>,
    icon: pert_ui::IconGlyph,
}
impl ListItems for Rows {
    fn len(&self) -> usize {
        self.entries.len()
    }
    fn key(&self, index: usize) -> Option<String> {
        Some(self.entries.get(index)?.0.key())
    }
    fn semantic_item(&self, index: usize) -> Option<pert_ui::SemanticItem> {
        Some(
            pert_ui::SemanticItem::new(self.entries.get(index)?.1.clone())
                .action(pert_ui::SemanticAction::Activate),
        )
    }
    fn build(&self, index: usize) -> Option<RowItem> {
        let (_, name) = self.entries.get(index)?;
        Some(
            Label::new(name.clone())
                .leading_icon(self.icon.clone())
                .overflow(pert_ui::TextOverflow::Ellipsis)
                .key("name")
                .into(),
        )
    }
}

pub(super) struct Browsers {
    samples: ListSelection,
    maps: ListSelection,
    panels: pert_ui::ToolWindowController,
}
impl Browsers {
    pub(super) fn new(ui: &Runtime) -> Self {
        Self {
            samples: ListSelection::new(ui, SelectionMode::Single),
            maps: ListSelection::new(ui, SelectionMode::Single),
            panels: pert_ui::ToolWindowController::new(),
        }
    }
}
impl Editor {
    pub(super) fn navigate(
        self: &Rc<Self>,
        cx: &mut EventContext,
        next: Selection,
    ) -> Result<(), RuntimeError> {
        let weak = Rc::downgrade(self);
        cx.defer(move |ui| {
            if let Some(editor) = weak.upgrade()
                && editor.selection.get() != next
            {
                editor.selection.set(next);
                editor.status.set(String::new())?;
                editor.refresh(ui).map_err(app_error)?;
            }
            Ok(())
        })?;
        Ok(())
    }

    fn list(
        self: &Rc<Self>,
        ui: &Runtime,
        rows: Rows,
        selection: &ListSelection,
        current: Option<Item>,
    ) -> Result<VirtualList, RuntimeError> {
        let active = current.map(Item::key);
        if selection.active().get()? != active {
            selection.set_active(active)?;
        }
        let weak = Rc::downgrade(self);
        let items: std::collections::BTreeMap<_, _> = rows
            .entries
            .iter()
            .map(|(item, _)| (item.key(), *item))
            .collect();
        let choose = move |cx: &mut EventContext, key: &str| {
            let (Some(editor), Some(item)) = (weak.upgrade(), items.get(key)) else {
                return Ok(());
            };
            let mut next = editor.selection.get();
            match *item {
                Item::Sample(id) => {
                    if next.sample != Some(id) {
                        let snapshot = editor.owner.borrow().core.snapshot();
                        let maps = snapshot.document().data().sampling.maps();
                        let uses = |m: &&SampleMap| m.zones().iter().any(|z| z.sample() == id);
                        if let Some(map) = maps
                            .iter()
                            .filter(uses)
                            .find(|m| Some(m.id()) == next.map)
                            .or_else(|| maps.iter().find(uses))
                        {
                            next.map = Some(map.id());
                            next.zone = None;
                        }
                    }
                    next.sample = Some(id);
                    next.mapping = false;
                }
                Item::Map(id) => {
                    if next.map != Some(id) {
                        next.zone = None;
                    }
                    next.map = Some(id);
                    next.mapping = true;
                }
            }
            editor.navigate(cx, next)
        };
        let press = choose.clone();
        let activate = choose.clone();
        Ok(VirtualList::new(
            ui.signal(ListSource::new(rows)).read_only(),
            MetricRole::ControlHeight,
        )?
        .report_items(pert_ui::SemanticRole::ListBox)
        .selection(selection.clone())
        .on_row_press(move |cx, key| press(cx, key))
        .on_activate(move |cx, key| activate(cx, key))
        .on_selection_change(move |cx, change| {
            if change.origin == ChangeOrigin::User
                && let Some(key) = change.active.as_deref()
            {
                choose(cx, key)?;
            }
            Ok(())
        }))
    }

    fn tabs(self: &Rc<Self>, state: Selection, plot: Element) -> Element {
        let weak = Rc::downgrade(self);
        let empty = Label::new("").key("inactive");
        let (wave, map, active) = if state.mapping {
            (empty, plot, "map")
        } else {
            (plot, empty, "wave")
        };
        Tabs::new([
            Tab::new("wave", "Waveform", wave)
                .leading_icon(self.nav.icons.waveform_time.clone())
                .fixed(),
            Tab::new("map", "Sample Map Editor", map)
                .leading_icon(self.nav.icons.sample_map.clone())
                .fixed(),
        ])
        .selected(active)
        .on_select(move |cx, change| {
            if change.origin == ChangeOrigin::User
                && let Some(editor) = weak.upgrade()
                && let Some(key) = change.selected.as_deref()
            {
                editor.navigate(
                    cx,
                    Selection {
                        mapping: key == "map",
                        ..editor.selection.get()
                    },
                )?;
            }
            Ok(())
        })
        .key(format!("sample-tabs-{active}"))
    }

    pub(super) fn layout(
        self: &Rc<Self>,
        ui: &Runtime,
        data: &SamplingData,
        plot: Element,
        properties: Vec<Element>,
    ) -> Result<Element, Error> {
        let state = self.selection.get();
        let icons = &self.nav.icons;
        let samples = self.list(
            ui,
            Rows {
                entries: data
                    .samples()
                    .iter()
                    .map(|s| (Item::Sample(s.id()), s.name().to_owned()))
                    .collect(),
                icon: icons.sampler.clone(),
            },
            &self.browsers.samples,
            state.sample.map(Item::Sample),
        )?;
        let maps = self.list(
            ui,
            Rows {
                entries: data
                    .maps()
                    .iter()
                    .map(|m| (Item::Map(m.id()), m.name().to_owned()))
                    .collect(),
                icon: icons.sample_map.clone(),
            },
            &self.browsers.maps,
            state.map.map(Item::Map),
        )?;
        let controller = self.browsers.panels.clone();
        let add = panels::header_action("import", Icon::Add, "Import sample", move |_| {
            controller.expand("sample-import").map(|_| ())
        });
        let panel = |key: &str, items| {
            ScrollArea::new(
                Container::new(Column::new(items).gap(6).align(Align::Stretch).key("rows"))
                    .padding(6)
                    .key("inset"),
            )
            .key(key.to_owned())
        };
        Ok(
            panels::editor(self.tabs(state, plot), &self.browsers.panels)
                .detachable(true)
                .window(
                    Browser::Graph
                        .window(
                            "sample-library",
                            "Samples",
                            samples.key("sample-list"),
                            icons.sampler.clone(),
                        )
                        .actions(add)
                        .expanded(true),
                )
                .window(
                    Browser::Graph
                        .window(
                            "sample-maps",
                            "Sample Maps",
                            maps.key("map-list"),
                            icons.sample_map.clone(),
                        )
                        .group(pert_ui::StripeGroup::End)
                        .expanded(true),
                )
                .window(
                    ToolWindow::new("sample-inspector", "Inspector", panel("fields", properties))
                        .edge(ToolEdge::Right)
                        .icon(icons.inspector.clone())
                        .extent(280.into())
                        .expanded(true),
                )
                .window(
                    ToolWindow::new(
                        "sample-import",
                        "Import",
                        panel("import-controls", self.import_controls(ui)),
                    )
                    .edge(ToolEdge::Right)
                    .icon(icons.sample_import.clone())
                    .extent(280.into())
                    .expanded(data.samples().is_empty()),
                )
                .key("sample-panels"),
        )
    }
}
