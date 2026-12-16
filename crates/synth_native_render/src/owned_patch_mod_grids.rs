//! Lower general project Mod Grids (Global and Track scope) into the unified project IR.
use super::*;
use synth_engine_v2::{
    controller::ControllerKind,
    ir::{
        IrNodeKind, ModulationDepth, ModulationTiming, ModulationUnit, TransportClockSource,
        parameters,
    },
};
use synth_project_v2::{
    authoring::recording::RuntimeBytes,
    automation::{AbsoluteTarget, TargetOwner},
    document::{AudioTap, AudioTapOwner, TapPosition, Track},
    graph::{GraphNode, NodeDefinition},
    identity::{BusId, ChannelId, NodeId, TrackId},
    mod_grid::{
        ModCombine, ModGridAudioTap, ModGridConfig, ModGridDefinition, ModGridScope, ModGridTarget,
        ModTransportSource,
    },
    parameter_reference::ParameterSelector,
    timeline::{MixParameter, RelativeTarget},
};

/// Returns `true` when `snapshot` has Mod Grids that require general runtime lowering
/// (i.e. anything other than empty or the exact closed static `Macro -> Master.volume` fold
/// without concurrent master-volume automation).
pub(super) fn has_general_mod_grids(snapshot: &ProjectSnapshot) -> bool {
    let data = snapshot.document().data();
    if data.mod_grids.is_empty() {
        return false;
    }
    !is_static_master_shape(snapshot) || automation::automates_master_volume(snapshot)
}

/// Returns `true` when general Mod Grid lowering targets `Master.volume` at runtime and
/// therefore requires the linear-additive clamped `MasterGain` stage matching the static fold.
pub(super) fn targets_master_volume_runtime(snapshot: &ProjectSnapshot) -> bool {
    if !has_general_mod_grids(snapshot) {
        return false;
    }
    let data = snapshot.document().data();
    data.mod_grids.iter().any(|grid| {
        grid.data().nodes.iter().any(|node| {
            matches!(
                &node.config,
                ModGridConfig::Target {
                    target: ModGridTarget::Absolute(AbsoluteTarget {
                        owner: TargetOwner::Bus(bus),
                        parameter: ParameterSelector::Native(key),
                    }),
                    ..
                } if *bus == data.master.id && key.as_str() == "volume"
            )
        })
    })
}

fn track_shares_instrument(snapshot: &ProjectSnapshot, track_id: TrackId) -> bool {
    let data = snapshot.document().data();
    let Some(inst_id) = data.tracks.iter().find_map(|t| match t {
        Track::Instrument(it) if it.id == track_id => it.instrument,
        _ => None,
    }) else {
        return false;
    };
    data.tracks
        .iter()
        .filter(|t| matches!(t, Track::Instrument(it) if it.instrument == Some(inst_id)))
        .count()
        > 1
}

/// Exact structural check for the closed single-grid `Macro -> Master.volume` constant fold.
pub(super) fn is_static_master_shape(snapshot: &ProjectSnapshot) -> bool {
    let data = snapshot.document().data();
    if data.mod_grids.len() != 1 {
        return false;
    }
    let grid = data.mod_grids[0].data();
    if grid.scope != ModGridScope::Global
        || !grid.assigned_tracks.is_empty()
        || grid.nodes.len() != 2
        || grid.edges.len() != 1
    {
        return false;
    }
    let mut macro_id = None;
    let mut target_id = None;
    for node in &grid.nodes {
        match &node.config {
            ModGridConfig::Macro { .. } if macro_id.is_none() => macro_id = Some(node.id),
            ModGridConfig::Target {
                target:
                    ModGridTarget::Absolute(AbsoluteTarget {
                        owner: TargetOwner::Bus(bus),
                        parameter: ParameterSelector::Native(key),
                    }),
                combine: ModCombine::Add,
                ..
            } if *bus == data.master.id && key.as_str() == "volume" && target_id.is_none() => {
                target_id = Some(node.id);
            }
            _ => return false,
        }
    }
    let (Some(m), Some(t)) = (macro_id, target_id) else {
        return false;
    };
    let edge = &grid.edges[0];
    edge.from.node == m
        && edge.from.port.as_str() == "out"
        && edge.to.node == t
        && edge.to.port.as_str() == "in"
}

fn refuse(snapshot: &ProjectSnapshot) -> Fault {
    Fault::Project {
        namespace: snapshot.document().data().allocation.namespace(),
        field: "Mod Grid execution",
    }
}

#[derive(Clone, Copy)]
pub(super) struct ModGridQuote {
    pub(super) nodes: usize,
    pub(super) edges: usize,
    pub(super) modulations: usize,
    pub(super) max_grid_nodes: usize,
    pub(super) max_resolved_targets: usize,
    pub(super) scratch_bytes: RuntimeBytes,
}

impl Default for ModGridQuote {
    fn default() -> Self {
        Self {
            nodes: 0,
            edges: 0,
            modulations: 0,
            max_grid_nodes: 0,
            max_resolved_targets: 0,
            scratch_bytes: RuntimeBytes::new(0),
        }
    }
}

enum GridInvocations<'a> {
    Global(std::iter::Once<Option<TrackId>>),
    Track(std::slice::Iter<'a, TrackId>),
}

impl Iterator for GridInvocations<'_> {
    type Item = Option<TrackId>;
    fn next(&mut self) -> Option<Self::Item> {
        match self {
            Self::Global(iter) => iter.next(),
            Self::Track(iter) => iter.next().copied().map(Some),
        }
    }
}

