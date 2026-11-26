//! Project a converted instrument's voice graph and ordered inserts into both views.
use super::*;
use synth_project_v2::authoring::presentation::{PilotSignal, module_type};
fn direction(side: synth_core::PortDirection) -> PortDirection {
    match side {
        synth_core::PortDirection::Input => PortDirection::Input,
        synth_core::PortDirection::Output => PortDirection::Output,
    }
}
use crate::{
    example_project::Error,
    song::Song,
    views::{editing, outline::Outline},
};
use std::{cell::RefCell, collections::BTreeMap, rc::Rc};
use synth_engine_v2::{ir::PortId, validate::PortDirection};
use synth_project_v2::{
    document::InstrumentInstance,
    editor::NodeLayout,
    graph::{GraphEndpoint, NodeDefinition},
    identity::NodeId,
};

fn group(definition: &NodeDefinition, insert: bool) -> &'static str {
    use NodeDefinition::*;
    if insert {
        return "Inserts";
    }
    if let Some(module) = module_type(definition) {
        return module.category;
    }
    match definition {
        Oscillator(_) | MathOscillator(_) | Noise(_) => "Generators",
        Envelope(_) | Lfo(_) | DriftGenerator(_) => "Modulators",
        StereoOutput(_) => "Outputs",
        _ => "Processors",
    }
}

