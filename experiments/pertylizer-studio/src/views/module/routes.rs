//! A Mod Matrix's routes: what each slot may read and modulate within its
//! graph, and the list of routes its card shows.
//!
//! Sources and destinations are the slot fields' own choices, so a card's
//! list and its tree rows edit one value. A route's identity is its slot: the
//! list shows the slots that hold a route and the first that does not.
use super::{
    binding::{self, Control, FieldSync, Live},
    build::Part,
    editor::Commit,
    field::{self, Field, Kind},
};
use crate::{document::Error, views::patch::PatchNames};
use pert_ui::{
    Button, ColorRole, Container, Dynamic, Group, Icon, Label, Menu, MenuItem, ReadSignal, Runtime,
    TextStyle, Tooltip, View, prelude::*,
};
use serde_json::Value;
use std::{collections::HashMap, rc::Rc};
use synth_core::params::MacroSource;
use synth_project_v2::{
    authoring::{
        parameter_domains::{self, ChoiceOption},
        parameter_fields::ParameterOwner,
        presentation,
    },
    graph::{GraphDefinition, NodeDefinition},
    identity::NodeId,
    mod_matrix::{ModMatrixDefinition, ModMatrixPosition, ModulationParameter, ModulationSource},
    parameter_reference::ParameterSelector,
    values::{ParameterKey, PortKey},
};

/// The graph a matrix routes within, and the names its cards carry.
pub(crate) struct Scope<'a> {
    pub graph: &'a GraphDefinition,
    pub names: &'a PatchNames,
    /// Shows a slot's route on the canvas.
    pub show: Option<ShowRoute>,
}

/// Shows a route, by slot, on the canvas: selects its matrix and outlines the
/// cards it joins.
pub(crate) type ShowRoute = Rc<dyn Fn(ModMatrixPosition) -> Result<(), pert_ui::RuntimeError>>;

/// The slot and the role of a matrix field, `slots/3/source`.
fn slot_field(key: &str) -> Option<(usize, &str)> {
    let mut parts = key.strip_prefix("slots/")?.splitn(2, '/');
    let slot = parts.next()?.parse().ok()?;
    Some((slot, parts.next()?))
}

/// Whether a field is drawn by the route list instead of a card cell.
pub(super) fn hides(key: &str) -> bool {
    key == "grid_size" || slot_field(key).is_some()
}

const NONE_HELP: &str = "No route: the slot has no effect.";

fn macro_text(source: MacroSource) -> (&'static str, &'static str) {
    match source {
        MacroSource::Velocity => ("Velocity", "Velocity of the note that started the voice."),
        MacroSource::NoteNumber => ("Note number", "Pitch of the note that started the voice."),
        MacroSource::Aftertouch => ("Aftertouch", "Channel pressure."),
        MacroSource::ModWheel => ("Mod wheel", "Modulation wheel position."),
        MacroSource::PitchBend => ("Pitch bend", "Pitch bend wheel position."),
        MacroSource::PolyAftertouch => ("Poly aftertouch", "Pressure on the voice's own key."),
    }
}

/// What a slot may read and modulate in one graph, and which of those the
/// owned-patch path plays. The register states that path's limits: a
/// cable-free LFO output into a filter's cutoff or an oscillator's pitch,
/// detune or frequency.
pub(super) struct Choices {
    sources: Vec<ChoiceOption>,
    destinations: Vec<ChoiceOption>,
    /// Where each offered value sits in a card's menus, by token.
    places: HashMap<String, Place>,
    playable_sources: Vec<Value>,
    playable_destinations: Vec<Value>,
}

