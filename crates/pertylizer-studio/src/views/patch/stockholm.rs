//! Project a converted instrument's voice graph and ordered inserts into both views.
use super::*;
use crate::{
    document::Error,
    song::Song,
    views::{
        module,
        module_frame::Socket as Shown,
        outline::{Modules, OutlineContent, PortLinks},
        ports::{Signal, socket_key},
    },
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_engine_v2::{ir::PortId, validate::PortDirection};
use synth_project_v2::authoring::presentation::PortValueDomain;
use synth_project_v2::{
    authoring::{
        parameter_fields::ParameterOwner,
        presentation::{self, Category, PortPresentation},
    },
    document::InstrumentInstance,
    editor::NodeLayout,
    graph::{GraphEdge, GraphEndpoint, NodeDefinition},
};

fn direction(side: synth_project_v2::authoring::presentation::PortDirection) -> PortDirection {
    match side {
        synth_project_v2::authoring::presentation::PortDirection::Input => PortDirection::Input,
        synth_project_v2::authoring::presentation::PortDirection::Output => PortDirection::Output,
    }
}

/// The browser branch of a node's type.
/// A socket a card draws: one its type declares, or one kept from a cable
/// whose name the type does not declare.
struct Socket {
    name: String,
    port: Port,
    text: Option<&'static PortPresentation>,
}

/// What each cable carries: what its source declares, else what its target
/// takes. A socket the type does not declare carries what the declared sockets
/// at its cables' other ends agree on, so the answer does not depend on the
/// order of the edges. Without a declared neighbour, or with conflicting ones,
/// it is drawn as audio.
fn signals(sockets: &BTreeMap<NodeId, Vec<Socket>>, edges: &[&GraphEdge]) -> Vec<Signal> {
    let declared = |ep: &GraphEndpoint, side: PortDirection| {
        sockets.get(&ep.node).and_then(|list| {
            list.iter()
                .find(|s| s.name == ep.port.as_str() && s.port.direction == side)
                .map(|s| s.port.signal)
        })
    };
    let output = |side| matches!(side, PortDirection::Output);
    let mut evidence: BTreeMap<(NodeId, bool, &str), Vec<Signal>> = BTreeMap::new();
    for edge in edges {
        let ends = [
            (
                &edge.from,
                PortDirection::Output,
                &edge.to,
                PortDirection::Input,
            ),
            (
                &edge.to,
                PortDirection::Input,
                &edge.from,
                PortDirection::Output,
            ),
        ];
        for (here, side, there, other) in ends {
            if declared(here, side).is_some() {
                continue;
            }
            let found = evidence
                .entry((here.node, output(side), here.port.as_str()))
                .or_default();
            if let Some(signal) = declared(there, other)
                && !found.contains(&signal)
            {
                found.push(signal);
            }
        }
    }
    let inferred = |ep: &GraphEndpoint, side| match evidence
        .get(&(ep.node, output(side), ep.port.as_str()))
        .map(Vec::as_slice)
    {
        Some([signal]) => Some(*signal),
        _ => None,
    };
    edges
        .iter()
        .map(|edge| {
            declared(&edge.from, PortDirection::Output)
                .or_else(|| declared(&edge.to, PortDirection::Input))
                .or_else(|| inferred(&edge.from, PortDirection::Output))
                .or_else(|| inferred(&edge.to, PortDirection::Input))
                .unwrap_or(Signal::Audio)
        })
        .collect()
}

/// The sockets a type declares, in its table's order.
fn declared(variant: &str) -> Result<Vec<Socket>, Error> {
    presentation::ports(variant)
        .iter()
        .enumerate()
        .map(|(index, text)| {
            Ok(Socket {
                name: text.key.to_owned(),
                port: Port {
                    direction: direction(text.direction),
                    id: PortId::new(u16::try_from(index)?),
                    signal: Signal::of(text.signal),
                },
                text: Some(text),
            })
        })
        .collect()
}

/// The socket a cable end lands on, added when the type does not declare it.
fn land(
    sockets: &mut Vec<Socket>,
    name: &str,
    side: PortDirection,
    signal: Signal,
) -> Result<Port, Error> {
    if let Some(socket) = sockets
        .iter()
        .find(|s| s.name == name && s.port.direction == side)
    {
        return Ok(socket.port);
    }
    let port = Port {
        direction: side,
        id: PortId::new(u16::try_from(sockets.len())?),
        signal,
    };
    sockets.push(Socket {
        name: name.to_owned(),
        port,
        text: None,
    });
    Ok(port)
}

/// What a socket's values mean, for its tooltip.
fn values(domain: PortValueDomain) -> &'static str {
    match domain {
        PortValueDomain::Audio => "audio",
        PortValueDomain::Control => "control",
        PortValueDomain::Unipolar => "0 to 1",
        PortValueDomain::Bipolar => "−1 to 1",
        PortValueDomain::Gate => "gate, high above 0.5",
        PortValueDomain::Octaves => "octaves",
        PortValueDomain::Semitones => "semitones",
        PortValueDomain::SidFrequencyRegisterOffset => "frequency register steps",
        PortValueDomain::SidPulseWidthRegisterOffset => "pulse width register steps",
        PortValueDomain::Midi => "MIDI",
    }
}