fn invocations(grid: &ModGridDefinition) -> GridInvocations<'_> {
    let c = grid.data();
    match c.scope {
        ModGridScope::Global => GridInvocations::Global(std::iter::once(None)),
        ModGridScope::Track => GridInvocations::Track(c.assigned_tracks.iter()),
    }
}

fn lower_module_kind(
    snapshot: &ProjectSnapshot,
    definition: &NodeDefinition,
    seed: Option<synth_project_v2::mod_grid::ModModuleSeed>,
    node_id: NodeId,
) -> Result<IrNodeKind> {
    if !matches!(
        definition,
        NodeDefinition::Lfo(_)
            | NodeDefinition::EnvelopeFollower(_)
            | NodeDefinition::Euclidean(_)
            | NodeDefinition::RandomGates(_)
            | NodeDefinition::TuringMachine(_)
            | NodeDefinition::KineticModulator(_)
    ) {
        return Err(refuse(snapshot));
    }
    let data = snapshot.document().data();
    let synth_node = GraphNode {
        id: node_id,
        description: String::new(),
        definition: definition.clone(),
    };
    let mut kind =
        native_kinds::kind(&synth_node, Some(&data.transport))?.ok_or_else(|| refuse(snapshot))?;
    match &mut kind {
        IrNodeKind::Lfo { seed: ir_seed, .. } => {
            if let Some(seed) = seed {
                *ir_seed = Some(synth_engine_v2::ir::LfoSeed::from_identity(seed.as_u64()));
            }
        }
        IrNodeKind::Euclidean { settings } => {
            settings.tempo = clock_tempo(&data.transport, node_id)?;
        }
        IrNodeKind::RandomGates { settings } => {
            settings.tempo = clock_tempo(&data.transport, node_id)?;
            if let Some(seed) = seed {
                settings.seed =
                    synth_engine_v2::voice::VoiceNoiseSeed::from_identity(seed.as_u64());
            }
        }
        IrNodeKind::TuringMachine { settings } => {
            if seed.is_some() {
                return Err(refuse(snapshot));
            }
            settings.tempo = clock_tempo(&data.transport, node_id)?;
        }
        _ => {}
    }
    Ok(kind)
}

fn module_outlet(config: &ModGridConfig, port: &str) -> Option<(PortId, SignalDomain)> {
    match config {
        ModGridConfig::Macro { .. }
        | ModGridConfig::Transport { .. }
        | ModGridConfig::MidiCc { .. }
        | ModGridConfig::AudioTap { .. } => {
            (port == "out").then_some((PortId::FIRST, SignalDomain::Control))
        }
        ModGridConfig::Module { definition, .. } => match (definition.as_ref(), port) {
            (NodeDefinition::Lfo(_), "out")
            | (NodeDefinition::EnvelopeFollower(_), "out")
            | (NodeDefinition::KineticModulator(_), "out") => {
                Some((PortId::FIRST, SignalDomain::Control))
            }
            (NodeDefinition::Euclidean(_), "gate") | (NodeDefinition::RandomGates(_), "gate") => {
                Some((PortId::FIRST, SignalDomain::Control))
            }
            (NodeDefinition::Euclidean(_), "accent") | (NodeDefinition::RandomGates(_), "cv") => {
                Some((PortId::new(1), SignalDomain::Control))
            }
            (NodeDefinition::TuringMachine(_), "pitch") => {
                Some((PortId::FIRST, SignalDomain::Control))
            }
            (NodeDefinition::TuringMachine(_), "gate") => {
                Some((PortId::new(1), SignalDomain::Control))
            }
            _ => None,
        },
        ModGridConfig::Target { .. } => None,
    }
}

fn module_inlet(config: &ModGridConfig, port: &str) -> Option<(PortId, SignalDomain)> {
    match config {
        ModGridConfig::Module { definition, .. } => match (definition.as_ref(), port) {
            (NodeDefinition::Lfo(_), "retrigger") => Some((PortId::FIRST, SignalDomain::Control)),
            (NodeDefinition::Lfo(_), "rate_cv") => Some((PortId::new(1), SignalDomain::Control)),
            (
                NodeDefinition::Euclidean(_)
                | NodeDefinition::RandomGates(_)
                | NodeDefinition::TuringMachine(_),
                "clock",
            ) => Some((PortId::FIRST, SignalDomain::Control)),
            (NodeDefinition::KineticModulator(_), "trigger") => {
                Some((PortId::FIRST, SignalDomain::Control))
            }
            (NodeDefinition::KineticModulator(_), "duration_cv") => {
                Some((PortId::new(1), SignalDomain::Control))
            }
            (NodeDefinition::EnvelopeFollower(_), "in") => {
                Some((PortId::FIRST, SignalDomain::Audio))
            }
            _ => None,
        },
        _ => None,
    }
}

fn resolve_transport_bar_beats(
    snapshot: &ProjectSnapshot,
    source: ModTransportSource,
) -> Result<synth_engine_v2::ir::BarBeats> {
    if !matches!(source, ModTransportSource::BarPhase) {
        return Ok(synth_engine_v2::ir::BarBeats::FOUR_FOUR);
    }
    let transport = &snapshot.document().data().transport;
    if !transport.meter_changes.is_empty() {
        return Err(refuse(snapshot));
    }
    let num = f64::from(transport.default_meter.numerator.as_u16());
    let den = f64::from(transport.default_meter.denominator.as_u16());
    checked(synth_engine_v2::ir::BarBeats::new(num * 4.0 / den))
}

