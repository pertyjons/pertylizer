//! A Mod Matrix's routes: what each slot may read and modulate within its
//! graph, and the list of routes its card shows.
//!
//! Sources and destinations are the slot fields' own choices, so a card's
//! list and its tree rows edit one value. A route's identity is its slot: the
//! list shows the slots that hold a route and the first that does not.
use super::{
    binding::Control,
    build::Part,
    editor::Commit,
    field::{self, Field, Kind},
};
use crate::{document::Error, views::patch::PatchNames};
use pert_ui::{
    Button, ColorRole, Container, Dynamic, Group, Icon, Label, ReadSignal, Runtime, TextStyle,
    Tooltip, View, prelude::*,
};
use serde_json::Value;
use std::{collections::BTreeMap, rc::Rc};
use synth_project_v2::choices::MacroSource;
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
    scripts::ScriptDomain,
    values::{ParameterKey, PortKey},
};

/// The graph a matrix routes within, and the names its cards carry.
pub(crate) struct Scope<'a> {
    pub graph: &'a GraphDefinition,
    pub names: &'a PatchNames,
    /// Shows a slot's route on the canvas.
    pub show: Option<ShowRoute>,
    /// Opens a Script's source in the Script editor.
    pub edit: Option<EditScript>,
}

/// Opens a root Script, by node, in the Script editor.
pub(crate) type EditScript = Rc<dyn Fn(NodeId) -> Result<(), pert_ui::RuntimeError>>;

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
/// owned-patch path plays. Under ADR-0104 Stage 8, active routes accept
/// executable control signals, all six macro sources, physical parameter
/// layers or a hosted Control Script, and target any executable modulatable
/// parameter on an active node.
pub(super) struct Choices {
    sources: Vec<ChoiceOption>,
    destinations: Vec<ChoiceOption>,
    /// The heading each offered value is listed under, a module's name or
    /// Macros, by token.
    groups: BTreeMap<String, String>,
    playable_sources: Vec<Value>,
    playable_parameter_sources: Vec<ModulationParameter>,
    playable_destinations: Vec<Value>,
}

