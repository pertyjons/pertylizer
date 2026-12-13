//! Stage 8 (ADR-0104): derived MacroSource nodes and canonical hosted/standalone Script lowering.
use super::*;
use synth_engine_v2::{
    controller::{ControllerKind, NoteSource},
    ir::{IrNodeKind, ParameterId, PortId, SignalDomain},
    quantities::{ChannelLayout, ParameterValue, SampleRate},
    script::{
        CanonicalScriptIdentity, PreparedScriptSource, ProjectSeed, ScriptBinding, ScriptChannel,
        ScriptIdentity, ScriptParameterHistory, ScriptParameterName, ScriptProgram, ScriptSource,
        ScriptStateId,
    },
};
use synth_project_v2::{
    choices::MacroSource,
    graph::{GraphDefinition, NodeDefinition},
    identity::NodeId,
    mod_matrix::ModulationSource,
    script_bindings::{
        ScriptAudioChannel, ScriptAudioLayout, ScriptBindingTarget, ScriptModuleInstance,
        ScriptModuleSelector, ScriptParameterRepresentation,
    },
    scripts::{ScriptDefinition, ScriptDomain, ScriptParameterId},
    values::ParameterKey,
};
use synth_script_v2::{AudioInputChannel, compile::SourceInput, symbols};

pub(super) const ALL_MACROS: [MacroSource; 6] = [
    MacroSource::Velocity,
    MacroSource::NoteNumber,
    MacroSource::PolyAftertouch,
    MacroSource::ModWheel,
    MacroSource::Aftertouch,
    MacroSource::PitchBend,
];

/// Conservative storage upper bounds for Stage 8 derived macro nodes and Scripts.
/// All fields are zero for patches without macros or Scripts, preserving existing exact quotes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[must_use]
pub(super) struct GraphStage8Counts {
    pub(super) hosted_scripts: usize,
    pub(super) standalone_scripts: usize,
    pub(super) macro_nodes: usize,
    pub(super) script_edges: usize,
    pub(super) fan_in_nodes: usize,
}
impl GraphStage8Counts {
    pub(super) const fn total_scripts(self) -> usize {
        self.hosted_scripts + self.standalone_scripts
    }
}

pub(super) fn counts(graph: &GraphDefinition) -> Result<GraphStage8Counts> {
    let mut hosted_scripts = 0_usize;
    let mut standalone_scripts = 0_usize;
    let mut seen_macros = [false; 6];
    for node in &graph.nodes {
        match &node.definition {
            NodeDefinition::Script(_) => {
                standalone_scripts = standalone_scripts.checked_add(1).ok_or(
                    source_storage::SourceStorageError::Layout("standalone scripts"),
                )?;
            }
            NodeDefinition::ModMatrix(matrix) => {
                for slot in matrix.slots() {
                    if slot.script.is_some() {
                        hosted_scripts = hosted_scripts
                            .checked_add(1)
                            .ok_or(source_storage::SourceStorageError::Layout("hosted scripts"))?;
                    } else if slot.enabled
                        && slot.destination.is_some()
                        && let Some(ModulationSource::Macro(macro_source)) = &slot.source
                    {
                        seen_macros[macro_index(*macro_source)] = true;
                    }
                }
            }
            _ => {}
        }
    }
    let total_scripts = hosted_scripts
        .checked_add(standalone_scripts)
        .ok_or(source_storage::SourceStorageError::Layout("total scripts"))?;
    let macro_nodes = if total_scripts > 0 {
        ALL_MACROS.len()
    } else {
        seen_macros.iter().filter(|&&used| used).count()
    };
    let script_edges = total_scripts
        .checked_mul(synth_script_v2::MAX_SOURCES)
        .ok_or(source_storage::SourceStorageError::Layout("script edges"))?;
    let mut fan_in_nodes = 0_usize;
    for (idx, edge) in graph.edges.iter().enumerate() {
        let earlier = graph.edges[..idx].iter().any(|prev| prev.to == edge.to);
        if earlier {
            continue;
        }
        if graph.edges[idx + 1..]
            .iter()
            .any(|later| later.to == edge.to)
        {
            fan_in_nodes = fan_in_nodes
                .checked_add(1)
                .ok_or(source_storage::SourceStorageError::Layout("fan-in nodes"))?;
        }
    }
    Ok(GraphStage8Counts {
        hosted_scripts,
        standalone_scripts,
        macro_nodes,
        script_edges,
        fan_in_nodes,
    })
}