impl PatchCanvas {
    pub(crate) fn instrument(
        ui: &mut Runtime,
        selection: ListSelection,
        owner: Rc<RefCell<Song>>,
        instrument: &InstrumentInstance,
        layouts: &[NodeLayout],
        browser: &Rc<pert_ui::TreeController>,
        panels: &pert_ui::ToolWindowController,
    ) -> Result<Self, Error> {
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
        let mut sockets: BTreeMap<NodeId, Vec<(String, Port)>> = BTreeMap::new();
        for node in all_nodes.clone() {
            if let Some(module) = module_type(&node.definition) {
                let mut ports = Vec::new();
                for spec in module.ports {
                    ports.push((
                        spec.key.to_owned(),
                        Port {
                            direction: direction(spec.direction),
                            id: PortId::new(u16::try_from(ports.len())?),
                            domain: match spec.signal {
                                PilotSignal::Audio => SignalDomain::Audio,
                                PilotSignal::Control => SignalDomain::Control,
                            },
                        },
                    ));
                }
                sockets.insert(node.id, ports);
            } else if matches!(node.definition, NodeDefinition::Oscillator(_)) {
                sockets.insert(node.id, vec![("out".into(), Port::AUDIO_OUT)]);
            } else if matches!(node.definition, NodeDefinition::Amplifier(_)) {
                sockets.insert(node.id, vec![("in".into(), Port::AUDIO_IN)]);
            }
        }
        let mut cables = Vec::new();
        let mut endpoint =
            |ep: &GraphEndpoint, direction: PortDirection, domain| -> Result<Endpoint, Error> {
                let ports = sockets.entry(ep.node).or_default();
                let name = ep.port.as_str();
                let port = if let Some((_, port)) = ports
                    .iter()
                    .find(|(k, p)| k == name && p.direction == direction)
                {
                    *port
                } else {
                    let port = Port {
                        direction,
                        id: PortId::new(u16::try_from(ports.len())?),
                        domain,
                    };
                    ports.push((name.to_owned(), port));
                    port
                };
                Ok(Endpoint::new(DemoModule::Project(ep.node), port))
            };
        let edges = voice.edges.iter().chain(&inserts.edges);
        for edge in edges.clone() {
            let source = all_nodes
                .clone()
                .find(|n| n.id == edge.from.node)
                .ok_or("Missing cable source")?;
            let domain = if group(&source.definition, false) == "Modulators" {
                SignalDomain::Control
            } else {
                SignalDomain::Audio
            };
            let cutoff_rows = if edge.to.port.as_str() == "cutoff_cv"
                && all_nodes.clone().any(|n| {
                    n.id == edge.to.node
                        && module_type(&n.definition).is_some_and(|m| {
                            m.ports.iter().any(|p| {
                                p.key == edge.to.port.as_str() && p.parameter == Some("cutoff")
                            })
                        })
                }) {
                let group = format!(
                    "module-{}/connections/cutoff_cv",
                    DemoModule::Project(edge.to.node).key()
                );
                Some((
                    group.clone(),
                    format!("{group}/{}", edge.id.as_u64()),
                    format!(
                        "module-{}/connections/{}",
                        DemoModule::Project(edge.from.node).key(),
                        edge.id.as_u64()
                    ),
                ))
            } else {
                None
            };
            cables.push(Cable {
                from: endpoint(&edge.from, PortDirection::Output, domain)?,
                to: endpoint(&edge.to, PortDirection::Input, domain)?,
                cutoff_rows,
            });
        }

        let mut addresses = Vec::new();
        let mut nodes = Vec::new();
        let mut children = Vec::new();
        let mut deliveries = editing::Deliveries::default();
        let mut tree = Outline::default();
        let mut seen = std::collections::BTreeSet::new();
        let min_x = layouts
            .iter()
            .map(|l| l.position.x.as_f32())
            .reduce(f32::min)
            .unwrap_or_default();
        let min_y = layouts
            .iter()
            .map(|l| l.position.y.as_f32())
            .reduce(f32::min)
            .unwrap_or_default();
        for node in all_nodes.clone() {
            let id = DemoModule::Project(node.id);
            let name = names.module(node.id)?;
            let order = instrument
                .channel
                .insert_order
                .iter()
                .position(|id| *id == node.id);
            let category = group(&node.definition, order.is_some());
            if seen.insert(category) {
                tree.add("", category, category);
            }
            let key = format!("module-{}", id.key());
            let controls = if let NodeDefinition::Oscillator(osc) = &node.definition {
                Some(editing::song_oscillator(
                    ui,
                    owner.clone(),
                    node.id,
                    name,
                    osc,
                    &mut deliveries,
                )?)
            } else {
                editing::mix_panel(ui, owner.clone(), node, name, &mut deliveries)?
            };
            let controls = if matches!(node.definition, NodeDefinition::Filter(_)) {
                None
            } else {
                editing::complete_panel(ui, owner.clone(), node, name, controls, &mut deliveries)?
            };
            let heading = controls
                .as_ref()
                .map_or_else(|| pert_ui::TextSource::from(name), |o| o.title.clone());
            tree.add(category, &key, heading);

            let params = format!("{key}/parameters");
            let connections = format!("{key}/connections");
            let properties = format!("{key}/properties");
            tree.add(&key, &params, "Parameters");
            tree.add(&key, &connections, "Connections");
            tree.add(&key, &properties, "Properties");
            tree.add(
                &properties,
                &format!("{properties}/id"),
                format!("Node ID: {}", node.id.as_u64()),
            );
            if let Some(module) = module_type(&node.definition) {
                tree.add(
                    &properties,
                    &format!("{properties}/type"),
                    format!("{} — {}", module.name, module.description),
                );
            }
            if !node.description.is_empty() {
                tree.add(
                    &properties,
                    &format!("{properties}/description"),
                    node.description.clone(),
                );
            }
            if let Some(index) = order {
                tree.add(
                    &properties,
                    &format!("{properties}/order"),
                    format!("Insert position: {}", index + 1),
                );
            }
            let cutoff_group = format!("{connections}/cutoff_cv");
            let cutoff_count = cables
                .iter()
                .filter(|c| c.to.module == id && c.cutoff_rows.is_some())
                .count();
            let cutoff_sources = edges
                .clone()
                .filter(|e| e.to.node == node.id && e.to.port.as_str() == "cutoff_cv")
                .filter_map(|e| {
                    voice
                        .nodes
                        .iter()
                        .chain(&inserts.nodes)
                        .find(|n| n.id == e.from.node)
                });
            let links = (cutoff_count > 0).then(|| super::super::outline::CutoffLinks {
                module: key.clone(),
                count: cutoff_count,
                has_envelope: cutoff_sources
                    .clone()
                    .any(|n| matches!(n.definition, NodeDefinition::Envelope(_))),
                has_lfo: cutoff_sources
                    .clone()
                    .any(|n| matches!(n.definition, NodeDefinition::Lfo(_))),
                tree: Rc::downgrade(browser),
                panels: panels.clone(),
            });
            if links.is_some() {
                tree.add(
                    &connections,
                    &cutoff_group,
                    format!("Cutoff CV ({cutoff_count})"),
                );
            }
            for edge in edges
                .clone()
                .filter(|e| e.from.node == node.id || e.to.node == node.id)
            {
                let parent = if links.is_some()
                    && edge.to.node == node.id
                    && edge.to.port.as_str() == "cutoff_cv"
                {
                    &cutoff_group
                } else {
                    &connections
                };
                let graph = if voice.edges.iter().any(|e| e.id == edge.id) {
                    voice
                } else {
                    inserts
                };
                let status = crate::song::connection_limitation(graph, &edge.from, &edge.to)
                    .unwrap_or_else(|| if owner.borrow().case.as_ref().is_some_and(|c| c.cable.graph == graph.id && c.cable.from == edge.from && c.cable.to == edge.to) { "Reference fixture rendered this route. Current patch execution is unverified." } else { "Execution support unverified for this patch" });
                tree.add(
                    parent,
                    &format!("{parent}/{}", edge.id.as_u64()),
                    format!("{} — {status}", names.connection(&edge.from, &edge.to)?),
                );
            }
            let content = if let NodeDefinition::Filter(filter) = &node.definition {
                let mut widgets = Vec::new();
                let panel = editing::song_filter(
                    ui,
                    owner.clone(),
                    node.id,
                    filter,
                    &mut deliveries,
                    &mut widgets,
                    links,
                )?;
                for (field, content) in widgets {
                    tree.add_content(&params, &format!("{params}/{field}"), content);
                }
                panel
            } else {
                let panel =
                    controls.ok_or_else(|| format!("Missing parameter controls for {name}"))?;
                for (key, field) in panel.fields {
                    tree.add_content(&params, &format!("{params}/{key}"), field);
                }
                panel.content
            };
            let variant = synth_project_v2::authoring::parameter_fields::ParameterOwner::Native(
                &node.definition,
            )
            .variant()?;
            let playback_group = format!("{properties}/playback");
            tree.add(&properties, &playback_group, "Playback limits");
            for domain in synth_project_v2::authoring::parameter_domains::fields(&variant) {
                let note = domain.playback_note();
                if !note.is_empty() {
                    let caption = domain.path.trim_start_matches('/').replace('_', " ");
                    tree.add(
                        &playback_group,
                        &format!("{playback_group}{}", domain.path),
                        format!("{caption} — {note}"),
                    );
                }
            }
            let named_ports = sockets.remove(&node.id).unwrap_or_default();
            let graph = if order.is_some() {
                inserts.id
            } else {
                voice.id
            };
            for (key, port) in &named_ports {
                addresses.push((
                    Endpoint::new(id, *port),
                    graph,
                    GraphEndpoint {
                        node: node.id,
                        port: key.clone().try_into()?,
                    },
                ));
            }
            let metadata = |name: &str, port: Port| {
                module_type(&node.definition).and_then(|m| {
                    m.ports
                        .iter()
                        .find(|p| p.key == name && direction(p.direction) == port.direction)
                })
            };
            let connection_count = |port| {
                cables
                    .iter()
                    .filter(|c| {
                        [c.from, c.to]
                            .iter()
                            .any(|e| e.module == id && e.port == port)
                    })
                    .count()
            };
            for (name, port) in &named_ports {
                let count = connection_count(*port);
                tree.add(
                    &properties,
                    &format!("{properties}/{}", port.key()),
                    metadata(name, *port).map_or_else(
                        || format!("{}: {name} · Connections: {count}", port.caption()),
                        |p| {
                            format!(
                                "{} · {} · Connections: {count} — {}",
                                port.caption(),
                                p.name,
                                p.description
                            )
                        },
                    ),
                );
            }
            let ports: Vec<_> = named_ports.iter().map(|(_, p)| *p).collect();
            let frame = ModuleFrame::with_port_names(
                ui,
                (selection.clone(), format!("module-{}", id.key())),
                name,
                content,
                &ports,
                |port| connection_count(port) > 0,
                |port| {
                    named_ports.iter().find(|(_, p)| *p == port).map_or_else(
                        || port.caption(),
                        |(name, _)| {
                            metadata(name, port).map_or_else(
                                || {
                                    format!(
                                        "{} · {}",
                                        port.caption(),
                                        super::names::port_label(
                                            &node.definition,
                                            name,
                                            port.direction == PortDirection::Output
                                        )
                                    )
                                },
                                |p| {
                                    format!(
                                        "{} · {} — {}",
                                        port.caption(),
                                        p.short_name,
                                        p.description
                                    )
                                },
                            )
                        },
                    )
                },
            )?;
            children.push(Element::new(id.key(), frame));
            let position = if let Some(layout) = layouts.iter().find(|l| l.node == node.id) {
                Point::new(
                    24.0 + (layout.position.x.as_f32() - min_x) * 1.08,
                    24.0 + layout.position.y.as_f32() - min_y,
                )?
            } else {
                Point::new(24.0, 24.0)?
            };
            nodes.push(Node {
                id,
                title: name.to_owned(),
                position: Cell::new(position),
                ports,
                size: Cell::new(Size::ZERO),
            });
        }
        Ok(Self {
            memory: CanvasMemory::default(),
            sockets: addresses,
            song: Some(owner),
            _deliveries: deliveries,
            nodes,
            children,
            selection,
            selected: None,
            module_tree: TreeSource::new(tree),
            cables,
            active_row: None,
            view: ViewTransform::new(ViewScale::new(0.68)?, Point::new(0.0, 0.0)?),
            gesture: Gesture::Idle,
            place_project_cards: Cell::new(true),
        })
    }
}