fn find_authored_node(snapshot: &ProjectSnapshot, id: NodeId) -> Option<&GraphNode> {
    let data = snapshot.document().data();
    for inst in &data.instruments {
        if let Some(n) = inst.patch.graph.nodes.iter().find(|n| n.id == id) {
            return Some(n);
        }
        if let Some(n) = inst.channel.inserts.nodes.iter().find(|n| n.id == id) {
            return Some(n);
        }
    }
    for bus in &data.returns {
        if let Some(n) = bus.effects.nodes.iter().find(|n| n.id == id) {
            return Some(n);
        }
    }
    data.master.effects.nodes.iter().find(|n| n.id == id)
}

fn target_slot_count(
    snapshot: &ProjectSnapshot,
    target: &ModGridTarget,
    assigned_track: Option<TrackId>,
) -> Result<usize> {
    let data = snapshot.document().data();
    match target {
        ModGridTarget::Absolute(abs) => match &abs.owner {
            TargetOwner::Channel(ch_id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                if !matches!(key.as_str(), "volume" | "pan" | "mute") {
                    return Err(refuse(snapshot));
                }
                let is_mute = key.as_str() == "mute";
                let mut count = 1usize;
                if let Some(inst) = data.instruments.iter().find(|i| i.channel.id == *ch_id) {
                    for t in &data.tracks {
                        if let Track::Instrument(it) = t
                            && it.instrument == Some(inst.id)
                        {
                            count += it
                                .sends
                                .iter()
                                .filter(|s| !s.pre_fader && (!is_mute || s.enabled))
                                .count();
                        }
                    }
                }
                Ok(count)
            }
            TargetOwner::Bus(bus_id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                if *bus_id == data.master.id {
                    if key.as_str() != "volume" {
                        return Err(refuse(snapshot));
                    }
                    let base = data.master.volume.as_gain().as_f32();
                    if !(0.0..=2.0).contains(&base) {
                        return Err(refuse(snapshot));
                    }
                } else if !matches!(key.as_str(), "volume" | "pan" | "mute") {
                    return Err(refuse(snapshot));
                }
                Ok(1)
            }
            TargetOwner::Track(track_id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                if !matches!(key.as_str(), "volume" | "pan" | "mute")
                    || track_shares_instrument(snapshot, *track_id)
                {
                    return Err(refuse(snapshot));
                }
                Ok(1)
            }
            TargetOwner::Instance(_) | TargetOwner::Patch(_) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                if !matches!(key.as_str(), "trim" | "volume") {
                    return Err(refuse(snapshot));
                }
                Ok(1)
            }
            TargetOwner::Node(node_id) => {
                let node =
                    find_authored_node(snapshot, *node_id).ok_or_else(|| refuse(snapshot))?;
                let _ = node_mod_spec(snapshot, node, &abs.parameter)?;
                Ok(1)
            }
        },
        ModGridTarget::Relative(rel) => match rel {
            RelativeTarget::ThisTrackPerformanceMix(_) => {
                let track_id = assigned_track.ok_or_else(|| refuse(snapshot))?;
                if track_shares_instrument(snapshot, track_id) {
                    return Err(refuse(snapshot));
                }
                Ok(1)
            }
            _ => Err(refuse(snapshot)),
        },
    }
}

fn node_mod_spec(
    snapshot: &ProjectSnapshot,
    node: &GraphNode,
    selector: &ParameterSelector,
) -> Result<(synth_engine_v2::ir::ParameterId, ModulationUnit, f32)> {
    if let NodeDefinition::Script(script) = &node.definition {
        let ParameterSelector::Script(id) = selector else {
            return Err(refuse(snapshot));
        };
        if !script.parameters().entries().iter().any(|e| e.id == *id) {
            return Err(refuse(snapshot));
        }
        return Ok((
            synth_engine_v2::ir::ParameterId::new(id.as_u16()),
            ModulationUnit::Physical,
            1.0,
        ));
    }
    let ParameterSelector::Native(key) = selector else {
        return Err(refuse(snapshot));
    };
    Ok(match (&node.definition, key.as_str()) {
        (NodeDefinition::Filter(_), "cutoff") => {
            (parameters::FILTER_CUTOFF, ModulationUnit::Semitones, 48.0)
        }
        (NodeDefinition::Filter(_), "resonance") => (
            parameters::FILTER_RESONANCE,
            ModulationUnit::Normalized,
            1.0,
        ),
        (NodeDefinition::Oscillator(_), "level") => {
            (parameters::OSCILLATOR_LEVEL, ModulationUnit::Physical, 1.0)
        }
        (NodeDefinition::Amplifier(_), "level") => (
            parameters::VOICE_AMPLIFIER_LEVEL,
            ModulationUnit::Decibels,
            24.0,
        ),
        (NodeDefinition::Amplifier(_), "pan") => (
            parameters::VOICE_AMPLIFIER_PAN,
            ModulationUnit::Bipolar,
            1.0,
        ),
        (NodeDefinition::Lfo(_), "rate") => (
            parameters::LFO_RATE,
            ModulationUnit::Semitones,
            modulation::LFO_RATE_MOD_SEMITONES,
        ),
        (NodeDefinition::Lfo(_), "depth") => {
            (parameters::LFO_DEPTH, ModulationUnit::Normalized, 1.0)
        }
        (NodeDefinition::Envelope(_), "attack") => {
            (parameters::ENVELOPE_ATTACK, ModulationUnit::Physical, 1.0)
        }
        (NodeDefinition::Envelope(_), "decay") => {
            (parameters::ENVELOPE_DECAY, ModulationUnit::Physical, 1.0)
        }
        (NodeDefinition::Envelope(_), "sustain") => (
            parameters::ENVELOPE_SUSTAIN,
            ModulationUnit::Normalized,
            1.0,
        ),
        (NodeDefinition::Envelope(_), "release") => {
            (parameters::ENVELOPE_RELEASE, ModulationUnit::Physical, 1.0)
        }
        (NodeDefinition::Envelope(_), "velocity_sensitivity") => (
            parameters::ENVELOPE_VELOCITY_SENSITIVITY,
            ModulationUnit::Normalized,
            1.0,
        ),
        (NodeDefinition::Sampler(_), "level") => {
            (parameters::SAMPLER_LEVEL, ModulationUnit::Decibels, 24.0)
        }
        (NodeDefinition::Sampler(_), "velocity_sensitivity") => (
            parameters::SAMPLER_VELOCITY_SENSITIVITY,
            ModulationUnit::Normalized,
            1.0,
        ),
        (NodeDefinition::Distortion(_), "drive") => (
            parameters::DISTORTION_DRIVE,
            ModulationUnit::Normalized,
            1.0,
        ),
        (NodeDefinition::Distortion(_), "tone") => {
            (parameters::DISTORTION_TONE, ModulationUnit::Normalized, 1.0)
        }
        (NodeDefinition::Distortion(_), "mix") => {
            (parameters::DISTORTION_MIX, ModulationUnit::Normalized, 1.0)
        }
        (NodeDefinition::Delay(_), "time_left") => {
            (parameters::DELAY_TIME_LEFT, ModulationUnit::Physical, 1.0)
        }
        (NodeDefinition::Delay(_), "time_right") => {
            (parameters::DELAY_TIME_RIGHT, ModulationUnit::Physical, 1.0)
        }
        (NodeDefinition::Delay(_), "feedback") => {
            (parameters::DELAY_FEEDBACK, ModulationUnit::Normalized, 1.0)
        }
        (NodeDefinition::Delay(_), "mix") => {
            (parameters::DELAY_MIX, ModulationUnit::Normalized, 1.0)
        }
        (NodeDefinition::Delay(_), "high_cut_position" | "tone") => {
            (parameters::DELAY_TONE, ModulationUnit::Normalized, 1.0)
        }
        (NodeDefinition::SpectralBlur(_), "freeze") => (
            parameters::SPECTRAL_BLUR_FREEZE,
            ModulationUnit::Boolean,
            1.0,
        ),
        (NodeDefinition::GranularFx(_), "freeze") => {
            (parameters::GRANULAR_FX_FREEZE, ModulationUnit::Boolean, 1.0)
        }
        _ => return Err(refuse(snapshot)),
    })
}