pub(super) const fn macro_index(source: MacroSource) -> usize {
    match source {
        MacroSource::Velocity => 0,
        MacroSource::NoteNumber => 1,
        MacroSource::PolyAftertouch => 2,
        MacroSource::ModWheel => 3,
        MacroSource::Aftertouch => 4,
        MacroSource::PitchBend => 5,
    }
}

pub(super) const fn map_script_macro(source: symbols::Macro) -> MacroSource {
    match source {
        symbols::Macro::Velocity => MacroSource::Velocity,
        symbols::Macro::Note => MacroSource::NoteNumber,
        symbols::Macro::PolyAt => MacroSource::PolyAftertouch,
        symbols::Macro::ModWheel => MacroSource::ModWheel,
        symbols::Macro::Aftertouch => MacroSource::Aftertouch,
        symbols::Macro::PitchBend => MacroSource::PitchBend,
    }
}

pub(super) fn macro_role_kind_scope(
    owner: LogicalInstrumentIdentity,
    source: MacroSource,
) -> (DerivedNodeRole, IrNodeKind, ExecutionScope) {
    match source {
        MacroSource::Velocity => (
            DerivedNodeRole::InstrumentNoteSource {
                owner,
                source: NoteSource::Velocity,
            },
            IrNodeKind::NoteSource {
                kind: NoteSource::Velocity,
            },
            ExecutionScope::Voice,
        ),
        MacroSource::NoteNumber => (
            DerivedNodeRole::InstrumentNoteSource {
                owner,
                source: NoteSource::NoteNumber,
            },
            IrNodeKind::NoteSource {
                kind: NoteSource::NoteNumber,
            },
            ExecutionScope::Voice,
        ),
        MacroSource::PolyAftertouch => (
            DerivedNodeRole::InstrumentNoteSource {
                owner,
                source: NoteSource::Pressure,
            },
            IrNodeKind::NoteSource {
                kind: NoteSource::Pressure,
            },
            ExecutionScope::Voice,
        ),
        MacroSource::ModWheel => (
            DerivedNodeRole::InstrumentController {
                owner,
                kind: ControllerKind::ModWheel,
            },
            IrNodeKind::Controller {
                kind: ControllerKind::ModWheel,
            },
            ExecutionScope::Channel(ChannelTag::new(0)),
        ),
        MacroSource::Aftertouch => (
            DerivedNodeRole::InstrumentController {
                owner,
                kind: ControllerKind::Aftertouch,
            },
            IrNodeKind::Controller {
                kind: ControllerKind::Aftertouch,
            },
            ExecutionScope::Channel(ChannelTag::new(0)),
        ),
        MacroSource::PitchBend => (
            DerivedNodeRole::InstrumentController {
                owner,
                kind: ControllerKind::PitchBend,
            },
            IrNodeKind::Controller {
                kind: ControllerKind::PitchBend,
            },
            ExecutionScope::Channel(ChannelTag::new(0)),
        ),
    }
}

pub(super) fn validate_script_input_port(
    def: &ScriptDefinition,
    port: &str,
    domain: SignalDomain,
) -> bool {
    match def.domain() {
        ScriptDomain::Control => {
            domain == SignalDomain::Control && matches!(port, "in1" | "in2" | "in3" | "in4")
        }
        ScriptDomain::AudioMono => domain == SignalDomain::Audio && port == "in",
        ScriptDomain::AudioStereo => {
            domain == SignalDomain::Audio && matches!(port, "in" | "in_l" | "in_r")
        }
    }
}

pub(super) fn is_stereo_output_port(def: &NodeDefinition, port: &str) -> bool {
    match def {
        NodeDefinition::StereoOutput(_) => port == "out",
        NodeDefinition::Script(script) => {
            script.domain() == ScriptDomain::AudioStereo && port == "out"
        }
        _ => false,
    }
}

pub(super) fn is_prepass_signal_node(graph: &GraphDefinition, node_id: NodeId) -> bool {
    let Some(node) = graph.nodes.iter().find(|n| n.id == node_id) else {
        return false;
    };
    let kind_runs_ahead = matches!(
        node.definition,
        NodeDefinition::Lfo(_) | NodeDefinition::DriftGenerator(_)
    );
    kind_runs_ahead && !graph.edges.iter().any(|edge| edge.to.node == node_id)
}

