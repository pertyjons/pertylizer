//! Document-local inspection. A pin keeps an identity, never a copy of its values.
use super::{context::Instruments, palette::Palette};
use crate::{document::Error, views::patch::PatchNames};
use pert_ui::{
    Icon, Menu, MenuItem, Property, PropertyGrid, RegionLayout, Tab, Tabs, ToolEdge, ToolWindow,
    ToolWindowController, component::UpdateContext, prelude::*,
};
use std::rc::Rc;
use synth_project_v2::{
    authoring::{
        operations::{GraphTarget, NodeTarget, ProjectOperation},
        parameter_fields::ParameterOwner,
        presentation,
        revision::RevisionOrdinal,
    },
    identity::{InstrumentId, NodeId},
};

mod bindings;
pub(super) mod instrument;
mod key_range;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Target {
    Instrument(InstrumentId),
    Module(InstrumentId, NodeId),
}

impl Target {
    fn instrument(self) -> InstrumentId {
        match self {
            Self::Instrument(id) | Self::Module(id, _) => id,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Mode<T> {
    Follow,
    AutoOpen,
    Pinned(T),
}

pub(super) fn mode_menu<T: Clone + Eq + 'static>(
    ui: &Runtime,
    mode: &Signal<Mode<T>>,
    shown: ReadSignal<Option<T>>,
) -> Result<Element, RuntimeError> {
    let follow = ui.fonts().material_icon("my_location")?;
    let automatic = ui.fonts().material_icon("open_in_full")?;
    let pin = ui.fonts().material_icon("push_pin")?;
    let enabled = shown.map(Option::is_some)?;
    let pinned = mode.map(|value| matches!(value, Mode::Pinned(_)))?;
    let state = mode.clone();
    Ok(Dynamic::new(mode.read_only(), move |cx, value| {
        let (icon, help) = match value {
            Mode::Follow => (
                follow.clone(),
                "Follow selection while open. Click to change inspector mode.",
            ),
            Mode::AutoOpen => (
                automatic.clone(),
                "Open automatically on selection. Click to change inspector mode.",
            ),
            Mode::Pinned(_) => (
                pin.clone(),
                "Pinned to this selection. Click to change inspector mode.",
            ),
        };
        let current = shown.clone();
        let lock = state.clone();
        let items = vec![
            MenuItem::radio("follow", state.clone(), Mode::Follow, "Follow selection")
                .leading_icon(follow.clone()),
            MenuItem::radio(
                "auto",
                state.clone(),
                Mode::AutoOpen,
                "Auto-open on selection",
            )
            .leading_icon(automatic.clone()),
            MenuItem::new("pin", "Pin this selection", move |_| {
                if let Some(target) = current.get()? {
                    lock.set(Mode::Pinned(target))?;
                }
                Ok(())
            })
            .leading_icon(pin.clone())
            .enabled(enabled.clone())
            .selected_signal(pinned.clone()),
        ];
        match Menu::icon(cx, icon, help, items) {
            Ok(menu) => Tooltip::new(menu.key("inspector-mode"), help).key("mode-help"),
            Err(error) => Label::new(error.to_string()).key("mode-error"),
        }
    })
    .key("inspector-actions"))
}

/// Observe selection on the editor, since a collapsed tool cannot wake itself.
pub(super) struct Follow {
    active: ReadSignal<Option<Target>>,
    mode: Signal<Mode<Target>>,
    previous: Option<Target>,
    panels: ToolWindowController,
}

impl Follow {
    pub(super) fn update(&mut self, cx: &mut UpdateContext) -> Result<(), RuntimeError> {
        let active = cx.read(&self.active)?;
        if active != self.previous {
            // Leaving a module for its instrument is not a new selection.
            let chosen = match active {
                Some(Target::Module(..)) => true,
                Some(Target::Instrument(id)) => self.previous.map(Target::instrument) != Some(id),
                None => false,
            };
            self.previous = active;
            if chosen {
                cx.notifier().request();
            }
        }
        Ok(())
    }

    pub(super) fn open(&self) -> Result<(), RuntimeError> {
        if self.previous.is_some() && self.mode.get()? == Mode::AutoOpen {
            self.panels.expand("inspector")?;
        }
        Ok(())
    }
}

pub(super) fn panel(
    ui: &Runtime,
    palette: &Rc<Palette>,
    instruments: &Instruments,
    revision: ReadSignal<RevisionOrdinal>,
) -> Result<(ToolWindow, Follow), RuntimeError> {
    let names = instruments.clone();
    let active = ReadSignal::combine(
        (&palette.active, &palette.selection.active()),
        move |(key, row)| {
            let instrument = names.resolve(key.as_deref())?;
            let node = row
                .as_deref()
                .and_then(|row| row.strip_prefix("module-node-"))
                .and_then(|node| node.parse().ok());
            Some(match node {
                Some(node) => Target::Module(instrument, node),
                None => Target::Instrument(instrument),
            })
        },
    )?;
    let mode = ui.signal(Mode::Follow);
    let shown = ReadSignal::combine(
        (&active, &mode.read_only()),
        |(selection, mode)| match mode {
            Mode::Pinned(target) => Some(*target),
            Mode::Follow | Mode::AutoOpen => *selection,
        },
    )?;
    let actions = mode_menu(ui, &mode, shown.clone())?;
    let visible = palette.panels.expanded_binding(ui, "inspector")?;
    let source = ReadSignal::combine((&shown, &revision, &visible), |(target, revision, open)| {
        if *open {
            target.map(|t| (t, *revision))
        } else {
            None
        }
    })?;
    let source = ReadSignal::combine(
        (&source, &palette.navigation.trace.read_only()),
        |(state, trace)| {
            state.map(|(target, revision)| {
                let routing = match target {
                    Target::Module(_, id) => trace.as_ref().is_some_and(|(node, _)| *node == id),
                    Target::Instrument(_) => false,
                };
                (target, revision, routing)
            })
        },
    )?;
    let weak = Rc::downgrade(palette);
    let body = Dynamic::new(source, move |cx, state| {
        let Some((target, _, routing)) = state else {
            return Label::new("Select an instrument or a module.").key("inspect-empty");
        };
        let Some(palette) = weak.upgrade() else {
            return Label::new("Document closed").key("inspect-closed");
        };
        match target {
            Target::Instrument(id) => instrument(cx, &palette, *id),
            Target::Module(instrument, node) => module(cx, &palette, *instrument, *node, *routing),
        }
        .unwrap_or_else(|error| Label::new(error.to_string()).key("inspect-error"))
    });
    let window = ToolWindow::new("inspector", "Inspector", body.key("inspector-body"))
        .actions(actions)
        .edge(ToolEdge::Right)
        .icon(Icon::Info)
        .extent(Length::new(348.)?);
    Ok((
        window,
        Follow {
            active,
            mode,
            previous: None,
            panels: palette.panels.clone(),
        },
    ))
}

pub(super) fn page(key: &str, title: &str, items: Vec<Element>) -> Tab {
    let content = Column::new(items).gap(6).align(Align::Stretch).key("rows");
    Tab::new(
        key,
        title,
        ScrollArea::new(Container::new(content).padding(6).key("inset")).key("scroll"),
    )
    .fixed()
}

/// One object's pages under its full name.
pub(super) fn titled(title: String, pages: Element, key: String) -> Element {
    RegionLayout::new()
        .fixed()
        .top(
            Tooltip::new(
                Label::new(title.clone())
                    .overflow(pert_ui::TextOverflow::Ellipsis)
                    .key("inspect-title"),
                title,
            )
            .key("inspect-caption"),
        )
        .center(pages)
        .key(key)
}

fn instrument(
    ui: &impl pert_ui::StateOwner,
    palette: &Palette,
    id: InstrumentId,
) -> Result<Element, Error> {
    let editor = palette
        .instruments
        .get(&Instruments::key(id))
        .ok_or("Instrument unavailable")?;
    let snapshot = editor.song.borrow().core.snapshot();
    editor.settings.element(ui, snapshot.document().data(), id)
}

/// The module's own description, saved when the field loses focus.
fn description(
    ui: &impl pert_ui::StateOwner,
    palette: &Palette,
    owner: &super::SongOwner,
    graph: synth_project_v2::identity::GraphId,
    node: NodeId,
    held: &str,
) -> Property {
    let text = ui.signal(held.to_owned());
    let (owner, status) = (owner.clone(), palette.action_status.clone());
    let (field, held) = (text.clone(), held.to_owned());
    let editor = pert_ui::TextArea::new(text)
        .style(pert_ui::TextStyle::Body)
        .normalize(Ok)
        .on_save(move |_, value| {
            let saved = owner
                .borrow_mut()
                .apply(ProjectOperation::SetNodeDescription {
                    graph: GraphTarget::Existing(graph),
                    node: NodeTarget::Existing(node),
                    description: value.to_owned(),
                });
            match saved {
                Ok(()) => status.set(String::new()),
                Err(error) => {
                    status.set(error.to_string())?;
                    field.set(held.clone())
                }
            }
        });
    Property::new("description", "Description", editor.key("value"))
}

fn module(
    ui: &impl pert_ui::StateOwner,
    palette: &Palette,
    instrument: InstrumentId,
    id: NodeId,
    show_routing: bool,
) -> Result<Element, Error> {
    let editor = palette
        .instruments
        .get(&Instruments::key(instrument))
        .ok_or("Instrument unavailable")?;
    let snapshot = editor.song.borrow().core.snapshot();
    let data = snapshot.document().data();
    let instance = data
        .instruments
        .iter()
        .find(|i| i.id == instrument)
        .ok_or("Instrument removed")?;
    let voice = &instance.patch.graph;
    let inserts = &instance.channel.inserts;
    let (graph, node) = [voice, inserts]
        .into_iter()
        .find_map(|graph| {
            graph
                .nodes
                .iter()
                .find(|node| node.id == id)
                .map(|node| (graph, node))
        })
        .ok_or("Module removed. Choose Follow selection in the inspector menu.")?;
    let ordered = instance
        .channel
        .insert_order
        .iter()
        .filter_map(|key| inserts.nodes.iter().find(|n| n.id == *key));
    let names = PatchNames::new(voice.nodes.iter().chain(ordered))?;
    let variant = ParameterOwner::Native(&node.definition).variant()?;
    let key = format!("module-node-{}", id.as_u64());
    let outline = editor.modules.borrow();
    let mut fields = outline.controls(&format!("{key}/parameters"), "inspect-fields");
    if fields.is_empty() {
        fields.push(Label::new("No parameter controls.").key("no-fields"));
    }
    let mut routing = outline.controls(&format!("{key}/connections"), "inspect-sockets");
    let mut cables = Vec::new();
    let instrument_key = Instruments::key(instrument);
    let can_navigate = palette
        .active
        .map(move |key| key.as_ref() == Some(&instrument_key))?;
    for edge in graph
        .edges
        .iter()
        .filter(|e| e.from.node == id || e.to.node == id)
    {
        let far = if edge.from.node == id {
            edge.to.node
        } else {
            edge.from.node
        };
        let nav = palette.navigation.clone();
        let edge_id = edge.id;
        let fixture = editor.song.borrow().case.as_ref().is_some_and(|case| {
            case.cable.graph == graph.id && case.cable.from == edge.from && case.cable.to == edge.to
        });
        let status = if fixture {
            "Reference fixture rendered this route. Current patch execution is unverified."
        } else {
            "Execution support unverified for this patch"
        };
        let link = pert_ui::Link::new(names.connection(&edge.from, &edge.to)?, move |_| {
            nav.follow_cable(far, edge_id)
        })
        .enabled(can_navigate.clone())
        .key(format!("edge-{}", edge_id.as_u64()));
        cables.push(Tooltip::new(link, status).key(format!("route-{}", edge_id.as_u64())));
    }
    if !cables.is_empty() {
        routing.push(
            Collapsible::new(
                "Cables",
                Column::new(cables)
                    .gap(6)
                    .align(Align::Stretch)
                    .key("links"),
            )
            .expanded(true)
            .key("cables"),
        );
    }
    let mut ports = Vec::new();
    for port in presentation::ports(&variant) {
        let detail = format!(
            "{} · {} · {}\n{}",
            port.direction.id(),
            port.key,
            port.signal.id(),
            port.description
        );
        ports.push(
            Collapsible::new(port.name, Label::new(detail).key("port-detail"))
                .expanded(false)
                .key(format!("{}-{}", port.direction.id(), port.key)),
        );
    }
    if !ports.is_empty() {
        routing.push(
            Collapsible::new(
                "Port details",
                Column::new(ports).align(Align::Stretch).key("ports"),
            )
            .expanded(false)
            .key("port-details"),
        );
    }
    if routing.is_empty() {
        routing.push(Label::new("No patch sockets or cables.").key("no-ports"));
    }
    let property = |key: &str, label: &str, text: String| {
        Property::new(key, label.to_owned(), Label::new(text).key("value"))
    };
    let mut identity = vec![property(
        "instrument-name",
        "Instrument",
        instance.name.clone(),
    )];
    if let Some(info) = presentation::module(&variant) {
        identity.push(property("type-name", "Module", info.name.to_owned()).help(info.description));
        identity.push(property(
            "category",
            "Category",
            info.category.name().to_owned(),
        ));
        if !info.tags.is_empty() {
            identity.push(property("tags", "Tags", info.tags.join(" · ")));
        }
    }
    let mut technical = vec![
        property("variant", "Type", variant),
        property(
            "instrument-id",
            "Instrument ID",
            instrument.as_u64().to_string(),
        ),
        property("patch", "Patch ID", instance.patch.id.as_u64().to_string()),
        property("graph", "Graph ID", graph.id.as_u64().to_string()),
        property("node", "Node ID", id.as_u64().to_string()),
    ];
    if let Some(position) = instance
        .channel
        .insert_order
        .iter()
        .position(|node| *node == id)
    {
        identity.push(property(
            "order",
            "Insert position",
            (position + 1).to_string(),
        ));
    }
    let layouts = crate::views::patch::saved_positions(data, instance);
    if let Some(saved) = layouts.iter().find(|layout| layout.node == id) {
        technical.push(property(
            "position",
            "Saved X, Y",
            format!(
                "{}, {}",
                saved.position.x.as_f32(),
                saved.position.y.as_f32()
            ),
        ));
    }
    let mut metadata = vec![
        PropertyGrid::new([description(
            ui,
            palette,
            &editor.song,
            graph.id,
            id,
            &node.description,
        )])
        .key("module-notes"),
        PropertyGrid::new(identity).key("identity"),
        Collapsible::new(
            "Project details",
            PropertyGrid::new(technical).key("identifiers"),
        )
        .expanded(false)
        .key("project-details"),
    ];
    let native = serde_json::to_string_pretty(node)?;
    metadata.push(
        Collapsible::new("Native node", Label::new(native).key("native-json"))
            .expanded(false)
            .key("native"),
    );
    let mut details = crate::views::module::field_details(node);
    if details.is_empty() {
        details.push(Label::new("No field metadata.").key("no-details"));
    }
    let tabs = Tabs::new([
        page("values", "Parameters", fields),
        page("routing", "Routing", routing),
        page("metadata", "Metadata", metadata),
        page("details", "Fields", details),
    ])
    .selected(if show_routing { "routing" } else { "values" });
    let title = format!(
        "{} · {} · Node {}",
        names.module(id)?,
        instance.name,
        id.as_u64()
    );
    Ok(titled(
        title,
        tabs.key("inspect-tabs"),
        format!("inspect-{key}-{show_routing}"),
    ))
}