pub(super) fn quote(snapshot: &ProjectSnapshot) -> Result<ModGridQuote> {
    if !has_general_mod_grids(snapshot) {
        return Ok(ModGridQuote::default());
    }
    let data = snapshot.document().data();
    let mut out = ModGridQuote::default();
    for grid in &data.mod_grids {
        let candidate = grid.data();
        for assigned_track in invocations(grid) {
            out.max_grid_nodes = out.max_grid_nodes.max(candidate.nodes.len());
            for node in &candidate.nodes {
                match &node.config {
                    ModGridConfig::Macro { .. } => {
                        out.nodes = out
                            .nodes
                            .checked_add(1)
                            .ok_or(Fault::Overflow("mod grid nodes"))?;
                    }
                    ModGridConfig::Transport { source } => {
                        let _ = resolve_transport_bar_beats(snapshot, *source)?;
                        out.nodes = out
                            .nodes
                            .checked_add(1)
                            .ok_or(Fault::Overflow("mod grid nodes"))?;
                    }
                    ModGridConfig::MidiCc { channel, .. } => {
                        if !matches!(
                            channel.effective(),
                            synth_project_v2::document::MidiChannelSelection::Omni {}
                        ) {
                            return Err(refuse(snapshot));
                        }
                        out.nodes = out
                            .nodes
                            .checked_add(1)
                            .ok_or(Fault::Overflow("mod grid nodes"))?;
                    }
                    ModGridConfig::AudioTap { .. } => {
                        // StereoToMono downmix + EnvelopeFollower = 2 nodes, 2 audio edges.
                        out.nodes = out
                            .nodes
                            .checked_add(2)
                            .ok_or(Fault::Overflow("mod grid nodes"))?;
                        out.edges = out
                            .edges
                            .checked_add(2)
                            .ok_or(Fault::Overflow("mod grid edges"))?;
                    }
                    ModGridConfig::Module { definition, seed } => {
                        let _ = lower_module_kind(snapshot, definition, *seed, node.id)?;
                        out.nodes = out
                            .nodes
                            .checked_add(1)
                            .ok_or(Fault::Overflow("mod grid nodes"))?;
                    }
                    ModGridConfig::Target {
                        target,
                        combine: ModCombine::Add,
                        ..
                    } => {
                        let _ = target_slot_count(snapshot, target, assigned_track)?;
                    }
                }
            }
            for edge in &candidate.edges {
                let src = candidate
                    .nodes
                    .iter()
                    .find(|n| n.id == edge.from.node)
                    .ok_or_else(|| refuse(snapshot))?;
                let dst = candidate
                    .nodes
                    .iter()
                    .find(|n| n.id == edge.to.node)
                    .ok_or_else(|| refuse(snapshot))?;
                let _ = module_outlet(&src.config, edge.from.port.as_str())
                    .ok_or_else(|| refuse(snapshot))?;
                match &dst.config {
                    ModGridConfig::Target { target, .. } => {
                        if edge.to.port.as_str() != "in" {
                            return Err(refuse(snapshot));
                        }
                        let slots = target_slot_count(snapshot, target, assigned_track)?;
                        out.max_resolved_targets = out.max_resolved_targets.max(slots);
                        out.modulations = out
                            .modulations
                            .checked_add(slots)
                            .ok_or(Fault::Overflow("mod grid modulations"))?;
                    }
                    _ => {
                        let _ = module_inlet(&dst.config, edge.to.port.as_str())
                            .ok_or_else(|| refuse(snapshot))?;
                        out.edges = out
                            .edges
                            .checked_add(1)
                            .ok_or(Fault::Overflow("mod grid edges"))?;
                    }
                }
            }
        }
    }
    let local_nodes_bytes = source_storage::bytes::<(NodeId, CoreNode, bool)>(
        source_storage::SourceStorageEntries::new(out.max_grid_nodes),
        "mod grid local nodes",
    )?;
    let tap_nodes_bytes = source_storage::bytes::<NodeId>(
        source_storage::SourceStorageEntries::new(out.max_grid_nodes),
        "mod grid audio tap reachability",
    )?;
    let targets_bytes = source_storage::bytes::<ResolvedTargetEntry>(
        source_storage::SourceStorageEntries::new(out.max_resolved_targets),
        "mod grid resolved targets",
    )?;
    out.scratch_bytes = source_storage::add(
        source_storage::add(local_nodes_bytes, tap_nodes_bytes)?,
        targets_bytes,
    )?;
    Ok(out)
}