fn is_control_modulation_source(def: &NodeDefinition) -> bool {
    matches!(
        def,
        NodeDefinition::Lfo(_)
            | NodeDefinition::Envelope(_)
            | NodeDefinition::Mseg(_)
            | NodeDefinition::KineticModulator(_)
            | NodeDefinition::EnvelopeFollower(_)
            | NodeDefinition::DriftGenerator(_)
            | NodeDefinition::ChaoticOsc(_)
            | NodeDefinition::Euclidean(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::BeatDetector(_)
            | NodeDefinition::PitchTracker(_)
    ) || matches!(def, NodeDefinition::Script(script) if script.domain() == ScriptDomain::Control)
}

fn supports_modulation_outlet(def: &NodeDefinition, port: &str) -> bool {
    if !is_control_modulation_source(def) {
        return false;
    }
    match (def, port) {
        (NodeDefinition::KineticModulator(_), "out" | "vel" | "acc")
        | (NodeDefinition::Euclidean(_), "gate" | "accent")
        | (NodeDefinition::RandomGates(_), "gate" | "cv")
        | (NodeDefinition::TuringMachine(_), "pitch" | "gate")
        | (NodeDefinition::PitchTracker(_), "pitch_cv" | "gate")
        | (NodeDefinition::BeatDetector(_), "out" | "gate")
        | (NodeDefinition::ChaoticOsc(_), "out" | "out_y") => true,
        (
            NodeDefinition::Euclidean(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::PitchTracker(_),
            _,
        ) => false,
        (_, "out") => true,
        _ => false,
    }
}

fn supports_parameter_target(def: &NodeDefinition, key: &str) -> bool {
    matches!(
        (def, key),
        (NodeDefinition::Filter(_), "cutoff" | "resonance")
            | (
                NodeDefinition::Oscillator(_),
                "pitch" | "detune" | "frequency" | "level"
            )
            | (NodeDefinition::Amplifier(_), "level" | "pan")
            | (NodeDefinition::Lfo(_), "rate" | "depth")
            | (
                NodeDefinition::Envelope(_),
                "attack" | "decay" | "sustain" | "release" | "velocity_sensitivity"
            )
            | (
                NodeDefinition::Sampler(_),
                "pitch" | "level" | "velocity_sensitivity"
            )
    )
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
            groups: BTreeMap::new(),
            playable_sources: Vec::new(),
            playable_parameter_sources: Vec::new(),
            playable_destinations: Vec::new(),
        };
        for source in MacroSource::ALL {
            let (label, help) = macro_text(source);
            let value = serde_json::to_value(ModulationSource::Macro(source))?;
            choices.group(&value, "Macros");
            choices.playable_sources.push(value.clone());
            choices.sources.push(ChoiceOption {
                value,
                label: label.into(),
                help: Some(help),
            });
        }
        let audible = audible(scope.graph);
        for node in scope.graph.nodes.iter().filter(|n| n.id != matrix) {
            let name = scope.names.module(node.id)?;
            if let NodeDefinition::Script(script) = &node.definition {
                if script.domain() == ScriptDomain::Control {
                    let value = serde_json::to_value(ModulationSource::Signal {
                        node: node.id,
                        port: PortKey::try_from("out".to_owned())?,
                    })?;
                    choices.group(&value, name);
                    choices.playable_sources.push(value.clone());
                    choices.sources.push(ChoiceOption {
                        value,
                        label: "Out".to_owned(),
                        help: Some("Control output computed by this Script."),
                    });
                }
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
                    let target = ModulationParameter {
                        node: node.id,
                        parameter,
                    };
                    let value = serde_json::to_value(&target)?;
                    choices.playable_parameter_sources.push(target);
                    if audible.contains(&node.id) {
                        choices.playable_destinations.push(value.clone());
                    }
                    choices.group(&value, name);
                    choices.destinations.push(ChoiceOption {
                        value,
                        label: label.to_owned(),
                        help: None,
                    });
                }
                continue;
            }
            let variant = ParameterOwner::Native(&node.definition).variant()?;
            for port in presentation::ports(&variant).iter().filter(|p| {
                p.direction == synth_project_v2::authoring::presentation::PortDirection::Output
            }) {
                let value = serde_json::to_value(ModulationSource::Signal {
                    node: node.id,
                    port: PortKey::try_from(port.key.to_owned())?,
                })?;
                if supports_modulation_outlet(&node.definition, port.key) {
                    choices.playable_sources.push(value.clone());
                }
                choices.group(&value, name);
                choices.sources.push(ChoiceOption {
                    value,
                    label: port.short_name.to_owned(),
                    help: Some(port.description),
                });
            }
            let module = presentation::module(&variant);
            let mut targets: Vec<(String, String, Option<&'static str>)> = Vec::new();
            // Pitch is a control of oscillators and samplers rather than a stored field.
            if variant == "oscillator" {
                targets.push((
                    "pitch".into(),
                    "Pitch".into(),
                    Some("Pitch of the oscillator."),
                ));
            } else if variant == "sampler" {
                targets.push((
                    "pitch".into(),
                    "Pitch".into(),
                    Some("Pitch of the sampler."),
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
                let target = ModulationParameter {
                    node: node.id,
                    parameter: ParameterSelector::Native(ParameterKey::try_from(key.clone())?),
                };
                let value = serde_json::to_value(&target)?;
                if supports_parameter_target(&node.definition, &key) {
                    choices.playable_parameter_sources.push(target);
                    if audible.contains(&node.id) {
                        choices.playable_destinations.push(value.clone());
                    }
                }
                choices.group(&value, name);
                choices
                    .destinations
                    .push(ChoiceOption { value, label, help });
            }
        }
        Ok(choices)
    }

    fn source_playable(&self, source: &Value) -> bool {
        if self.playable_sources.contains(source) {
            return true;
        }
        matches!(
            serde_json::from_value::<ModulationSource>(source.clone()),
            Ok(ModulationSource::Parameter { address, .. })
                if self.playable_parameter_sources.contains(&address)
        )
    }

    fn group(&mut self, value: &Value, group: &str) {
        self.groups.insert(value.to_string(), group.to_owned());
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
                groups: self.groups.clone(),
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
            return if destination.is_null() {
                warning(
                    "Choose a destination",
                    "A hosted Script route needs a destination.",
                )
            } else if !route.enabled {
                muted("Off", "The route is kept but does not apply.")
            } else if !self.playable_destinations.contains(&destination) {
                warning(
                    "Destination not played",
                    "The owned-patch path plays a route only into a supported modulatable \
                     parameter on an active node.",
                )
            } else {
                muted(
                    "Script route",
                    "A hosted Control Script computes this route at unity scale on the \
                     owned-patch path. Studio itself has no audio output.",
                )
            };
        }
        match (source.is_null(), destination.is_null()) {
            (true, true) => return muted("", ""),
            (true, false) => return warning("Choose a source", BOTH),
            (false, true) => return warning("Choose a destination", BOTH),
            (false, false) => {}
        }
        if !route.enabled {
            muted("Off", "The route is kept but does not apply.")
        } else if !self.source_playable(&source) {
            warning(
                "Source not played",
                "The owned-patch path plays routes from executable control signal outputs, \
                 all six macros, supported physical parameter layers or a hosted Control Script.",
            )
        } else if !self.playable_destinations.contains(&destination) {
            warning(
                "Destination not played",
                "The owned-patch path plays a route only into a supported modulatable \
                 parameter on an active node (filter, oscillator, amplifier, LFO, envelope, \
                 sampler or Script).",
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

    /// A field's committed native token, or none when the field is not a
    /// choice.
    fn token(part: &Part) -> Result<Option<ReadSignal<String>>, Error> {
        match &part.control {
            Control::Choice { choice, .. } => Ok(Some(
                choice
                    .parameter
                    .snapshot()
                    .map(|state| state.base.as_str().to_owned())?,
            )),
            _ => Ok(None),
        }
    }
}

/// The nodes the owned-patch path counts as active: those feeding the
/// graph's output through cables, enabled Mod Matrix routes, or active Script
/// bindings. A graph without an output has none.
fn audible(graph: &GraphDefinition) -> Vec<NodeId> {
    let mut active: Vec<NodeId> = graph.output.iter().map(|o| o.node).collect();
    let add = |active: &mut Vec<NodeId>, id: NodeId| {
        if !active.contains(&id) {
            active.push(id);
        }
    };
    loop {
        let before = active.len();
        for edge in &graph.edges {
            if active.contains(&edge.to.node) {
                add(&mut active, edge.from.node);
            }
        }
        for node in &graph.nodes {
            match &node.definition {
                NodeDefinition::ModMatrix(matrix) => {
                    for slot in matrix.slots() {
                        if !slot.enabled {
                            continue;
                        }
                        let Some(destination) = &slot.destination else {
                            continue;
                        };
                        if !active.contains(&destination.node) {
                            continue;
                        }
                        if let Some(hosted) = &slot.script {
                            for target in hosted.definition().bindings().referenced_nodes() {
                                if graph.nodes.iter().any(|n| n.id == target) {
                                    add(&mut active, target);
                                }
                            }
                            continue;
                        }
                        match &slot.source {
                            Some(ModulationSource::Signal { node: id, .. }) => {
                                if graph
                                    .nodes
                                    .iter()
                                    .find(|n| n.id == *id)
                                    .is_some_and(|n| is_control_modulation_source(&n.definition))
                                {
                                    add(&mut active, *id);
                                }
                            }
                            Some(ModulationSource::Parameter { address, .. }) => {
                                if graph.nodes.iter().any(|n| n.id == address.node) {
                                    add(&mut active, address.node);
                                }
                            }
                            Some(ModulationSource::Macro(_)) | None => {}
                        }
                    }
                }
                NodeDefinition::Script(script) if active.contains(&node.id) => {
                    for target in script.bindings().referenced_nodes() {
                        if graph.nodes.iter().any(|n| n.id == target) {
                            add(&mut active, target);
                        }
                    }
                }
                _ => {}
            }
        }
        if active.len() == before {
            return active;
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
            (Slot::token(slot.source)?, Slot::token(slot.destination)?)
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
        let from = slot.source.compact("From");
        let to = slot.destination.compact("To");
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