impl Choices {
    pub fn new(scope: &Scope<'_>, matrix: NodeId) -> Result<Self, Error> {
        let none = || ChoiceOption {
            value: Value::Null,
            label: "None".into(),
            help: Some(NONE_HELP),
        };
        let mut choices = Self {
            sources: vec![none()],
            destinations: vec![none()],
            places: HashMap::new(),
            playable_sources: Vec::new(),
            playable_destinations: Vec::new(),
        };
        for source in MacroSource::ALL {
            let (label, help) = macro_text(source);
            let value = serde_json::to_value(ModulationSource::Macro(source))?;
            choices.place(&value, "Macros", label);
            choices.sources.push(ChoiceOption {
                value,
                label: label.into(),
                help: Some(help),
            });
        }
        for node in scope.graph.nodes.iter().filter(|n| n.id != matrix) {
            let name = scope.names.module(node.id)?;
            if let NodeDefinition::Script(script) = &node.definition {
                let owner = ParameterOwner::Script {
                    definition: script,
                    hosted: false,
                };
                // A Script that does not compile declares nothing to modulate.
                for descriptor in owner.descriptors().unwrap_or_default() {
                    let (Some(path), Some(label)) = (
                        descriptor["path"].as_str(),
                        descriptor["label"]
                            .as_str()
                            .filter(|l| !l.trim().is_empty())
                            .or_else(|| descriptor["name"].as_str()),
                    ) else {
                        continue;
                    };
                    let Some(id) = path.strip_prefix("/parameters/") else {
                        continue;
                    };
                    let parameter = ParameterSelector::Script(id.to_owned().try_into()?);
                    let value = serde_json::to_value(ModulationParameter {
                        node: node.id,
                        parameter,
                    })?;
                    choices.place(&value, name, label);
                    choices.destinations.push(ChoiceOption {
                        value,
                        label: format!("{name} · {label}"),
                        help: None,
                    });
                }
                continue;
            }
            let variant = ParameterOwner::Native(&node.definition).variant()?;
            for port in presentation::ports(&variant)
                .iter()
                .filter(|p| p.direction == synth_core::PortDirection::Output)
            {
                let value = serde_json::to_value(ModulationSource::Signal {
                    node: node.id,
                    port: PortKey::try_from(port.key.to_owned())?,
                })?;
                let cabled = scope
                    .graph
                    .edges
                    .iter()
                    .any(|e| e.from.node == node.id && e.from.port.as_str() == port.key);
                if variant == "lfo" && port.key == "out" && !cabled {
                    choices.playable_sources.push(value.clone());
                }
                choices.place(&value, name, port.short_name);
                choices.sources.push(ChoiceOption {
                    value,
                    label: format!("{name} · {}", port.short_name),
                    help: Some(port.description),
                });
            }
            let module = presentation::module(&variant);
            let mut targets: Vec<(String, String, Option<&'static str>)> = Vec::new();
            // Pitch is a control of the oscillator rather than a stored field.
            if variant == "oscillator" {
                targets.push((
                    "pitch".into(),
                    "Pitch".into(),
                    Some("Pitch of the oscillator."),
                ));
            }
            for domain in parameter_domains::fields(&variant) {
                let key = domain.path.trim_start_matches('/');
                if key.contains('/') || !matches!(field::kind(domain)?, Kind::Dial(_)) {
                    continue;
                }
                let placed = module.and_then(|m| m.field(domain.path));
                targets.push((
                    key.to_owned(),
                    placed
                        .as_ref()
                        .map_or_else(|| field::caption(key), |p| p.text.label.to_owned()),
                    placed.map(|p| p.text.description),
                ));
            }
            for (key, label, help) in targets {
                let value = serde_json::to_value(ModulationParameter {
                    node: node.id,
                    parameter: ParameterSelector::Native(ParameterKey::try_from(key.clone())?),
                })?;
                if matches!(
                    (variant.as_str(), key.as_str()),
                    ("filter", "cutoff") | ("oscillator", "pitch" | "detune" | "frequency")
                ) {
                    choices.playable_destinations.push(value.clone());
                }
                choices.place(&value, name, &label);
                choices.destinations.push(ChoiceOption {
                    value,
                    label: format!("{name} · {label}"),
                    help,
                });
            }
        }
        Ok(choices)
    }

    fn place(&mut self, value: &Value, group: &str, leaf: &str) {
        self.places.insert(
            value.to_string(),
            Place {
                group: group.to_owned(),
                leaf: leaf.to_owned(),
            },
        );
    }

    /// Turns a matrix's source and destination fields into choices over its
    /// graph. A value the graph does not offer, such as a parameter source,
    /// stays as one more choice.
    pub fn apply(&self, fields: &mut [Field], scope: &Scope<'_>) {
        for field in fields {
            let (offered, source) = match slot_field(field.key()) {
                Some((_, "source")) => (&self.sources, true),
                Some((_, "destination")) => (&self.destinations, false),
                _ => continue,
            };
            let mut options = offered.clone();
            // A value the graph does not offer is kept as its own choice.
            if !options.iter().any(|o| o.value == field.value) {
                options.push(ChoiceOption {
                    label: describe(&field.value, source, scope),
                    value: field.value.clone(),
                    help: Some("Kept from the project. Not offered for a new route."),
                });
            }
            field.kind = Kind::Choice {
                options,
                exact: None,
            };
        }
    }

    /// How a route stands, from its fields' native tokens.
    fn status(&self, route: &Route) -> Status {
        let warning = |text, detail| Status {
            text,
            detail,
            role: ColorRole::Warning,
        };
        let muted = |text, detail| Status {
            text,
            detail,
            role: ColorRole::Muted,
        };
        const BOTH: &str = "A route needs both a source and a destination.";
        // A token the field cannot read is reported, never taken for an empty end.
        let (Ok(source), Ok(destination)) = (
            serde_json::from_str::<Value>(&route.source),
            serde_json::from_str::<Value>(&route.destination),
        ) else {
            return warning(
                "Unreadable route",
                "A field of this route holds a value Studio cannot read.",
            );
        };
        if route.hosted {
            return warning(
                "Script route",
                "A Script in this slot computes the route. The owned-patch path does not \
                 play hosted scripts.",
            );
        }
        match (source.is_null(), destination.is_null()) {
            (true, true) => return muted("", ""),
            (true, false) => return warning("Choose a source", BOTH),
            (false, true) => return warning("Choose a destination", BOTH),
            (false, false) => {}
        }
        if !route.enabled {
            muted("Off", "The route is kept but does not apply.")
        } else if !self.playable_sources.contains(&source) {
            warning(
                "Source not played",
                "The owned-patch path plays a route only from an LFO output that has no \
                 cables.",
            )
        } else if !self.playable_destinations.contains(&destination) {
            warning(
                "Destination not played",
                "The owned-patch path plays a route only into a filter's cutoff or an \
                 oscillator's pitch, detune or frequency.",
            )
        } else if route.amount.abs().to_bits() == 0 {
            muted(
                "Zero amount",
                "The route has no effect until its amount differs from zero.",
            )
        } else {
            muted(
                "Playable",
                "The owned-patch path plays this route. Studio itself has no audio output.",
            )
        }
    }
}

/// A source or destination the graph does not offer, as a reader sees it.
fn describe(value: &Value, source: bool, scope: &Scope<'_>) -> String {
    let node = |id: NodeId| {
        scope
            .names
            .module(id)
            .map_or_else(|_| format!("Node {}", id.as_u64()), str::to_owned)
    };
    let parameter = |address: &ModulationParameter| {
        let member = match &address.parameter {
            ParameterSelector::Native(key) => key.as_str().to_owned(),
            ParameterSelector::Script(id) => format!("parameter {}", id.as_u16()),
        };
        format!("{} · {member}", node(address.node))
    };
    if source {
        match serde_json::from_value::<ModulationSource>(value.clone()) {
            Ok(ModulationSource::Macro(m)) => macro_text(m).0.to_owned(),
            Ok(ModulationSource::Signal { node: id, port }) => {
                format!("{} · {}", node(id), port.as_str())
            }
            Ok(ModulationSource::Parameter { address, layer }) => {
                format!("{} ({layer:?} value)", parameter(&address))
            }
            Err(_) => value.to_string(),
        }
    } else {
        serde_json::from_value::<ModulationParameter>(value.clone())
            .map_or_else(|_| value.to_string(), |address| parameter(&address))
    }
}

/// The submenu an offered value sits in, a module's or the macros', and its
/// row there.
struct Place {
    group: String,
    leaf: String,
}

/// A slot field's picker: a menu with a submenu per module, and one for the
/// macros, over the field's own choices. A choice with no place, such as None
/// or a value kept from the project, is a row of its own. Choosing sends the
/// value through the card's commit; the mark follows the document.
fn picker(
    ui: &mut Runtime,
    caption: &'static str,
    part: &Part,
    choices: &Choices,
    commit: &Commit,
    live: &mut Live,
) -> Result<Option<Element>, Error> {
    let Control::Choice { choice, .. } = &part.control else {
        return Ok(None);
    };
    let spec = choice.parameter.spec()?;
    let committed = choice
        .parameter
        .snapshot()
        .map(|state| state.base.as_str().to_owned())?;
    let picked = ui.signal(committed.get()?);
    let follower = picked.clone();
    let sync: FieldSync = Rc::new(move |value| follower.set(value.to_string()));
    binding::follow(&part.target, sync, live);
    let row = |key: String, option: &pert_ui::ChoiceOption, label: &str| {
        let (picked, committed, commit) = (picked.clone(), committed.clone(), commit.clone());
        let path = part.target.path.clone();
        MenuItem::radio(
            key,
            picked.clone(),
            option.id().as_str().to_owned(),
            label.to_owned(),
        )
        .on_change(move |_, _| {
            // The document decides: the mark returns to the committed
            // value and follows the write once it is accepted.
            let chosen = picked.get()?;
            picked.set(committed.get()?)?;
            commit.send(vec![(path.clone(), chosen)], commit.revision())
        })
    };
    // Rows and submenus in the order of their first choice.
    let mut items: Vec<Result<MenuItem, (String, Vec<MenuItem>)>> = Vec::new();
    for (index, option) in spec.options().iter().enumerate() {
        let key = format!("choice-{index}");
        match choices.places.get(option.id().as_str()) {
            None => items.push(Ok(row(key, option, option.label()))),
            Some(place) => {
                let item = row(key, option, &place.leaf);
                match items.iter_mut().find_map(|item| {
                    item.as_mut()
                        .err()
                        .filter(|(group, _)| *group == place.group)
                }) {
                    Some((_, rows)) => rows.push(item),
                    None => items.push(Err((place.group.clone(), vec![item]))),
                }
            }
        }
    }
    let items = items
        .into_iter()
        .enumerate()
        .map(|(index, item)| {
            item.unwrap_or_else(|(group, rows)| {
                MenuItem::submenu(format!("group-{index}"), group, rows)
            })
        })
        .collect();
    let labels: HashMap<String, String> = spec
        .options()
        .iter()
        .map(|o| (o.id().as_str().to_owned(), o.label().to_owned()))
        .collect();
    let shown =
        committed.map(move |token| labels.get(token).cloned().unwrap_or_else(|| token.clone()))?;
    Ok(Some(
        Row::new([
            Label::new(caption).style(TextStyle::Caption).key("caption"),
            Menu::new(ui, shown, items)?.key("menu"),
        ])
        .gap(6)
        .key("picker"),
    ))
}

/// What a route's fields hold, as its status reads them.
#[derive(Clone, PartialEq)]
struct Route {
    source: String,
    destination: String,
    enabled: bool,
    amount: f32,
    hosted: bool,
}

#[derive(Clone, PartialEq)]
struct Status {
    text: &'static str,
    /// Why, for the status's tooltip.
    detail: &'static str,
    role: ColorRole,
}

/// The controls of one slot.
struct Slot<'a> {
    source: &'a Part,
    destination: &'a Part,
    amount: &'a Part,
    enabled: &'a Part,
}