fn resolve_audio_tap(
    snapshot: &ProjectSnapshot,
    source: &ModGridAudioTap,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
) -> Result<CoreNode> {
    let data = snapshot.document().data();
    let ns = namespace(snapshot);
    let tap = match source {
        ModGridAudioTap::TrackSourceChannel { track, position } => {
            let inst_id = data
                .tracks
                .iter()
                .find_map(|t| match t {
                    Track::Instrument(it) if it.id == *track => it.instrument,
                    _ => None,
                })
                .ok_or_else(|| refuse(snapshot))?;
            let inst = data
                .instruments
                .iter()
                .find(|i| i.id == inst_id)
                .ok_or_else(|| refuse(snapshot))?;
            AudioTap {
                owner: AudioTapOwner::Channel(inst.channel.id),
                position: *position,
            }
        }
        ModGridAudioTap::Point(tap) => *tap,
    };
    match tap.owner {
        AudioTapOwner::Channel(channel_id) => {
            let inst = data
                .instruments
                .iter()
                .find(|i| i.channel.id == channel_id)
                .ok_or_else(|| refuse(snapshot))?;
            let at_role = |role| -> Result<CoreNode> {
                derived
                    .get(&checked(DerivedNodeIdentity::new(role))?)
                    .copied()
                    .ok_or_else(|| refuse(snapshot))
            };
            let pre_effects = || -> Result<CoreNode> {
                at_role(DerivedNodeRole::InstanceTrim {
                    owner: checked(LogicalInstrumentIdentity::new(ns, inst.id.as_u64()))?,
                })
            };
            match tap.position {
                TapPosition::PreEffects => pre_effects(),
                TapPosition::PostEffects | TapPosition::PreFader => {
                    if let Some(last) = inst.channel.insert_order.last() {
                        authored.get(last).copied().ok_or_else(|| refuse(snapshot))
                    } else {
                        pre_effects()
                    }
                }
                TapPosition::PostFader => at_role(DerivedNodeRole::ChannelMix {
                    owner: checked(LogicalChannelIdentity::new(ns, channel_id.as_u64()))?,
                }),
            }
        }
        AudioTapOwner::Bus(bus_id) if bus_id == data.master.id => {
            let owner = checked(LogicalBusIdentity::new(ns, bus_id.as_u64()))?;
            let at_role = |role| -> Result<CoreNode> {
                derived
                    .get(&checked(DerivedNodeIdentity::new(role))?)
                    .copied()
                    .ok_or_else(|| refuse(snapshot))
            };
            match tap.position {
                TapPosition::PreEffects => at_role(DerivedNodeRole::MasterInputSum { owner }),
                TapPosition::PostEffects | TapPosition::PreFader => {
                    if let Some(last) = data.master.effect_order.last() {
                        authored.get(last).copied().ok_or_else(|| refuse(snapshot))
                    } else {
                        at_role(DerivedNodeRole::MasterInputSum { owner })
                    }
                }
                TapPosition::PostFader => at_role(DerivedNodeRole::MasterFader { owner }),
            }
        }
        AudioTapOwner::Bus(bus_id) => {
            let bus = data
                .returns
                .iter()
                .find(|b| b.id == bus_id)
                .ok_or_else(|| refuse(snapshot))?;
            let owner = checked(LogicalBusIdentity::new(ns, bus_id.as_u64()))?;
            let at_role = |role| -> Result<CoreNode> {
                derived
                    .get(&checked(DerivedNodeIdentity::new(role))?)
                    .copied()
                    .ok_or_else(|| refuse(snapshot))
            };
            match tap.position {
                TapPosition::PreEffects => at_role(DerivedNodeRole::ReturnInputSum { owner }),
                TapPosition::PostEffects | TapPosition::PreFader => {
                    if let Some(last) = bus.effect_order.last() {
                        authored.get(last).copied().ok_or_else(|| refuse(snapshot))
                    } else {
                        at_role(DerivedNodeRole::ReturnInputSum { owner })
                    }
                }
                TapPosition::PostFader => at_role(DerivedNodeRole::ReturnMix { owner }),
            }
        }
    }
}

type ResolvedTargetEntry = (
    CoreNode,
    synth_engine_v2::ir::ParameterId,
    ModulationUnit,
    f32,
    ModGridTargetIdentity,
);
type ResolvedTargetList = Vec<ResolvedTargetEntry>;