pub(super) fn prepare_source(
    script_id: NodeId,
    def: &ScriptDefinition,
    rate: SampleRate,
) -> Result<PreparedScriptSource> {
    let prepared = match def.domain() {
        ScriptDomain::Control => PreparedScriptSource::control(def.source().as_str(), rate),
        ScriptDomain::AudioMono => {
            PreparedScriptSource::audio(def.source().as_str(), rate, ChannelLayout::Mono)
        }
        ScriptDomain::AudioStereo => {
            PreparedScriptSource::audio(def.source().as_str(), rate, ChannelLayout::Stereo)
        }
    };
    prepared.map_err(|diagnostics| Fault::ScriptCompilation {
        script: script_id,
        diagnostics,
    })
}

pub(super) struct ScriptGraph<'a> {
    pub snapshot: &'a ProjectSnapshot,
    pub graph: &'a GraphDefinition,
    pub active: &'a NativeSet<NodeId>,
    pub authored: &'a NativeBindings<NodeId, CoreNode>,
    pub macros: &'a [Option<CoreNode>; 6],
    pub script_input_sums: &'a [((NodeId, &'a str), CoreNode)],
}
pub(super) fn compile_script(
    context: ScriptGraph<'_>,
    script_id: NodeId,
    core_id: CoreNode,
    def: &ScriptDefinition,
    prepared: PreparedScriptSource,
) -> Result<(ScriptProgram, bool)> {
    let ScriptGraph {
        snapshot,
        graph,
        active,
        authored,
        macros,
        script_input_sums,
    } = context;
    let data = snapshot.document().data();
    let seed = data
        .seed
        .ok_or_else(|| unsupported(script_id, "missing project seed"))?;
    let ns = namespace(snapshot);
    let logical = checked(LogicalNodeIdentity::new(ns, script_id.as_u64()))?;
    let canonical = CanonicalScriptIdentity::new(logical, ScriptStateId::new(def.state().as_u64()))
        .map_err(|_| unsupported(script_id, "script canonical identity"))?;
    let rows = def
        .parameters()
        .entries()
        .iter()
        .map(|entry| {
            Ok((
                ScriptParameterName::try_from(entry.name.as_str().to_owned())
                    .map_err(|_| unsupported(script_id, "script parameter name"))?,
                ParameterId::new(entry.id.as_u16()),
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    let next = def
        .parameters()
        .next()
        .map(|id| ParameterId::new(id.as_u16()));
    let history = ScriptParameterHistory::new(next, rows)
        .map_err(|_| unsupported(script_id, "script parameter history"))?;
    let mut identity = ScriptIdentity::new_canonical_with_history(
        core_id,
        canonical,
        ProjectSeed::new(seed.as_u64()),
        history,
    );

    let core = |id: NodeId| {
        authored
            .get(&id)
            .copied()
            .ok_or_else(|| unsupported(script_id, "script binding target"))
    };

    let mut reads_only_prepass = def.domain() == ScriptDomain::Control;
    let mut bindings = Vec::new();
    for input in prepared.inputs() {
        match input {
            SourceInput::Context(
                symbols::Context::Sr | symbols::Context::Cr | symbols::Context::FirstSample,
            )
            | SourceInput::LocalParam(_) => {}
            SourceInput::Macro(m) => {
                let macro_source = map_script_macro(*m);
                let macro_core = macros[macro_index(macro_source)]
                    .ok_or_else(|| unsupported(script_id, "script macro binding"))?;
                bindings.push(ScriptBinding {
                    input: input.clone(),
                    source: ScriptSource::Signal {
                        node: macro_core,
                        port: PortId::FIRST,
                    },
                });
            }
            SourceInput::ControlIn(index) => {
                let port_name = match index {
                    0 => "in1",
                    1 => "in2",
                    2 => "in3",
                    3 => "in4",
                    _ => return Err(unsupported(script_id, "script control input")),
                };
                let source = if let Some(&(_, sum_id)) = script_input_sums
                    .iter()
                    .find(|&&((node, port), _)| node == script_id && port == port_name)
                {
                    reads_only_prepass = false;
                    ScriptSource::Signal {
                        node: sum_id,
                        port: PortId::FIRST,
                    }
                } else {
                    let mut matching = graph.edges.iter().filter(|e| {
                        active.contains(&e.from.node)
                            && e.to.node == script_id
                            && e.to.port.as_str() == port_name
                    });
                    if let Some(edge) = matching.next() {
                        if matching.next().is_some() {
                            return Err(unsupported(script_id, "duplicate script input cable"));
                        }
                        let src_node = graph
                            .nodes
                            .iter()
                            .find(|n| n.id == edge.from.node)
                            .ok_or_else(|| unsupported(script_id, "script control input source"))?;
                        let outlet = authored_outlet(&src_node.definition, edge.from.port.as_str())
                            .ok_or_else(|| unsupported(script_id, "script control input port"))?;
                        if !is_prepass_signal_node(graph, src_node.id) {
                            reads_only_prepass = false;
                        }
                        ScriptSource::Signal {
                            node: core(src_node.id)?,
                            port: outlet,
                        }
                    } else {
                        ScriptSource::Constant(ParameterValue::ZERO)
                    }
                };
                bindings.push(ScriptBinding {
                    input: input.clone(),
                    source,
                });
            }
            SourceInput::AudioIn(channel) => {
                reads_only_prepass = false;
                let find_sum = |port: &str| {
                    script_input_sums
                        .iter()
                        .find(|&&((node, p), _)| node == script_id && p == port)
                        .map(|&(_, sum_id)| sum_id)
                };
                let find_single_edge =
                    |port: &str| -> Result<Option<&synth_project_v2::graph::GraphEdge>> {
                        let mut matching = graph.edges.iter().filter(|e| {
                            active.contains(&e.from.node)
                                && e.to.node == script_id
                                && e.to.port.as_str() == port
                        });
                        let first = matching.next();
                        if first.is_some() && matching.next().is_some() {
                            return Err(unsupported(script_id, "duplicate script input cable"));
                        }
                        Ok(first)
                    };
                let (port_primary, preferred_channel) = match channel {
                    AudioInputChannel::Left => ("in_l", ScriptChannel::Left),
                    AudioInputChannel::Right => ("in_r", ScriptChannel::Right),
                };
                let source = if let Some(sum_id) = find_sum(port_primary).or_else(|| find_sum("in"))
                {
                    ScriptSource::AudioSignal {
                        node: sum_id,
                        port: PortId::FIRST,
                        layout: ChannelLayout::Mono,
                        channel: ScriptChannel::Left,
                    }
                } else {
                    let edge = match find_single_edge(port_primary)? {
                        Some(edge) => Some(edge),
                        None => find_single_edge("in")?,
                    };
                    if let Some(edge) = edge {
                        let src_node = graph
                            .nodes
                            .iter()
                            .find(|n| n.id == edge.from.node)
                            .ok_or_else(|| unsupported(script_id, "script audio input source"))?;
                        let outlet = authored_outlet(&src_node.definition, edge.from.port.as_str())
                            .ok_or_else(|| unsupported(script_id, "script audio input port"))?;
                        let stereo =
                            is_stereo_output_port(&src_node.definition, edge.from.port.as_str());
                        let (layout, ch) = if stereo {
                            (ChannelLayout::Stereo, preferred_channel)
                        } else {
                            (ChannelLayout::Mono, ScriptChannel::Left)
                        };
                        ScriptSource::AudioSignal {
                            node: core(src_node.id)?,
                            port: outlet,
                            layout,
                            channel: ch,
                        }
                    } else {
                        ScriptSource::Constant(ParameterValue::ZERO)
                    }
                };
                bindings.push(ScriptBinding {
                    input: input.clone(),
                    source,
                });
            }
            SourceInput::Module {
                module,
                instance,
                member,
            } => {
                let selector = ScriptModuleSelector::new(
                    ParameterKey::try_from(module.clone())
                        .map_err(|_| unsupported(script_id, "script binding selector"))?,
                    ScriptModuleInstance::new(*instance),
                    ParameterKey::try_from(member.clone())
                        .map_err(|_| unsupported(script_id, "script binding selector"))?,
                )
                .map_err(|_| unsupported(script_id, "script binding selector"))?;
                let target = def
                    .bindings()
                    .rows()
                    .iter()
                    .find(|row| row.selector == selector)
                    .map(|row| &row.target)
                    .ok_or_else(|| unsupported(script_id, "script binding"))?;
                let source =
                    match target {
                        ScriptBindingTarget::Signal { node, port } => {
                            let src_node =
                                graph.nodes.iter().find(|n| n.id == *node).ok_or_else(|| {
                                    unsupported(script_id, "script binding target")
                                })?;
                            let outlet = modulation_outlet(&src_node.definition, port.as_str())
                                .ok_or_else(|| unsupported(script_id, "script binding port"))?;
                            if !is_prepass_signal_node(graph, src_node.id) {
                                reads_only_prepass = false;
                            }
                            ScriptSource::Signal {
                                node: core(*node)?,
                                port: outlet,
                            }
                        }
                        ScriptBindingTarget::AudioSignal {
                            node,
                            port,
                            layout,
                            channel,
                        } => {
                            reads_only_prepass = false;
                            let src_node =
                                graph.nodes.iter().find(|n| n.id == *node).ok_or_else(|| {
                                    unsupported(script_id, "script binding target")
                                })?;
                            let outlet = authored_outlet(&src_node.definition, port.as_str())
                                .ok_or_else(|| unsupported(script_id, "script binding port"))?;
                            let core_layout = match layout {
                                ScriptAudioLayout::Mono => ChannelLayout::Mono,
                                ScriptAudioLayout::Stereo => ChannelLayout::Stereo,
                            };
                            let core_channel = match channel {
                                ScriptAudioChannel::Mono | ScriptAudioChannel::Left => {
                                    ScriptChannel::Left
                                }
                                ScriptAudioChannel::Right => ScriptChannel::Right,
                            };
                            ScriptSource::AudioSignal {
                                node: core(*node)?,
                                port: outlet,
                                layout: core_layout,
                                channel: core_channel,
                            }
                        }
                        ScriptBindingTarget::Parameter {
                            address,
                            layer,
                            representation,
                        } => {
                            if *representation != ScriptParameterRepresentation::Physical {
                                return Err(unsupported(
                                    script_id,
                                    "normalized descriptor script parameter",
                                ));
                            }
                            let (parameter, _, _) = modulation::resolve_parameter_target(
                                graph,
                                address.node(),
                                &address.selector(),
                                script_id,
                            )
                            .map_err(|_| unsupported(script_id, "script binding parameter"))?;
                            ScriptSource::Parameter {
                                node: core(address.node())?,
                                parameter,
                                read: modulation::map_parameter_layer(*layer),
                            }
                        }
                        ScriptBindingTarget::Constant(constant) => {
                            ScriptSource::Constant(checked(ParameterValue::new(constant.as_f32()))?)
                        }
                    };
                bindings.push(ScriptBinding {
                    input: input.clone(),
                    source,
                });
            }
            _ => return Err(unsupported(script_id, "script source input")),
        }
    }

    let program = prepared
        .bind(&mut identity, &bindings)
        .map_err(|diagnostics| Fault::ScriptCompilation {
            script: script_id,
            diagnostics,
        })?;
    let values = program
        .parameters()
        .iter()
        .filter_map(|parameter| {
            def.parameter_state()
                .value(ScriptParameterId::new(parameter.id.as_raw()))
                .map(|value| {
                    ParameterValue::new(value.as_f32())
                        .map(|value| (parameter.id, value))
                        .map_err(|_| unsupported(script_id, "script initial value"))
                })
        })
        .collect::<Result<Vec<_>>>()?;
    let program = program
        .with_initial_values(&values)
        .map_err(|_| unsupported(script_id, "script initial value"))?;
    Ok((program, reads_only_prepass))
}

/// Resolves a control/modulation outlet port, including virtual Mod Matrix / Script
/// outputs (`KineticModulator` `vel` / `acc`) that are not physical patch sockets.
pub(super) fn modulation_outlet(def: &NodeDefinition, name: &str) -> Option<PortId> {
    match (def, name) {
        (NodeDefinition::KineticModulator(_), "vel") => Some(PortId::new(1)),
        (NodeDefinition::KineticModulator(_), "acc") => Some(PortId::new(2)),
        _ => authored_outlet(def, name),
    }
}
