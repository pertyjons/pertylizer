//! Actual saved channel/master chains using the existing qualified Core effect laws.
use super::*;
use std::collections::{BTreeMap, BTreeSet};
use synth_engine_v2::{
    dynamics::{CompressorDetector, CompressorSettings},
    ir::GraphIrBuilder,
    quantities::{CutoffFrequency, DelayFeedback, DelayTime},
};

fn parameter<T, E>(
    node: NodeId,
    field: &'static str,
    value: std::result::Result<T, E>,
) -> Result<T> {
    value.map_err(|_| unsupported(node, field))
}
fn kind(node: &synth_project_v2::graph::GraphNode) -> Result<(IrNodeKind, Vec<&'static str>)> {
    Ok(match &node.definition {
        NodeDefinition::Distortion(fx) => {
            let drive = unit(fx.drive.as_normalized().as_f32())?;
            let tone = unit(fx.tone.as_normalized().as_f32())?;
            let mix = unit(fx.mix.as_normalized().as_f32())?;
            use synth_core::DistortionMode;
            let kind = match fx.mode {
                DistortionMode::SoftClip => IrNodeKind::Distortion { drive, tone, mix },
                DistortionMode::HardClip => IrNodeKind::HardClipDistortion { drive, tone, mix },
                DistortionMode::Tube => IrNodeKind::TubeDistortion { drive, tone, mix },
                DistortionMode::Foldback => IrNodeKind::FoldbackDistortion { drive, tone, mix },
                DistortionMode::VariableClip => IrNodeKind::VariableDistortion { drive, tone, mix },
                DistortionMode::Bitcrush => IrNodeKind::BitcrushDistortion {
                    drive,
                    tone,
                    mix,
                    bit_depth: parameter(
                        node.id,
                        "bit_depth",
                        synth_engine_v2::quantities::BitDepth::new(fx.bit_depth.as_f32()),
                    )?,
                },
            };
            let dormant = if fx.mode == DistortionMode::Bitcrush {
                Vec::new()
            } else {
                vec!["bit_depth"]
            };
            (kind, dormant)
        }
        NodeDefinition::Delay(fx) => {
            if fx.mode != synth_core::DelayMode::Mono {
                return Err(unsupported(node.id, "delay mode"));
            }
            if fx.tempo_sync {
                return Err(unsupported(node.id, "tempo_sync"));
            }
            let _retained_division = fx.sync_division.as_beat_division();
            (
                IrNodeKind::Delay {
                    time_left: parameter(
                        node.id,
                        "time_left",
                        DelayTime::new(fx.time_left.as_seconds().as_f32()),
                    )?,
                    time_right: parameter(
                        node.id,
                        "time_right",
                        DelayTime::new(fx.time_right.as_seconds().as_f32()),
                    )?,
                    feedback: parameter(
                        node.id,
                        "feedback",
                        DelayFeedback::new(fx.feedback.as_normalized().as_f32()),
                    )?,
                    mix: unit(fx.mix.as_normalized().as_f32())?,
                    tone: unit(fx.high_cut_position.as_normalized().as_f32())?,
                },
                vec!["sync_division"],
            )
        }
        NodeDefinition::Compressor(fx) => {
            let cutoff = fx.sidechain_filter.as_hertz().as_f32();
            let (detector, dormant) = if fx.sidechain_enabled {
                (
                    CompressorDetector::External {
                        cutoff: parameter(
                            node.id,
                            "sidechain_filter",
                            CutoffFrequency::new(cutoff),
                        )?,
                    },
                    Vec::new(),
                )
            } else {
                (CompressorDetector::Internal, vec!["sidechain_filter"])
            };
            let settings = parameter(
                node.id,
                "compressor settings",
                CompressorSettings::new(
                    fx.threshold.as_decibels(),
                    fx.ratio.as_ratio(),
                    fx.attack.as_milliseconds(),
                    fx.release.as_milliseconds(),
                    fx.makeup.as_decibels(),
                    unit(fx.mix.as_normalized().as_f32())?,
                    detector,
                ),
            )?;
            (IrNodeKind::Compressor { settings }, dormant)
        }
        _ => return Err(unsupported(node.id, "effect node kind")),
    })
}
fn count(values: &[usize]) -> Result<u32> {
    let total = values
        .iter()
        .try_fold(0_usize, |n, v| n.checked_add(*v))
        .ok_or(Fault::Overflow("effect source count"))?;
    u32::try_from(total).map_err(|_| Fault::Overflow("effect source count"))
}
pub(super) fn source_budget(
    snapshot: &ProjectSnapshot,
    instance: &InstrumentInstance,
    limits: &NativeLimits,
) -> Result<EdgeCount> {
    let voice = &instance.patch.graph;
    let channel = &instance.channel.inserts;
    let master = &snapshot.document().data().master.effects;
    let required = NodeCount::measured(count(&[
        voice.nodes.len(),
        channel.nodes.len(),
        master.nodes.len(),
    ])?);
    if required > limits.graph_nodes {
        return Err(Fault::Graph {
            required,
            limit: limits.graph_nodes,
        });
    }
    // Each ordered effect introduces one input edge in addition to the original
    // derived chain. Authored effect cables also count, even though unqualified.
    let extra = EdgeCount::measured(count(&[
        channel.edges.len(),
        master.edges.len(),
        channel.nodes.len(),
        master.nodes.len(),
    ])?);
    let required = EdgeCount::measured(count(&[
        voice.edges.len(),
        usize::try_from(extra.get()).map_err(|_| Fault::Overflow("effect edges"))?,
    ])?);
    if required > limits.graph_edges {
        return Err(Fault::GraphEdges {
            required,
            limit: limits.graph_edges,
        });
    }
    Ok(extra)
}
#[derive(Debug)]
struct ReadyEffect {
    source: NodeId,
    identity: LogicalNodeIdentity,
    kind: IrNodeKind,
}
#[derive(Debug)]
#[must_use]
pub(super) struct PreparedChain {
    effects: Vec<ReadyEffect>,
    scope: ExecutionScope,
    dormant: Vec<Disposition>,
}
impl PreparedChain {
    pub(super) fn prepare(
        graph: &GraphDefinition,
        order: &[NodeId],
        scope: ExecutionScope,
        ns: CoreNamespace,
    ) -> Result<Self> {
        if !graph.edges.is_empty() || graph.output.is_some() {
            return Err(unsupported(graph.id, "effect graph topology"));
        }
        let nodes: BTreeMap<_, _> = graph.nodes.iter().map(|node| (node.id, node)).collect();
        let unique: BTreeSet<_> = order.iter().copied().collect();
        if unique.len() != order.len() || unique != nodes.keys().copied().collect() {
            return Err(unsupported(graph.id, "effect order"));
        }
        let mut effects = Vec::new();
        let mut dormant = Vec::new();
        for id in order {
            let node = nodes
                .get(id)
                .ok_or_else(|| unsupported(*id, "effect binding"))?;
            let (kind, fields) = kind(node)?;
            dormant.extend(
                fields
                    .into_iter()
                    .map(|field| Disposition::DormantEffectField { node: *id, field }),
            );
            effects.push(ReadyEffect {
                source: *id,
                identity: checked(LogicalNodeIdentity::new(ns, id.as_u64()))?,
                kind,
            });
        }
        Ok(Self {
            effects,
            scope,
            dormant,
        })
    }
    pub(super) fn dispositions(&self) -> &[Disposition] {
        &self.dormant
    }
    pub(super) fn emit(
        &self,
        mut builder: GraphIrBuilder,
        mut previous: CoreNode,
        next: &mut u32,
        authored: &mut NativeBindings<NodeId, CoreNode>,
    ) -> Result<(GraphIrBuilder, CoreNode)> {
        for effect in &self.effects {
            let id = CoreNode::new(*next);
            *next = next
                .checked_add(1)
                .ok_or(Fault::Overflow("effect node address"))?;
            if authored.insert(effect.source, id)?.is_some() {
                return Err(unsupported(effect.source, "duplicate executable identity"));
            }
            builder = builder
                .logical_node(id, effect.identity, effect.kind, self.scope)
                .connect(
                    (previous, PortId::FIRST),
                    (id, PortId::FIRST),
                    SignalDomain::Audio,
                );
            previous = id;
        }
        Ok((builder, previous))
    }
}