fn resolve_mod_target(
    snapshot: &ProjectSnapshot,
    target: &ModGridTarget,
    assigned_track: Option<TrackId>,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    out: &mut ResolvedTargetList,
) -> Result<()> {
    out.clear();
    let data = snapshot.document().data();
    let ns = namespace(snapshot);
    let resolve_track =
        |track_id: TrackId, key: &str, out: &mut ResolvedTargetList| -> Result<()> {
            let _track = data
                .tracks
                .iter()
                .find_map(|t| match t {
                    Track::Instrument(it) if it.id == track_id => Some(it),
                    _ => None,
                })
                .ok_or_else(|| refuse(snapshot))?;
            if track_shares_instrument(snapshot, track_id) {
                return Err(refuse(snapshot));
            }
            let (param, unit, scale) = match key {
                "volume" => (parameters::BALANCE_LEVEL, ModulationUnit::Decibels, 24.0),
                "pan" => (parameters::BALANCE_PAN, ModulationUnit::Bipolar, 1.0),
                "mute" => (parameters::BALANCE_MUTE, ModulationUnit::Boolean, 1.0),
                _ => return Err(refuse(snapshot)),
            };
            let role = DerivedNodeRole::TrackPerformanceMix {
                owner: checked(LogicalTrackIdentity::new(ns, track_id.as_u64()))?,
            };
            let id = checked(DerivedNodeIdentity::new(role))?;
            let core = *derived.get(&id).ok_or_else(|| refuse(snapshot))?;
            source_storage::push(
                out,
                (
                    core,
                    param,
                    unit,
                    scale,
                    ModGridTargetIdentity::TrackMix(track_id),
                ),
                "mod grid resolved targets",
            )?;
            Ok(())
        };
    let resolve_channel =
        |ch_id: ChannelId, key: &str, out: &mut ResolvedTargetList| -> Result<()> {
            let is_mute = key == "mute";
            let (param, send_param, unit, scale) = match key {
                "volume" => (
                    parameters::CHANNEL_FADER,
                    parameters::POST_FADER_SEND_FADER,
                    ModulationUnit::Decibels,
                    24.0,
                ),
                "pan" => (
                    parameters::CHANNEL_PAN,
                    parameters::POST_FADER_SEND_PAN,
                    ModulationUnit::Bipolar,
                    1.0,
                ),
                "mute" => (
                    parameters::CHANNEL_MUTE,
                    parameters::POST_FADER_SEND_MUTE,
                    ModulationUnit::Boolean,
                    1.0,
                ),
                _ => return Err(refuse(snapshot)),
            };
            let role = DerivedNodeRole::ChannelMix {
                owner: checked(LogicalChannelIdentity::new(ns, ch_id.as_u64()))?,
            };
            let core = *derived
                .get(&checked(DerivedNodeIdentity::new(role))?)
                .ok_or_else(|| refuse(snapshot))?;
            source_storage::push(
                out,
                (
                    core,
                    param,
                    unit,
                    scale,
                    ModGridTargetIdentity::ChannelMix(ch_id),
                ),
                "mod grid resolved targets",
            )?;
            if let Some(inst) = data.instruments.iter().find(|i| i.channel.id == ch_id) {
                for t in &data.tracks {
                    if let Track::Instrument(it) = t
                        && it.instrument == Some(inst.id)
                    {
                        let track_owner = checked(LogicalTrackIdentity::new(ns, it.id.as_u64()))?;
                        for send in &it.sends {
                            // Do not fan channel mute modulation onto disabled post-fader sends:
                            // negative modulation could bring their mute base below 0.5 and make
                            // a disabled send audible.
                            if send.pre_fader || (is_mute && !send.enabled) {
                                continue;
                            }
                            let target_owner =
                                checked(LogicalBusIdentity::new(ns, send.target.as_u64()))?;
                            let send_id =
                                checked(DerivedNodeIdentity::new(DerivedNodeRole::TrackSend {
                                    owner: track_owner,
                                    target: target_owner,
                                }))?;
                            if let Some(&send_node) = derived.get(&send_id) {
                                source_storage::push(
                                    out,
                                    (
                                        send_node,
                                        send_param,
                                        unit,
                                        scale,
                                        ModGridTargetIdentity::TrackSend {
                                            track: it.id,
                                            target: send.target,
                                        },
                                    ),
                                    "mod grid resolved targets",
                                )?;
                            }
                        }
                    }
                }
            }
            Ok(())
        };
    let resolve_bus = |bus_id: BusId, key: &str, out: &mut ResolvedTargetList| -> Result<()> {
        let owner = checked(LogicalBusIdentity::new(ns, bus_id.as_u64()))?;
        if bus_id == data.master.id {
            if key != "volume" {
                return Err(refuse(snapshot));
            }
            let base = data.master.volume.as_gain().as_f32();
            if !(0.0..=2.0).contains(&base) {
                return Err(refuse(snapshot));
            }
            let core = *derived
                .get(&checked(DerivedNodeIdentity::new(
                    DerivedNodeRole::MasterFader { owner },
                ))?)
                .ok_or_else(|| refuse(snapshot))?;
            // Linear-additive law on MasterGain matching static master_gain() folding.
            source_storage::push(
                out,
                (
                    core,
                    parameters::TRIM_LEVEL,
                    ModulationUnit::Physical,
                    1.0,
                    ModGridTargetIdentity::BusMix(bus_id),
                ),
                "mod grid resolved targets",
            )?;
            return Ok(());
        }
        let (param, unit, scale) = match key {
            "volume" => (parameters::CHANNEL_FADER, ModulationUnit::Decibels, 24.0),
            "pan" => (parameters::CHANNEL_PAN, ModulationUnit::Bipolar, 1.0),
            "mute" => (parameters::CHANNEL_MUTE, ModulationUnit::Boolean, 1.0),
            _ => return Err(refuse(snapshot)),
        };
        let core = *derived
            .get(&checked(DerivedNodeIdentity::new(
                DerivedNodeRole::ReturnMix { owner },
            ))?)
            .ok_or_else(|| refuse(snapshot))?;
        source_storage::push(
            out,
            (
                core,
                param,
                unit,
                scale,
                ModGridTargetIdentity::BusMix(bus_id),
            ),
            "mod grid resolved targets",
        )?;
        Ok(())
    };
    match target {
        ModGridTarget::Absolute(abs) => match &abs.owner {
            TargetOwner::Track(id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                resolve_track(*id, key.as_str(), out)
            }
            TargetOwner::Channel(id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                resolve_channel(*id, key.as_str(), out)
            }
            TargetOwner::Bus(id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                resolve_bus(*id, key.as_str(), out)
            }
            TargetOwner::Instance(id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                if !matches!(key.as_str(), "trim" | "volume") {
                    return Err(refuse(snapshot));
                }
                let core = *derived
                    .get(&checked(DerivedNodeIdentity::new(
                        DerivedNodeRole::InstanceTrim {
                            owner: checked(LogicalInstrumentIdentity::new(ns, id.as_u64()))?,
                        },
                    ))?)
                    .ok_or_else(|| refuse(snapshot))?;
                source_storage::push(
                    out,
                    (
                        core,
                        parameters::TRIM_LEVEL,
                        ModulationUnit::Decibels,
                        24.0,
                        ModGridTargetIdentity::InstanceTrim(*id),
                    ),
                    "mod grid resolved targets",
                )?;
                Ok(())
            }
            TargetOwner::Patch(id) => {
                let ParameterSelector::Native(key) = &abs.parameter else {
                    return Err(refuse(snapshot));
                };
                if !matches!(key.as_str(), "trim" | "volume") {
                    return Err(refuse(snapshot));
                }
                let core = *derived
                    .get(&checked(DerivedNodeIdentity::new(
                        DerivedNodeRole::PatchOutputTrim {
                            owner: checked(LogicalPatchIdentity::new(ns, id.as_u64()))?,
                        },
                    ))?)
                    .ok_or_else(|| refuse(snapshot))?;
                source_storage::push(
                    out,
                    (
                        core,
                        parameters::TRIM_LEVEL,
                        ModulationUnit::Decibels,
                        24.0,
                        ModGridTargetIdentity::PatchTrim(*id),
                    ),
                    "mod grid resolved targets",
                )?;
                Ok(())
            }
            TargetOwner::Node(id) => {
                let node = find_authored_node(snapshot, *id).ok_or_else(|| refuse(snapshot))?;
                let core = *authored.get(id).ok_or_else(|| refuse(snapshot))?;
                let (param, unit, scale) = node_mod_spec(snapshot, node, &abs.parameter)?;
                source_storage::push(
                    out,
                    (core, param, unit, scale, ModGridTargetIdentity::Node(*id)),
                    "mod grid resolved targets",
                )?;
                Ok(())
            }
        },
        ModGridTarget::Relative(rel) => match rel {
            RelativeTarget::ThisTrackPerformanceMix(param) => {
                let track_id = assigned_track.ok_or_else(|| refuse(snapshot))?;
                let key = match param {
                    MixParameter::Volume => "volume",
                    MixParameter::Pan => "pan",
                    MixParameter::Mute => "mute",
                };
                resolve_track(track_id, key, out)
            }
            _ => Err(refuse(snapshot)),
        },
    }
}