fn count_cables(count: usize) -> String {
    match count {
        1 => "1 cable".into(),
        n => format!("{n} cables"),
    }
}

/// The shared module navigation and Script editor.
pub(crate) struct Surroundings<'a> {
    pub navigation: &'a crate::views::outline::ModuleNavigation,
    pub edit: Option<module::EditScript>,
    /// Where the document's saved positions lie on this canvas.
    pub origin: Origin,
}

impl PatchCanvas {
    pub(crate) fn instrument(
        ui: &mut Runtime,
        owner: Rc<RefCell<Song>>,
        instrument: &InstrumentInstance,
        layouts: &[NodeLayout],
        around: Surroundings<'_>,
    ) -> Result<Self, Error> {
        let Surroundings {
            navigation,
            edit,
            origin,
        } = around;
        let selection = navigation.selection.clone();
        let voice = &instrument.patch.graph;
        let inserts = &instrument.channel.inserts;
        let ordered_inserts = instrument
            .channel
            .insert_order
            .iter()
            .map(|id| {
                inserts
                    .nodes
                    .iter()
                    .find(|n| n.id == *id)
                    .ok_or("Missing ordered insert")
            })
            .collect::<Result<Vec<_>, _>>()?;
        let all_nodes = voice.nodes.iter().chain(ordered_inserts.iter().copied());
        let names = PatchNames::new(all_nodes.clone())?;
        let mut variants = BTreeMap::new();
        let mut sockets: BTreeMap<NodeId, Vec<Socket>> = BTreeMap::new();
        for node in all_nodes.clone() {
            let variant = ParameterOwner::Native(&node.definition).variant()?;
            sockets.insert(node.id, declared(&variant)?);
            variants.insert(node.id, variant);
        }
        let edges: Vec<&GraphEdge> = voice.edges.iter().chain(&inserts.edges).collect();
        let signals = signals(&sockets, &edges);
        let mut cables = Vec::new();
        for (edge, signal) in edges.iter().zip(signals) {
            let mut end = |ep: &GraphEndpoint, side| -> Result<Endpoint, Error> {
                let list = sockets.entry(ep.node).or_default();
                Ok(Endpoint::new(
                    ep.node,
                    land(list, ep.port.as_str(), side, signal)?,
                ))
            };
            let from = end(&edge.from, PortDirection::Output)?;
            let to = end(&edge.to, PortDirection::Input)?;
            cables.push(Cable {
                from,
                to,
                id: edge.id,
            });
        }

        let mut addresses = Vec::new();
        let mut nodes = Vec::new();
        let mut unplaced = Vec::new();
        let mut children = Vec::new();
        let mut live = module::Live::default();
        // The matrices' routes follow their slot fields, so marks on other
        // cards change with each edit rather than at the next rebuild.
        let order: Rc<[NodeId]> = all_nodes.clone().map(|n| n.id).collect();
        let routes = ui.signal(
            crate::matrix::routes(voice)
                .into_iter()
                .chain(crate::matrix::routes(inserts))
                .collect::<Vec<_>>(),
        );
        for node in all_nodes.clone() {
            let NodeDefinition::ModMatrix(matrix) = &node.definition else {
                continue;
            };
            for slot in matrix.slots().iter().map(|entry| entry.position) {
                for end in crate::matrix::End::BOTH {
                    let (list, order, matrix) = (routes.clone(), order.clone(), node.id);
                    let sync: module::FieldSync = Rc::new(move |value| {
                        let mut followed = Ok(());
                        list.update(|list| {
                            followed =
                                crate::matrix::follow(list, &order, matrix, slot, end, value);
                        })?;
                        followed.map_err(crate::document::app_error)
                    });
                    owner.borrow().watch_field(node.id, &end.path(slot), &sync);
                    live.keep(sync);
                }
            }
        }
        let shown_route = ui.signal(None);
        let mut modules = Modules::default();
        for node in all_nodes.clone() {
            let id = node.id;
            let name = names.module(node.id)?;
            let order = instrument
                .channel
                .insert_order
                .iter()
                .position(|id| *id == node.id);
            let variant = variants.get(&id).ok_or("Missing node variant")?;
            let key = format!("module-{}", card_key(id));
            let connections = format!("{key}/connections");
            let node_sockets = sockets.remove(&id).unwrap_or_default();
            // Each socket's cables, with the edge each one draws.
            let attached = |socket: &Socket| -> Vec<(&Cable, &GraphEdge)> {
                cables
                    .iter()
                    .zip(&edges)
                    .filter(|(cable, _)| {
                        let end = match socket.port.direction {
                            PortDirection::Input => cable.to,
                            PortDirection::Output => cable.from,
                        };
                        end.module == id && end.port == socket.port
                    })
                    .map(|(cable, edge)| (cable, *edge))
                    .collect()
            };
            // A field an input modulates links to the cables on that input.
            let mut links = module::Links::default();
            for socket in &node_sockets {
                let Some(field) = socket.text.and_then(|text| text.parameter) else {
                    continue;
                };
                let incoming = attached(socket);
                if incoming.is_empty() {
                    continue;
                }
                let sources = |wanted: Category| {
                    incoming.iter().any(|(cable, _)| {
                        variants
                            .get(&cable.from.module)
                            .and_then(|variant| presentation::module(variant))
                            .is_some_and(|module| module.category == wanted)
                    })
                };
                links.cables.push((
                    field.trim_start_matches('/').to_owned(),
                    PortLinks {
                        edges: incoming.iter().map(|(_, edge)| edge.id).collect(),
                        from_envelope: sources(Category::Envelope),
                        from_modulator: sources(Category::Modulator),
                        node: id,
                        navigation: navigation.clone(),
                    },
                ));
            }
            let graph = if order.is_some() { inserts } else { voice };
            links.routed = Some(routes.read_only().map(move |list| {
                list.iter()
                    .filter_map(crate::matrix::RouteEnds::field)
                    .filter(|(node, _)| *node == id)
                    .map(|(_, field)| field)
                    .collect::<Vec<_>>()
            })?);
            let show: Option<module::ShowRoute> =
                matches!(node.definition, NodeDefinition::ModMatrix(_)).then(|| {
                    let (selection, card, shown) =
                        (selection.clone(), key.clone(), shown_route.clone());
                    Rc::new(move |slot| {
                        shown.set(Some((id, slot)))?;
                        selection.set_active(Some(card.clone()))
                    }) as module::ShowRoute
                });
            let scope = module::Scope {
                graph,
                names: &names,
                show,
                edit: edit.clone(),
            };
            let panel = module::panel(ui, &owner, node, name, links, Some(&scope), &mut live)?;
            modules.add(&key, panel.title, navigation);

            let params = format!("{key}/parameters");
            let module = presentation::module(variant);
            let mut shown = Vec::new();
            for socket in &node_sockets {
                let row = format!(
                    "{connections}/{}",
                    socket_key(socket.port.direction, &socket.name)
                );
                let here = attached(socket);
                let label = socket
                    .text
                    .map_or(socket.name.as_str(), |text| text.short_name);
                modules.detail(
                    &connections,
                    &row,
                    OutlineContent::Socket {
                        label: socket.text.map_or(label, |text| text.name).to_owned(),
                        status: if here.is_empty() {
                            "Free".into()
                        } else {
                            count_cables(here.len())
                        },
                    },
                );
                let help = socket.text.map_or_else(
                    || {
                        format!(
                            "{} — Not a socket of this type. Kept from the project.",
                            socket.name
                        )
                    },
                    |text| {
                        format!(
                            "{} — {} {} · {}",
                            text.name,
                            text.description,
                            socket.port.signal.name(),
                            values(text.domain),
                        )
                    },
                );
                shown.push(Shown {
                    key: socket_key(socket.port.direction, &socket.name),
                    port: socket.port,
                    label: label.to_owned(),
                    help: format!("{help} · {}", count_cables(here.len())),
                    connected: !here.is_empty(),
                });
                addresses.push((
                    Endpoint::new(id, socket.port),
                    graph.id,
                    GraphEndpoint {
                        node: node.id,
                        port: socket.name.clone().try_into()?,
                    },
                ));
            }
            for (field, content) in panel.fields {
                modules.detail(&params, &format!("{params}/{field}"), content);
            }
            let ports: Vec<_> = node_sockets.iter().map(|s| s.port).collect();
            let outputs = routes.read_only().map(move |list| {
                list.iter()
                    .filter_map(crate::matrix::RouteEnds::socket)
                    .filter(|(node, _)| *node == id)
                    .map(|(_, port)| socket_key(PortDirection::Output, port))
                    .collect::<Vec<_>>()
            })?;
            let frame = ModuleFrame::new(
                ui,
                (selection.clone(), key.clone()),
                Chrome::of(name, module, variant),
                panel.content,
                &shown,
            )?
            .routed(outputs);
            children.push(Element::new(card_key(id), frame));
            let position = match layouts.iter().find(|l| l.node == node.id) {
                Some(layout) => origin.shown(layout.position)?,
                None => {
                    unplaced.push(id);
                    Point::new(24.0, 24.0)?
                }
            };
            nodes.push(Node {
                id,
                position: Cell::new(position),
                ports,
                size: Cell::new(Size::ZERO),
            });
        }
        Ok(Self {
            memory: CanvasMemory::new(origin, layouts),
            sockets: addresses,
            song: owner,
            _live: live,
            nodes,
            children,
            selection,
            selected: None,
            modules,
            cables,
            navigation: navigation.clone(),
            highlighted: Vec::new(),
            routes: routes.read_only(),
            shown_route,
            related: Vec::new(),
            view: ViewTransform::new(ViewScale::new(0.68)?, Point::new(0.0, 0.0)?),
            gesture: Gesture::Idle,
            unplaced: RefCell::new(unplaced),
            added: RefCell::default(),
            title_height: Cell::new(TITLE_HEIGHT),
            title_actions_width: Cell::new(TITLE_ACTIONS_WIDTH),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn edge(id: u64, from: (u64, &str), to: (u64, &str)) -> Result<GraphEdge, Error> {
        Ok(serde_json::from_value(serde_json::json!({
            "id": id.to_string(),
            "from": {"node": from.0.to_string(), "port": from.1},
            "to": {"node": to.0.to_string(), "port": to.1},
        }))?)
    }

    /// An undeclared output feeding an undeclared input and a control input
    /// carries control on both cables, in either edge order.
    #[test]
    fn retained_socket_signals_do_not_depend_on_edge_order() -> Result<(), Error> {
        let node = |id: u64| -> Result<NodeId, Error> {
            Ok(serde_json::from_value(serde_json::json!(id.to_string()))?)
        };
        let mut sockets = BTreeMap::new();
        sockets.insert(node(1)?, declared("filter")?);
        sockets.insert(node(2)?, declared("amplifier")?);
        let unknown = edge(10, (1, "mystery"), (2, "unknown"))?;
        let control = edge(11, (1, "mystery"), (2, "cv"))?;
        let forward = signals(&sockets, &[&unknown, &control]);
        let backward = signals(&sockets, &[&control, &unknown]);
        assert_eq!(forward, [Signal::Control, Signal::Control]);
        assert_eq!(backward, forward);
        // Conflicting neighbours fall back to audio.
        let audio = edge(12, (1, "mystery"), (2, "in"))?;
        assert_eq!(
            signals(&sockets, &[&unknown, &control, &audio])[0],
            Signal::Audio
        );
        Ok(())
    }
}