impl<'a> Slot<'a> {
    fn find(parts: &'a [Part], slot: usize) -> Option<Self> {
        let part = |role: &str| {
            let name = format!("slots/{slot}/{role}");
            parts.iter().find(|part| part.name == name)
        };
        Some(Self {
            source: part("source")?,
            destination: part("destination")?,
            amount: part("amount")?,
            enabled: part("enabled")?,
        })
    }

    /// A field's committed native token.
    fn token(part: &Part) -> Option<ReadSignal<String>> {
        match &part.control {
            Control::Choice { choice, .. } => choice
                .parameter
                .snapshot()
                .map(|state| state.base.as_str().to_owned())
                .ok(),
            _ => None,
        }
    }
}

const HELP: &str = "Each route reads a source and adds its signal, scaled by the amount, \
to a destination. Choose a source and a destination on the last route to add another.";

/// The card's list of routes, or none when a slot lacks a field.
pub(super) fn list(
    ui: &mut Runtime,
    parts: &[Part],
    choices: Rc<Choices>,
    matrix: &ModMatrixDefinition,
    commit: Commit,
    show: Option<ShowRoute>,
    live: &mut Live,
) -> Result<Option<Element>, Error> {
    let mut slots = Vec::new();
    for entry in matrix.slots() {
        // The register addresses a slot by its array index, which is its
        // position: a matrix holds every position once, in order.
        let Some(found) = Slot::find(parts, usize::from(entry.position.as_u8())) else {
            return Ok(None);
        };
        slots.push((entry.position, entry.script.is_some(), found));
    }
    let mut routes = Vec::new();
    // Whether every slot before this one holds a route.
    let mut filled: ReadSignal<bool> = ui.signal(true).read_only();
    for (position, hosted, slot) in &slots {
        let (position, hosted, index) = (*position, *hosted, position.as_u8());
        let (Some(source), Some(destination)) =
            (Slot::token(slot.source), Slot::token(slot.destination))
        else {
            return Ok(None);
        };
        let (Control::Dial(amount), Control::Switch(enabled)) =
            (&slot.amount.control, &slot.enabled.control)
        else {
            return Ok(None);
        };
        let used = ReadSignal::combine((&source, &destination), move |(source, destination)| {
            hosted || source != "null" || destination != "null"
        })?;
        let shown = ReadSignal::combine((&used, &filled), |(used, filled)| *used || *filled)?;
        filled = ReadSignal::combine((&filled, &used), |(filled, used)| *filled && *used)?;
        let amount_state = amount.parameter.snapshot().map(|state| state.base)?;
        let enabled_state = enabled.parameter.snapshot().map(|state| state.base)?;
        let route = ReadSignal::combine(
            (&source, &destination, &enabled_state, &amount_state),
            move |(source, destination, enabled, amount)| Route {
                source: source.clone(),
                destination: destination.clone(),
                enabled: *enabled,
                amount: *amount,
                hosted,
            },
        )?;
        let judged = choices.clone();
        let status = route.map(move |route| judged.status(route))?;
        let number = index + 1;
        let heading = used.map(move |used| {
            if *used {
                format!("Route {number}")
            } else {
                "New route".to_owned()
            }
        })?;
        let arrow = amount_state.map(|amount| if *amount < 0.0 { "↑" } else { "↓" }.to_owned())?;
        // A Script's route keeps its slot: only its own vocabulary removes it.
        let removable = used.map(move |used| *used && !hosted)?;
        let reveal = show.clone().map(|show| {
            let button = Button::icon(Icon::Visibility, "Show route", move |_| show(position))
                .frameless()
                .key("button");
            View::new(Tooltip::new(button, "Outline the route's modules").key("tip"))
                .visible_signal(used.clone())
                .key("show")
        });
        let clear = commit.clone();
        let paths: Vec<String> = [slot.source, slot.destination, slot.amount, slot.enabled]
            .iter()
            .map(|part| part.target.path.clone())
            .collect();
        let remove = Button::icon(Icon::Delete, "Remove route", move |_| {
            let fields = paths
                .iter()
                .zip(["null", "null", "0", "true"])
                .map(|(path, token)| (path.clone(), token.to_owned()))
                .collect();
            clear.send(fields, clear.revision())
        })
        .frameless();
        let header = Row::new([
            Row::new([
                Tooltip::new(
                    Label::new(heading).style(TextStyle::Caption).key("text"),
                    HELP,
                )
                .key("heading"),
                Dynamic::new(status, |_, status| {
                    let text = Label::new(status.text)
                        .style(TextStyle::Caption)
                        .color_role(status.role)
                        .key("text");
                    if status.detail.is_empty() {
                        text
                    } else {
                        Tooltip::new(text, status.detail).key("detail")
                    }
                })
                .key("status"),
            ])
            .gap(6)
            .key("title"),
            Row::new(
                reveal.into_iter().chain([View::new(
                    Tooltip::new(remove.key("button"), "Remove route").key("tip"),
                )
                .visible_signal(removable)
                .key("remove")]),
            )
            .gap(2)
            .key("actions"),
        ])
        .justify(pert_ui::Justify::SpaceBetween)
        .key("header");
        let amount_row = Row::new([
            Label::new(arrow).key("arrow"),
            slot.amount.cell(None),
            slot.enabled.compact("On"),
        ])
        .gap(8)
        .key("amount");
        let from = picker(ui, "From", slot.source, &choices, &commit, live)?
            .unwrap_or_else(|| slot.source.compact("From"));
        let to = picker(ui, "To", slot.destination, &choices, &commit, live)?
            .unwrap_or_else(|| slot.destination.compact("To"));
        let content = Column::new([
            header,
            Container::new(from).key("source"),
            amount_row,
            Container::new(to).key("destination"),
        ])
        .gap(4)
        .align(pert_ui::Align::Stretch)
        .key("route");
        // The space between routes is inside each, so a hidden one takes none.
        routes.push(
            View::new(
                Container::new(Group::new(content).key("frame"))
                    .padding(3)
                    .key("space"),
            )
            .visible_signal(shown)
            .key(format!("route-{index}")),
        );
    }
    Ok(Some(
        Column::new(routes)
            .gap(0)
            .align(pert_ui::Align::Stretch)
            .key("route-list"),
    ))
}