pub(super) fn emit(
    mut builder: synth_engine_v2::ir::GraphIrBuilder,
    next: &mut u32,
    snapshot: &ProjectSnapshot,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    modulations: &mut Vec<NativeModulationIdentity>,
    mg_quote: ModGridQuote,
) -> Result<synth_engine_v2::ir::GraphIrBuilder> {
    if !has_general_mod_grids(snapshot) {
        return Ok(builder);
    }
    let data = snapshot.document().data();
    let mut local_nodes: Vec<(NodeId, CoreNode, bool)> = source_storage::reserve(
        source_storage::SourceStorageEntries::new(mg_quote.max_grid_nodes),
        "mod grid local nodes",
    )?;
    let mut from_audio_tap: Vec<NodeId> = source_storage::reserve(
        source_storage::SourceStorageEntries::new(mg_quote.max_grid_nodes),
        "mod grid audio tap reachability",
    )?;
    let mut targets: ResolvedTargetList = source_storage::reserve(
        source_storage::SourceStorageEntries::new(mg_quote.max_resolved_targets),
        "mod grid resolved targets",
    )?;
    for grid in &data.mod_grids {
        let candidate = grid.data();
        for assigned_track in invocations(grid) {
            local_nodes.clear();
            from_audio_tap.clear();
            for node in &candidate.nodes {
                let (kind, tap_source) = match &node.config {
                    ModGridConfig::Macro { value, .. } => (
                        IrNodeKind::ControlConstant {
                            value: checked(NormalizedValue::new(value.as_normalized().as_f32()))?,
                        },
                        None,
                    ),
                    ModGridConfig::Transport { source } => {
                        let src = match source {
                            ModTransportSource::BeatPhase => TransportClockSource::BeatPhase,
                            ModTransportSource::BarPhase => TransportClockSource::BarPhase,
                            ModTransportSource::Tempo => TransportClockSource::Tempo,
                            ModTransportSource::PositionBeats => {
                                TransportClockSource::PositionBeats
                            }
                        };
                        let tempo = clock_tempo(&data.transport, node.id)?;
                        let bar_beats = resolve_transport_bar_beats(snapshot, *source)?;
                        (
                            IrNodeKind::TransportClock {
                                source: src,
                                tempo,
                                bar_beats,
                            },
                            None,
                        )
                    }
                    ModGridConfig::MidiCc { cc, channel, .. } => {
                        if !matches!(
                            channel.effective(),
                            synth_project_v2::document::MidiChannelSelection::Omni {}
                        ) {
                            return Err(refuse(snapshot));
                        }
                        (
                            IrNodeKind::Controller {
                                kind: ControllerKind::MidiCc(*cc),
                            },
                            None,
                        )
                    }
                    ModGridConfig::AudioTap { source } => {
                        let tapped = resolve_audio_tap(snapshot, source, authored, derived)?;
                        let settings = synth_engine_v2::voice::EnvelopeFollowerSettings {
                            attack: checked(synth_engine_v2::quantities::Milliseconds::new(10.0))?,
                            release: checked(synth_engine_v2::quantities::Milliseconds::new(50.0))?,
                            sensitivity: NormalizedValue::FULL,
                        };
                        (IrNodeKind::EnvelopeFollower { settings }, Some(tapped))
                    }
                    ModGridConfig::Module { definition, seed } => (
                        lower_module_kind(snapshot, definition, *seed, node.id)?,
                        None,
                    ),
                    ModGridConfig::Target { .. } => continue,
                };
                let core_id = CoreNode::new(*next);
                *next = next
                    .checked_add(1)
                    .ok_or(Fault::Overflow("mod grid node address"))?;
                if let Some(tapped) = tap_source {
                    let downmix_id = CoreNode::new(*next);
                    *next = next
                        .checked_add(1)
                        .ok_or(Fault::Overflow("mod grid downmix node address"))?;
                    builder = builder
                        .node(downmix_id, IrNodeKind::StereoToMono, ExecutionScope::Global)
                        .node(core_id, kind, ExecutionScope::Global)
                        .connect(
                            (tapped, PortId::FIRST),
                            (downmix_id, PortId::FIRST),
                            SignalDomain::Audio,
                        )
                        .connect(
                            (downmix_id, PortId::FIRST),
                            (core_id, PortId::FIRST),
                            SignalDomain::Audio,
                        );
                } else {
                    builder = builder.node(core_id, kind, ExecutionScope::Global);
                }
                source_storage::push(
                    &mut local_nodes,
                    (node.id, core_id, tap_source.is_some()),
                    "mod grid local nodes",
                )?;
            }

            // Track which nodes are downstream of an AudioTap so their modulation edges use
            // PreviousQuantum (avoiding same-quantum audio -> control -> audio cycles).
            for &(id, _, is_tap) in &local_nodes {
                if is_tap {
                    source_storage::push(
                        &mut from_audio_tap,
                        id,
                        "mod grid audio tap reachability",
                    )?;
                }
            }
            let mut changed = true;
            while changed {
                changed = false;
                for edge in &candidate.edges {
                    if from_audio_tap.contains(&edge.from.node)
                        && !from_audio_tap.contains(&edge.to.node)
                    {
                        source_storage::push(
                            &mut from_audio_tap,
                            edge.to.node,
                            "mod grid audio tap reachability",
                        )?;
                        changed = true;
                    }
                }
            }

            for edge in &candidate.edges {
                let src = candidate
                    .nodes
                    .iter()
                    .find(|n| n.id == edge.from.node)
                    .ok_or_else(|| refuse(snapshot))?;
                let dst = candidate
                    .nodes
                    .iter()
                    .find(|n| n.id == edge.to.node)
                    .ok_or_else(|| refuse(snapshot))?;
                let (src_port, src_domain) = module_outlet(&src.config, edge.from.port.as_str())
                    .ok_or_else(|| refuse(snapshot))?;
                let src_core = local_nodes
                    .iter()
                    .find_map(|&(id, core, _)| (id == src.id).then_some(core))
                    .ok_or_else(|| refuse(snapshot))?;
                match &dst.config {
                    ModGridConfig::Target {
                        target,
                        amount,
                        combine: ModCombine::Add,
                    } => {
                        if edge.to.port.as_str() != "in" {
                            return Err(refuse(snapshot));
                        }
                        resolve_mod_target(
                            snapshot,
                            target,
                            assigned_track,
                            authored,
                            derived,
                            &mut targets,
                        )?;
                        let timing = if from_audio_tap.contains(&src.id) {
                            ModulationTiming::PreviousQuantum
                        } else {
                            ModulationTiming::CurrentQuantum
                        };
                        for &(target_core, param, unit, scale, target_identity) in &targets {
                            let scaled = amount.as_f32() * scale;
                            let depth = ModulationDepth::new(unit, scaled)?;
                            builder = builder.modulate_with_timing(
                                (src_core, src_port),
                                (target_core, param),
                                depth,
                                timing,
                            );
                            source_storage::push(
                                modulations,
                                NativeModulationIdentity::mod_grid(
                                    candidate.id,
                                    edge.id,
                                    assigned_track,
                                    target_identity,
                                    param,
                                ),
                                "project modulation identities",
                            )?;
                        }
                    }
                    _ => {
                        let (dst_port, dst_domain) =
                            module_inlet(&dst.config, edge.to.port.as_str())
                                .ok_or_else(|| refuse(snapshot))?;
                        if src_domain != dst_domain {
                            return Err(refuse(snapshot));
                        }
                        let dst_core = local_nodes
                            .iter()
                            .find_map(|&(id, core, _)| (id == dst.id).then_some(core))
                            .ok_or_else(|| refuse(snapshot))?;
                        builder =
                            builder.connect((src_core, src_port), (dst_core, dst_port), dst_domain);
                    }
                }
            }
        }
    }
    Ok(builder)
}
