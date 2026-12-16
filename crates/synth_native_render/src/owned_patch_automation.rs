//! Lower project, track, and clip automation lanes into sorted exact Core parameter events.
use super::*;
use synth_engine_v2::{
    ir::parameters,
    plan::{CompiledPlan, ParameterSlot},
    quantities::ParameterValue,
    schedule::exact::{ExactCompiledPayload, ExactPlanEvent},
    tempo::{MusicalTick, TempoMap},
    time::{PlanPosition, QUANTUM_FRAMES},
};
use synth_project_v2::{
    automation::{
        AbsoluteTarget, AutomationCurve, AutomationPoint, SongTick, TargetOwner, TrackLaneTarget,
    },
    document::Track,
    graph::{GraphNode, NodeDefinition},
    identity::{BusId, ChannelId, InstrumentId, NodeId, PatchId, TrackId},
    parameter_reference::ParameterSelector,
    timeline::{
        ClipLane, ClipTargetResolution, LoopMode, MixParameter, Placement, ResolvedClipTarget,
    },
};

#[derive(Clone, Copy)]
enum ValueMap {
    /// Direct `[0, 1]` linear value.
    Unit,
    /// Linear amplitude scaled to `[0, 2]` (master/instance/patch trim).
    TrimGain,
    /// Bipolar `[-1, 1]` from `[0, 1]`.
    Bipolar,
    /// Thresholded boolean (`>= 0.5 => 1.0`, `< 0.5 => 0.0`).
    Bool,
    /// Logarithmic frequency sweep `[min_hz, max_hz]`.
    LogRange { min: f32, max: f32 },
    /// Linear physical range `[min, max]`.
    LinearRange { min: f32, max: f32 },
}

impl ValueMap {
    fn map(self, unit: f32) -> f32 {
        let u = unit.clamp(0.0, 1.0);
        match self {
            Self::Unit => u,
            Self::TrimGain => u * 2.0,
            Self::Bipolar => u * 2.0 - 1.0,
            Self::Bool => {
                if u >= 0.5 {
                    1.0
                } else {
                    0.0
                }
            }
            Self::LogRange { min, max } => min * (max / min).powf(u),
            Self::LinearRange { min, max } => min + (max - min) * u,
        }
    }
}

fn evaluate_curve(v0: f32, v1: f32, t: f64, curve: AutomationCurve) -> f32 {
    let t = t.clamp(0.0, 1.0);
    let shaped = match curve {
        AutomationCurve::Step => 0.0,
        AutomationCurve::Linear => t,
        AutomationCurve::Exponential(strength) => {
            let k = f64::from(strength.as_i8()) / 127.0;
            if k >= 0.0 {
                t.powf(1.0 + 3.0 * k)
            } else {
                1.0 - (1.0 - t).powf(1.0 - 3.0 * k)
            }
        }
        AutomationCurve::SCurve => t * t * (3.0 - 2.0 * t),
    };
    (f64::from(v0) + (f64::from(v1) - f64::from(v0)) * shaped) as f32
}

fn find_authored_node(snapshot: &ProjectSnapshot, id: NodeId) -> Option<&GraphNode> {
    let data = snapshot.document().data();
    for inst in &data.instruments {
        if let Some(node) = inst.patch.graph.nodes.iter().find(|n| n.id == id) {
            return Some(node);
        }
        if let Some(node) = inst.channel.inserts.nodes.iter().find(|n| n.id == id) {
            return Some(node);
        }
    }
    for bus in &data.returns {
        if let Some(node) = bus.effects.nodes.iter().find(|n| n.id == id) {
            return Some(node);
        }
    }
    data.master.effects.nodes.iter().find(|n| n.id == id)
}

fn node_parameter(
    node: &GraphNode,
    selector: &ParameterSelector,
) -> Result<(synth_engine_v2::ir::ParameterId, ValueMap)> {
    if let NodeDefinition::Script(script) = &node.definition {
        let ParameterSelector::Script(param_id) = selector else {
            return Err(unsupported(node.id, "automation parameter selector"));
        };
        let _entry = script
            .parameters()
            .entries()
            .iter()
            .find(|e| e.id == *param_id)
            .ok_or_else(|| unsupported(node.id, "automation script parameter"))?;
        return Ok((
            synth_engine_v2::ir::ParameterId::new(param_id.as_u16()),
            ValueMap::Unit,
        ));
    }
    let ParameterSelector::Native(key) = selector else {
        return Err(unsupported(node.id, "automation parameter selector"));
    };
    Ok(match (&node.definition, key.as_str()) {
        (NodeDefinition::Filter(_), "cutoff") => (
            parameters::FILTER_CUTOFF,
            ValueMap::LogRange {
                min: 20.0,
                max: 20_000.0,
            },
        ),
        (NodeDefinition::Filter(_), "resonance") => (parameters::FILTER_RESONANCE, ValueMap::Unit),
        (NodeDefinition::Oscillator(_), "level") => (parameters::OSCILLATOR_LEVEL, ValueMap::Unit),
        (NodeDefinition::Amplifier(_), "level") => {
            (parameters::VOICE_AMPLIFIER_LEVEL, ValueMap::Unit)
        }
        (NodeDefinition::Amplifier(_), "pan") => {
            (parameters::VOICE_AMPLIFIER_PAN, ValueMap::Bipolar)
        }
        (NodeDefinition::Lfo(_), "rate") => (
            parameters::LFO_RATE,
            ValueMap::LogRange {
                min: 0.05,
                max: 20.0,
            },
        ),
        (NodeDefinition::Lfo(_), "depth") => (parameters::LFO_DEPTH, ValueMap::Unit),
        (NodeDefinition::Envelope(_), "attack") => (
            parameters::ENVELOPE_ATTACK,
            ValueMap::LinearRange {
                min: 0.0,
                max: 10.0,
            },
        ),
        (NodeDefinition::Envelope(_), "decay") => (
            parameters::ENVELOPE_DECAY,
            ValueMap::LinearRange {
                min: 0.0,
                max: 10.0,
            },
        ),
        (NodeDefinition::Envelope(_), "sustain") => (parameters::ENVELOPE_SUSTAIN, ValueMap::Unit),
        (NodeDefinition::Envelope(_), "release") => (
            parameters::ENVELOPE_RELEASE,
            ValueMap::LinearRange {
                min: 0.0,
                max: 10.0,
            },
        ),
        (NodeDefinition::Envelope(_), "velocity_sensitivity") => {
            (parameters::ENVELOPE_VELOCITY_SENSITIVITY, ValueMap::Unit)
        }
        (NodeDefinition::Sampler(_), "level") => (parameters::SAMPLER_LEVEL, ValueMap::Unit),
        (NodeDefinition::Sampler(_), "velocity_sensitivity") => {
            (parameters::SAMPLER_VELOCITY_SENSITIVITY, ValueMap::Unit)
        }
        (NodeDefinition::Distortion(_), "drive") => (parameters::DISTORTION_DRIVE, ValueMap::Unit),
        (NodeDefinition::Distortion(_), "tone") => (parameters::DISTORTION_TONE, ValueMap::Unit),
        (NodeDefinition::Distortion(_), "mix") => (parameters::DISTORTION_MIX, ValueMap::Unit),
        (NodeDefinition::Delay(_), "time_left") => (
            parameters::DELAY_TIME_LEFT,
            ValueMap::LinearRange {
                min: 0.001,
                max: 2.0,
            },
        ),
        (NodeDefinition::Delay(_), "time_right") => (
            parameters::DELAY_TIME_RIGHT,
            ValueMap::LinearRange {
                min: 0.001,
                max: 2.0,
            },
        ),
        (NodeDefinition::Delay(_), "feedback") => (parameters::DELAY_FEEDBACK, ValueMap::Unit),
        (NodeDefinition::Delay(_), "mix") => (parameters::DELAY_MIX, ValueMap::Unit),
        (NodeDefinition::Delay(_), "high_cut_position" | "tone") => {
            (parameters::DELAY_TONE, ValueMap::Unit)
        }
        (NodeDefinition::SpectralBlur(_), "freeze") => {
            (parameters::SPECTRAL_BLUR_FREEZE, ValueMap::Bool)
        }
        (NodeDefinition::GranularFx(_), "freeze") => {
            (parameters::GRANULAR_FX_FREEZE, ValueMap::Bool)
        }
        _ => return Err(unsupported(node.id, "automation node parameter")),
    })
}

fn resolve_derived_slot(
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    role: DerivedNodeRole,
    param: synth_engine_v2::ir::ParameterId,
    owner: impl PersistentId,
    field: &'static str,
) -> Result<ParameterSlot> {
    let identity = checked(DerivedNodeIdentity::new(role))?;
    let core_node = *derived
        .get(&identity)
        .ok_or_else(|| unsupported(owner, field))?;
    plan.resolve_parameter(core_node, param)
        .ok_or_else(|| unsupported(owner, field))
}

fn push_slot(
    out: &mut Vec<(ParameterSlot, ValueMap)>,
    entry: (ParameterSlot, ValueMap),
) -> Result<usize> {
    source_storage::push(out, entry, "automation target slots")?;
    Ok(1)
}

fn resolve_track_mix(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    track_id: TrackId,
    key: &str,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let ns = namespace(snapshot);
    let data = snapshot.document().data();
    let track = data
        .tracks
        .iter()
        .find_map(|t| match t {
            Track::Instrument(t) if t.id == track_id => Some(t),
            _ => None,
        })
        .ok_or_else(|| unsupported(track_id, "automation track target"))?;
    let (param, map) = match key {
        "volume" => (parameters::BALANCE_LEVEL, ValueMap::Unit),
        "pan" => (parameters::BALANCE_PAN, ValueMap::Bipolar),
        "mute" => (parameters::BALANCE_MUTE, ValueMap::Bool),
        _ => return Err(unsupported(track_id, "automation track parameter")),
    };
    let track_role = DerivedNodeRole::TrackPerformanceMix {
        owner: checked(LogicalTrackIdentity::new(ns, track_id.as_u64()))?,
    };
    let identity = checked(DerivedNodeIdentity::new(track_role))?;
    // Shared-instrument tracks collapse into one SharedInstanceTrackMix node and cannot be
    // independently automated without affecting sibling tracks; refuse rather than alias them.
    let shared_tracks = track.instrument.is_some_and(|inst_id| {
        data.tracks
            .iter()
            .filter(|t| matches!(t, Track::Instrument(it) if it.instrument == Some(inst_id)))
            .count()
            > 1
    });
    if shared_tracks {
        return Err(unsupported(
            track_id,
            "shared-instrument track mix automation",
        ));
    }
    let core_node = *derived
        .get(&identity)
        .ok_or_else(|| unsupported(track_id, "automation track mix outside compiled graph"))?;
    let slot = plan
        .resolve_parameter(core_node, param)
        .ok_or_else(|| unsupported(track_id, "automation track mix parameter"))?;
    push_slot(out, (slot, map))
}

fn resolve_channel_mix(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    channel_id: ChannelId,
    key: &str,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let ns = namespace(snapshot);
    let data = snapshot.document().data();
    let (param, send_param, map, is_mute) = match key {
        "volume" => (
            parameters::CHANNEL_FADER,
            parameters::POST_FADER_SEND_FADER,
            ValueMap::Unit,
            false,
        ),
        "pan" => (
            parameters::CHANNEL_PAN,
            parameters::POST_FADER_SEND_PAN,
            ValueMap::Bipolar,
            false,
        ),
        "mute" => (
            parameters::CHANNEL_MUTE,
            parameters::POST_FADER_SEND_MUTE,
            ValueMap::Bool,
            true,
        ),
        _ => return Err(unsupported(channel_id, "automation channel parameter")),
    };
    let primary = resolve_derived_slot(
        plan,
        derived,
        DerivedNodeRole::ChannelMix {
            owner: checked(LogicalChannelIdentity::new(ns, channel_id.as_u64()))?,
        },
        param,
        channel_id,
        "automation channel mix",
    )?;
    let mut count = push_slot(out, (primary, map))?;
    // Fan channel fader/pan/mute out to PostFaderSend nodes owned by this channel's track.
    if let Some(inst) = data.instruments.iter().find(|i| i.channel.id == channel_id) {
        for track in &data.tracks {
            if let Track::Instrument(t) = track
                && t.instrument == Some(inst.id)
            {
                let track_owner = checked(LogicalTrackIdentity::new(ns, t.id.as_u64()))?;
                for send in &t.sends {
                    if send.pre_fader {
                        continue;
                    }
                    // Do not unmute a disabled send when automating channel mute.
                    if is_mute && !send.enabled {
                        continue;
                    }
                    let target_owner = checked(LogicalBusIdentity::new(ns, send.target.as_u64()))?;
                    let send_id = checked(DerivedNodeIdentity::new(DerivedNodeRole::TrackSend {
                        owner: track_owner,
                        target: target_owner,
                    }))?;
                    if let Some(&send_node) = derived.get(&send_id)
                        && let Some(slot) = plan.resolve_parameter(send_node, send_param)
                    {
                        count += push_slot(out, (slot, map))?;
                    }
                }
            }
        }
    }
    Ok(count)
}

fn resolve_bus(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    bus_id: BusId,
    key: &str,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let ns = namespace(snapshot);
    let data = snapshot.document().data();
    let owner = checked(LogicalBusIdentity::new(ns, bus_id.as_u64()))?;
    if bus_id == data.master.id {
        if key != "volume" {
            return Err(unsupported(bus_id, "automation master parameter"));
        }
        let slot = resolve_derived_slot(
            plan,
            derived,
            DerivedNodeRole::MasterFader { owner },
            parameters::TRIM_LEVEL,
            bus_id,
            "automation master fader",
        )?;
        return push_slot(out, (slot, ValueMap::TrimGain));
    }
    let (param, map) = match key {
        "volume" => (parameters::CHANNEL_FADER, ValueMap::Unit),
        "pan" => (parameters::CHANNEL_PAN, ValueMap::Bipolar),
        "mute" => (parameters::CHANNEL_MUTE, ValueMap::Bool),
        _ => return Err(unsupported(bus_id, "automation return bus parameter")),
    };
    let slot = resolve_derived_slot(
        plan,
        derived,
        DerivedNodeRole::ReturnMix { owner },
        param,
        bus_id,
        "automation return mix",
    )?;
    push_slot(out, (slot, map))
}

fn resolve_instance_trim(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    inst_id: InstrumentId,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let ns = namespace(snapshot);
    let slot = resolve_derived_slot(
        plan,
        derived,
        DerivedNodeRole::InstanceTrim {
            owner: checked(LogicalInstrumentIdentity::new(ns, inst_id.as_u64()))?,
        },
        parameters::TRIM_LEVEL,
        inst_id,
        "automation instance trim",
    )?;
    push_slot(out, (slot, ValueMap::TrimGain))
}

fn resolve_patch_trim(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    patch_id: PatchId,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let ns = namespace(snapshot);
    let slot = resolve_derived_slot(
        plan,
        derived,
        DerivedNodeRole::PatchOutputTrim {
            owner: checked(LogicalPatchIdentity::new(ns, patch_id.as_u64()))?,
        },
        parameters::TRIM_LEVEL,
        patch_id,
        "automation patch trim",
    )?;
    push_slot(out, (slot, ValueMap::TrimGain))
}

fn resolve_node_target(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    authored: &NativeBindings<NodeId, CoreNode>,
    node_id: NodeId,
    selector: &ParameterSelector,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let node = find_authored_node(snapshot, node_id)
        .ok_or_else(|| unsupported(node_id, "automation node target"))?;
    let core_node = *authored
        .get(&node_id)
        .ok_or_else(|| unsupported(node_id, "automation node outside compiled graph"))?;
    let (param, mut map) = node_parameter(node, selector)?;
    let slot = plan
        .resolve_parameter(core_node, param)
        .ok_or_else(|| unsupported(node_id, "automation node parameter slot"))?;
    if matches!(node.definition, NodeDefinition::Script(_)) {
        // Scale normalized script automation through the compiled ScriptScalar knob range.
        match plan.parameter_targets().get(slot.index()).map(|t| t.unit) {
            Some(synth_engine_v2::node::ParameterUnit::ScriptScalar(range)) => {
                map = ValueMap::LinearRange {
                    min: range.minimum(),
                    max: range.maximum(),
                };
            }
            _ => return Err(unsupported(node_id, "automation script parameter range")),
        }
    }
    push_slot(out, (slot, map))
}

fn resolve_absolute_target(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    target: &AbsoluteTarget,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    match &target.owner {
        TargetOwner::Node(node_id) => {
            resolve_node_target(snapshot, plan, authored, *node_id, &target.parameter, out)
        }
        TargetOwner::Track(track_id) => {
            let ParameterSelector::Native(key) = &target.parameter else {
                return Err(unsupported(*track_id, "automation parameter selector"));
            };
            resolve_track_mix(snapshot, plan, derived, *track_id, key.as_str(), out)
        }
        TargetOwner::Channel(channel_id) => {
            let ParameterSelector::Native(key) = &target.parameter else {
                return Err(unsupported(*channel_id, "automation parameter selector"));
            };
            resolve_channel_mix(snapshot, plan, derived, *channel_id, key.as_str(), out)
        }
        TargetOwner::Bus(bus_id) => {
            let ParameterSelector::Native(key) = &target.parameter else {
                return Err(unsupported(*bus_id, "automation parameter selector"));
            };
            resolve_bus(snapshot, plan, derived, *bus_id, key.as_str(), out)
        }
        TargetOwner::Instance(inst_id) => {
            let ParameterSelector::Native(key) = &target.parameter else {
                return Err(unsupported(*inst_id, "automation parameter selector"));
            };
            if !matches!(key.as_str(), "trim" | "volume") {
                return Err(unsupported(*inst_id, "automation instance parameter"));
            }
            resolve_instance_trim(snapshot, plan, derived, *inst_id, out)
        }
        TargetOwner::Patch(patch_id) => {
            let ParameterSelector::Native(key) = &target.parameter else {
                return Err(unsupported(*patch_id, "automation parameter selector"));
            };
            if !matches!(key.as_str(), "trim" | "volume") {
                return Err(unsupported(*patch_id, "automation patch parameter"));
            }
            resolve_patch_trim(snapshot, plan, derived, *patch_id, out)
        }
    }
}

fn mix_param_key(param: MixParameter) -> &'static str {
    match param {
        MixParameter::Volume => "volume",
        MixParameter::Pan => "pan",
        MixParameter::Mute => "mute",
    }
}

fn resolve_clip_lane(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    placement_id: synth_project_v2::identity::PlacementId,
    lane: &ClipLane,
    out: &mut Vec<(ParameterSlot, ValueMap)>,
) -> Result<usize> {
    let resolution = snapshot
        .document()
        .resolve_clip_target(placement_id, lane.id)
        .map_err(|_| unsupported(placement_id, "clip automation target resolution"))?;
    let resolved = match resolution {
        ClipTargetResolution::Resolved(target) => target,
        ClipTargetResolution::Unavailable(_) => {
            return Err(unsupported(
                placement_id,
                "unavailable clip automation target",
            ));
        }
    };
    match resolved {
        ResolvedClipTarget::TrackMix { track, parameter } => resolve_track_mix(
            snapshot,
            plan,
            derived,
            track,
            mix_param_key(parameter),
            out,
        ),
        ResolvedClipTarget::ChannelMix { channel, parameter } => resolve_channel_mix(
            snapshot,
            plan,
            derived,
            channel,
            mix_param_key(parameter),
            out,
        ),
        ResolvedClipTarget::InstanceTrim(inst) => {
            resolve_instance_trim(snapshot, plan, derived, inst, out)
        }
        ResolvedClipTarget::PatchTrim(patch) => {
            resolve_patch_trim(snapshot, plan, derived, patch, out)
        }
        ResolvedClipTarget::Node { node, parameter } => {
            resolve_node_target(snapshot, plan, authored, node, &parameter, out)
        }
        ResolvedClipTarget::BoundTarget { owner, parameter } => resolve_absolute_target(
            snapshot,
            plan,
            authored,
            derived,
            &AbsoluteTarget { owner, parameter },
            out,
        ),
        ResolvedClipTarget::TrackPitch(track) => Err(unsupported(track, "track pitch automation")),
    }
}

fn channel_slot_bound(snapshot: &ProjectSnapshot, channel_id: ChannelId, is_mute: bool) -> usize {
    let data = snapshot.document().data();
    let mut count = 1usize;
    if let Some(inst) = data.instruments.iter().find(|i| i.channel.id == channel_id) {
        for track in &data.tracks {
            if let Track::Instrument(it) = track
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
    count
}

fn absolute_slot_bound(snapshot: &ProjectSnapshot, target: &AbsoluteTarget) -> usize {
    match &target.owner {
        TargetOwner::Channel(channel_id) => {
            let is_mute =
                matches!(&target.parameter, ParameterSelector::Native(k) if k.as_str() == "mute");
            channel_slot_bound(snapshot, *channel_id, is_mute)
        }
        _ => 1,
    }
}

fn clip_lane_slot_bound(
    snapshot: &ProjectSnapshot,
    placement_id: synth_project_v2::identity::PlacementId,
    lane: &ClipLane,
) -> usize {
    match snapshot
        .document()
        .resolve_clip_target(placement_id, lane.id)
    {
        Ok(ClipTargetResolution::Resolved(ResolvedClipTarget::ChannelMix {
            channel,
            parameter,
        })) => channel_slot_bound(snapshot, channel, matches!(parameter, MixParameter::Mute)),
        Ok(ClipTargetResolution::Resolved(ResolvedClipTarget::BoundTarget {
            owner,
            parameter,
        })) => absolute_slot_bound(snapshot, &AbsoluteTarget { owner, parameter }),
        _ => 1,
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(super) struct AutomationStorageQuote {
    max_lanes: source_storage::SourceStorageEntries,
    max_slots: source_storage::SourceStorageEntries,
    max_segments: source_storage::SourceStorageEntries,
    max_events: source_storage::SourceStorageEntries,
    construction: synth_project_v2::authoring::recording::RuntimeBytes,
}
impl AutomationStorageQuote {
    pub(super) const EMPTY: Self = Self {
        max_lanes: source_storage::SourceStorageEntries::new(0),
        max_slots: source_storage::SourceStorageEntries::new(0),
        max_segments: source_storage::SourceStorageEntries::new(0),
        max_events: source_storage::SourceStorageEntries::new(0),
        construction: synth_project_v2::authoring::recording::RuntimeBytes::new(0),
    };
    pub(super) const fn max_lanes(self) -> source_storage::SourceStorageEntries {
        self.max_lanes
    }
    pub(super) const fn max_slots(self) -> source_storage::SourceStorageEntries {
        self.max_slots
    }
    pub(super) const fn max_segments(self) -> source_storage::SourceStorageEntries {
        self.max_segments
    }
    pub(super) const fn max_events(self) -> source_storage::SourceStorageEntries {
        self.max_events
    }
    pub(super) const fn construction_bytes(
        self,
    ) -> synth_project_v2::authoring::recording::RuntimeBytes {
        self.construction
    }
    pub(super) fn for_snapshot(
        snapshot: &ProjectSnapshot,
        requests: &[PlacementSourceRequest],
        limits: &NativeLimits,
    ) -> Result<Self> {
        if !has_automation(snapshot) {
            return Ok(Self::EMPTY);
        }
        let data = snapshot.document().data();
        let stop_tick = requests.iter().map(|r| r.stop()).max();
        let max_events_limit = limits.notes.events.get();
        let limit_entries = source_storage::SourceStorageEntries::new(max_events_limit);
        let over = |name: &'static str| -> Fault {
            source_storage::SourceStorageError::Capacity {
                name,
                limit: limit_entries,
            }
            .into()
        };
        let mut total_lanes = 0usize;
        let mut total_slots = 0usize;
        let mut total_segments = 0usize;
        let mut add_lane = |slots: usize, segments: usize| -> Result<()> {
            total_lanes = total_lanes
                .checked_add(1)
                .ok_or_else(|| over("automation lanes"))?;
            total_slots = total_slots
                .checked_add(slots)
                .ok_or_else(|| over("automation target slots"))?;
            total_segments = total_segments
                .checked_add(segments)
                .ok_or_else(|| over("automation segments"))?;
            if total_lanes > max_events_limit {
                return Err(over("automation lanes"));
            }
            if total_slots > max_events_limit {
                return Err(over("automation target slots"));
            }
            if total_segments > max_events_limit {
                return Err(over("automation segments"));
            }
            Ok(())
        };
        for lane in &data.automation {
            if !lane.points.is_empty() {
                add_lane(
                    absolute_slot_bound(snapshot, &lane.target),
                    lane.points.len(),
                )?;
            }
        }
        for track in &data.tracks {
            match track {
                Track::Instrument(t) => {
                    for lane in &t.automation {
                        if !lane.points.is_empty() {
                            let slots = match &lane.target {
                                TrackLaneTarget::Absolute(abs) => {
                                    absolute_slot_bound(snapshot, abs)
                                }
                                TrackLaneTarget::ThisTarget(_) => 1,
                            };
                            add_lane(slots, lane.points.len())?;
                        }
                    }
                }
                Track::Automation(t) if t.enabled => {
                    for lane in &t.automation {
                        if !lane.points.is_empty() {
                            let slots = match &lane.target {
                                TrackLaneTarget::Absolute(abs) => {
                                    absolute_slot_bound(snapshot, abs)
                                }
                                TrackLaneTarget::ThisTarget(param) => {
                                    t.target.as_ref().map_or(1, |owner| {
                                        absolute_slot_bound(
                                            snapshot,
                                            &AbsoluteTarget {
                                                owner: owner.clone(),
                                                parameter: param.clone(),
                                            },
                                        )
                                    })
                                }
                            };
                            add_lane(slots, lane.points.len())?;
                        }
                    }
                }
                Track::Automation(_) => {}
            }
        }
        let clip_bound = |start: SongTick,
                          clip_len: u64,
                          placed_span: u64,
                          loop_mode: LoopMode,
                          lane_points: usize|
         -> Result<usize> {
            if lane_points == 0 || clip_len == 0 || placed_span == 0 {
                return Ok(0);
            }
            let max_offset =
                effective_clip_span(start, clip_len, placed_span, loop_mode, stop_tick);
            if max_offset == 0 {
                return Ok(0);
            }
            let cycles = match loop_mode {
                LoopMode::Clip => 1_u64,
                LoopMode::Repeat => max_offset.div_ceil(clip_len),
            };
            let cycles = usize::try_from(cycles).map_err(|_| over("automation segments"))?;
            cycles
                .checked_mul(lane_points)
                .ok_or_else(|| over("automation segments"))
        };
        for placement in &data.placements {
            match placement {
                Placement::Pattern(pp) => {
                    let Some(pattern) = data.patterns.iter().find(|p| p.id == pp.pattern) else {
                        continue;
                    };
                    let clip_len = pattern.length.as_u64();
                    let placed_span = pp.length_override.map_or(clip_len, |v| v.as_u64());
                    for lane in &pattern.automation {
                        let segs = clip_bound(
                            pp.start,
                            clip_len,
                            placed_span,
                            pp.loop_mode,
                            lane.points.len(),
                        )?;
                        if segs > 0 {
                            add_lane(clip_lane_slot_bound(snapshot, pp.id, lane), segs)?;
                        }
                    }
                }
                Placement::Automation(ap) => {
                    let enabled = data.tracks.iter().find_map(|t| match t {
                        Track::Automation(at) if at.id == ap.track => Some(at.enabled),
                        Track::Instrument(it) if it.id == ap.track => Some(true),
                        _ => None,
                    });
                    if !enabled.unwrap_or(false) {
                        continue;
                    }
                    let Some(clip) = data.automation_clips.iter().find(|c| c.id == ap.clip) else {
                        continue;
                    };
                    let clip_len = clip.length.as_u64();
                    let placed_span = ap.length_override.map_or(clip_len, |v| v.as_u64());
                    for lane in &clip.lanes {
                        let segs = clip_bound(
                            ap.start,
                            clip_len,
                            placed_span,
                            ap.loop_mode,
                            lane.points.len(),
                        )?;
                        if segs > 0 {
                            add_lane(clip_lane_slot_bound(snapshot, ap.id, lane), segs)?;
                        }
                    }
                }
            }
        }
        if total_segments == 0 {
            return Ok(Self::EMPTY);
        }
        let max_lanes = source_storage::SourceStorageEntries::new(total_lanes);
        let max_slots = source_storage::SourceStorageEntries::new(total_slots);
        let max_segments = source_storage::SourceStorageEntries::new(total_segments);
        let max_events = limit_entries;
        let mut construction =
            source_storage::bytes::<ExpandedLane>(max_lanes, "automation lanes")?;
        for part in [
            source_storage::bytes::<(ParameterSlot, ValueMap)>(
                max_slots,
                "automation target slots",
            )?,
            source_storage::bytes::<AutomationSegment>(max_segments, "automation segments")?,
            source_storage::bytes::<(u64, u64)>(max_segments, "automation segment frames")?,
            source_storage::bytes::<(u64, usize, ParameterSlot, f32)>(
                max_events,
                "automation raw events",
            )?,
            source_storage::bytes::<(u64, usize, ParameterSlot, f32)>(
                max_events,
                "automation deduped events",
            )?,
            source_storage::bytes::<ExactPlanEvent>(max_events, "automation exact events")?,
        ] {
            construction = source_storage::add(construction, part)?;
        }
        Ok(Self {
            max_lanes,
            max_slots,
            max_segments,
            max_events,
            construction,
        })
    }
}

fn effective_clip_span(
    start: SongTick,
    clip_len: u64,
    placed_span: u64,
    loop_mode: LoopMode,
    stop_tick: Option<SongTick>,
) -> u64 {
    let mut max_offset = match loop_mode {
        LoopMode::Clip => placed_span.min(clip_len),
        LoopMode::Repeat => placed_span,
    };
    if let Some(stop) = stop_tick {
        if start.as_u64() >= stop.as_u64() {
            return 0;
        }
        max_offset = max_offset.min(stop.as_u64() - start.as_u64());
    }
    max_offset
}

#[derive(Clone, Copy)]
struct AutomationSegment {
    /// Original unclipped segment start tick (curve evaluation domain start).
    orig_start_tick: SongTick,
    /// Original unclipped segment end tick (curve evaluation domain end).
    orig_end_tick: SongTick,
    /// Clipped emission end tick (`<= orig_end_tick`), bounded by cycle/stop limits.
    emit_end_tick: SongTick,
    start_val: f32,
    end_val: f32,
    curve: AutomationCurve,
    /// Emit an explicit event at `emit_end_tick` (for clipped mid-segment endpoints).
    emit_end: bool,
}

#[derive(Clone, Copy)]
struct ExpandedLane {
    slot_start: usize,
    slot_len: usize,
    seg_start: usize,
    seg_len: usize,
    phase_bucket: u64,
}

#[derive(Clone, Copy)]
struct ClipWindow {
    start: SongTick,
    clip_len: u64,
    placed_span: u64,
    loop_mode: LoopMode,
    stop_tick: Option<SongTick>,
}

fn expand_absolute_segments(
    points: &[AutomationPoint],
    out: &mut Vec<AutomationSegment>,
) -> Result<usize> {
    let start_len = out.len();
    for (idx, pt) in points.iter().enumerate() {
        let start_val = pt.value.as_normalized().as_f32();
        let seg = if let Some(next) = points.get(idx + 1) {
            AutomationSegment {
                orig_start_tick: pt.at,
                orig_end_tick: next.at,
                emit_end_tick: next.at,
                start_val,
                end_val: next.value.as_normalized().as_f32(),
                curve: pt.curve,
                emit_end: false,
            }
        } else {
            AutomationSegment {
                orig_start_tick: pt.at,
                orig_end_tick: pt.at,
                emit_end_tick: pt.at,
                start_val,
                end_val: start_val,
                curve: AutomationCurve::Step,
                emit_end: false,
            }
        };
        source_storage::push(out, seg, "automation segments")?;
    }
    Ok(out.len() - start_len)
}

fn expand_clip_segments(
    lane: &ClipLane,
    window: ClipWindow,
    out: &mut Vec<AutomationSegment>,
) -> Result<usize> {
    let ClipWindow {
        start,
        clip_len,
        placed_span,
        loop_mode,
        stop_tick,
    } = window;
    if lane.points.is_empty() || placed_span == 0 || clip_len == 0 {
        return Ok(0);
    }
    let max_offset = effective_clip_span(start, clip_len, placed_span, loop_mode, stop_tick);
    if max_offset == 0 {
        return Ok(0);
    }
    let start_len = out.len();
    let mut cycle_start = 0_u64;
    while cycle_start < max_offset {
        let cycle_limit = (max_offset - cycle_start).min(clip_len);
        let cycle_base = start
            .as_u64()
            .checked_add(cycle_start)
            .ok_or(Fault::Overflow("automation clip tick"))?;
        for (idx, pt) in lane.points.iter().enumerate() {
            let local = pt.at.as_u64();
            if local > cycle_limit {
                break;
            }
            let abs_start = cycle_base
                .checked_add(local)
                .ok_or(Fault::Overflow("automation clip tick"))?;
            let start_val = pt.value.as_normalized().as_f32();
            if local == cycle_limit {
                // Retain the exact boundary point as a Step endpoint so the incoming segment
                // completes its ramp without interpolating across a loop cycle boundary.
                source_storage::push(
                    out,
                    AutomationSegment {
                        orig_start_tick: SongTick::new(abs_start),
                        orig_end_tick: SongTick::new(abs_start),
                        emit_end_tick: SongTick::new(abs_start),
                        start_val,
                        end_val: start_val,
                        curve: AutomationCurve::Step,
                        emit_end: false,
                    },
                    "automation segments",
                )?;
                break;
            }
            match lane.points.get(idx + 1) {
                None => {
                    // Last point in the cycle holds flat until the cycle boundary; never ramp
                    // across the boundary into the next repeated cycle's first point.
                    source_storage::push(
                        out,
                        AutomationSegment {
                            orig_start_tick: SongTick::new(abs_start),
                            orig_end_tick: SongTick::new(abs_start),
                            emit_end_tick: SongTick::new(abs_start),
                            start_val,
                            end_val: start_val,
                            curve: AutomationCurve::Step,
                            emit_end: false,
                        },
                        "automation segments",
                    )?;
                }
                Some(next) if next.at.as_u64() > cycle_limit => {
                    // Preserve original unclipped segment extent so nonlinear curves (S-curve,
                    // exponential) keep identical prefix values when truncated.
                    let orig_end = cycle_base
                        .checked_add(next.at.as_u64())
                        .ok_or(Fault::Overflow("automation clip end tick"))?;
                    let emit_end = cycle_base
                        .checked_add(cycle_limit)
                        .ok_or(Fault::Overflow("automation clip end tick"))?;
                    source_storage::push(
                        out,
                        AutomationSegment {
                            orig_start_tick: SongTick::new(abs_start),
                            orig_end_tick: SongTick::new(orig_end),
                            emit_end_tick: SongTick::new(emit_end),
                            start_val,
                            end_val: next.value.as_normalized().as_f32(),
                            curve: pt.curve,
                            emit_end: true,
                        },
                        "automation segments",
                    )?;
                    break;
                }
                Some(next) => {
                    let abs_end = cycle_base
                        .checked_add(next.at.as_u64())
                        .ok_or(Fault::Overflow("automation clip end tick"))?;
                    source_storage::push(
                        out,
                        AutomationSegment {
                            orig_start_tick: SongTick::new(abs_start),
                            orig_end_tick: SongTick::new(abs_end),
                            emit_end_tick: SongTick::new(abs_end),
                            start_val,
                            end_val: next.value.as_normalized().as_f32(),
                            curve: pt.curve,
                            emit_end: false,
                        },
                        "automation segments",
                    )?;
                }
            }
        }
        if matches!(loop_mode, LoopMode::Clip) {
            break;
        }
        cycle_start = cycle_start
            .checked_add(clip_len)
            .ok_or(Fault::Overflow("automation loop cycle"))?;
    }
    Ok(out.len() - start_len)
}

pub(super) fn automates_master_volume(snapshot: &ProjectSnapshot) -> bool {
    let data = snapshot.document().data();
    let master_id = data.master.id;
    let is_master_vol = |target: &AbsoluteTarget| {
        target.owner == TargetOwner::Bus(master_id)
            && matches!(&target.parameter, ParameterSelector::Native(k) if k.as_str() == "volume")
    };
    if data
        .automation
        .iter()
        .any(|l| !l.points.is_empty() && is_master_vol(&l.target))
    {
        return true;
    }
    for track in &data.tracks {
        match track {
            Track::Instrument(t) => {
                if t.automation.iter().any(|l| {
                    !l.points.is_empty()
                        && matches!(&l.target, TrackLaneTarget::Absolute(abs) if is_master_vol(abs))
                }) {
                    return true;
                }
            }
            Track::Automation(t) if t.enabled => {
                for lane in &t.automation {
                    if lane.points.is_empty() {
                        continue;
                    }
                    let hits = match &lane.target {
                        TrackLaneTarget::Absolute(abs) => is_master_vol(abs),
                        TrackLaneTarget::ThisTarget(param) => t
                            .target
                            .as_ref()
                            .is_some_and(|owner| {
                                *owner == TargetOwner::Bus(master_id)
                                    && matches!(param, ParameterSelector::Native(k) if k.as_str() == "volume")
                            }),
                    };
                    if hits {
                        return true;
                    }
                }
            }
            Track::Automation(_) => {}
        }
    }
    for placement in &data.placements {
        let (placement_id, lanes): (synth_project_v2::identity::PlacementId, &[ClipLane]) =
            match placement {
                Placement::Pattern(pp) => {
                    let Some(pattern) = data.patterns.iter().find(|p| p.id == pp.pattern) else {
                        continue;
                    };
                    (pp.id, &pattern.automation)
                }
                Placement::Automation(ap) => {
                    let enabled = data.tracks.iter().find_map(|t| match t {
                        Track::Automation(at) if at.id == ap.track => Some(at.enabled),
                        Track::Instrument(it) if it.id == ap.track => Some(true),
                        _ => None,
                    });
                    if !enabled.unwrap_or(false) {
                        continue;
                    }
                    let Some(clip) = data.automation_clips.iter().find(|c| c.id == ap.clip) else {
                        continue;
                    };
                    (ap.id, &clip.lanes)
                }
            };
        for lane in lanes {
            if lane.points.is_empty() {
                continue;
            }
            if let Ok(ClipTargetResolution::Resolved(ResolvedClipTarget::BoundTarget {
                owner,
                parameter,
            })) = snapshot
                .document()
                .resolve_clip_target(placement_id, lane.id)
                && owner == TargetOwner::Bus(master_id)
                && matches!(parameter, ParameterSelector::Native(k) if k.as_str() == "volume")
            {
                return true;
            }
        }
    }
    false
}

pub(super) fn has_automation(snapshot: &ProjectSnapshot) -> bool {
    let data = snapshot.document().data();
    !data.automation.is_empty()
        || data.tracks.iter().any(|t| match t {
            Track::Instrument(t) => !t.automation.is_empty(),
            Track::Automation(t) => t.enabled && !t.automation.is_empty(),
        })
        || data.placements.iter().any(|p| match p {
            Placement::Automation(_) => true,
            Placement::Pattern(pp) => data
                .patterns
                .iter()
                .find(|pat| pat.id == pp.pattern)
                .is_some_and(|pat| !pat.automation.is_empty()),
        })
}

fn first_staggered_sample(p0: u64, step_frames: u64, phase_frames: u64) -> Option<u64> {
    let rem = p0 % step_frames;
    let delta = if phase_frames > rem {
        phase_frames - rem
    } else {
        (step_frames - rem).checked_add(phase_frames)?
    };
    p0.checked_add(delta)
}

fn staggered_sample_count(p0: u64, end: u64, step_frames: u64, phase_frames: u64) -> u64 {
    let Some(first) = first_staggered_sample(p0, step_frames, phase_frames) else {
        return 0;
    };
    if first >= end {
        return 0;
    }
    ((end - 1 - first) / step_frames) + 1
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_events(
    snapshot: &ProjectSnapshot,
    plan: &CompiledPlan,
    authored: &NativeBindings<NodeId, CoreNode>,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    tempo_map: &TempoMap,
    stop_tick: Option<SongTick>,
    quote: AutomationStorageQuote,
    reserved_note_events: usize,
) -> Result<Vec<ExactPlanEvent>> {
    if !has_automation(snapshot) || quote.max_segments().get() == 0 {
        return Ok(Vec::new());
    }
    let data = snapshot.document().data();
    let mut lanes: Vec<ExpandedLane> =
        source_storage::reserve(quote.max_lanes(), "automation lanes")?;
    let mut all_slots: Vec<(ParameterSlot, ValueMap)> =
        source_storage::reserve(quote.max_slots(), "automation target slots")?;
    let mut all_segments: Vec<AutomationSegment> =
        source_storage::reserve(quote.max_segments(), "automation segments")?;

    // 1. Project-level automation lanes.
    for lane in &data.automation {
        if lane.points.is_empty() {
            continue;
        }
        let slot_start = all_slots.len();
        let slot_len = resolve_absolute_target(
            snapshot,
            plan,
            authored,
            derived,
            &lane.target,
            &mut all_slots,
        )?;
        let seg_start = all_segments.len();
        let seg_len = expand_absolute_segments(&lane.points, &mut all_segments)?;
        source_storage::push(
            &mut lanes,
            ExpandedLane {
                slot_start,
                slot_len,
                seg_start,
                seg_len,
                phase_bucket: 0,
            },
            "automation lanes",
        )?;
    }

    // 2. Track-level automation lanes (instrument tracks & enabled automation tracks).
    for track in &data.tracks {
        match track {
            Track::Instrument(t) => {
                for lane in &t.automation {
                    if lane.points.is_empty() {
                        continue;
                    }
                    let target = match &lane.target {
                        TrackLaneTarget::Absolute(abs) => abs.clone(),
                        TrackLaneTarget::ThisTarget(param) => AbsoluteTarget {
                            owner: TargetOwner::Track(t.id),
                            parameter: param.clone(),
                        },
                    };
                    let slot_start = all_slots.len();
                    let slot_len = resolve_absolute_target(
                        snapshot,
                        plan,
                        authored,
                        derived,
                        &target,
                        &mut all_slots,
                    )?;
                    let seg_start = all_segments.len();
                    let seg_len = expand_absolute_segments(&lane.points, &mut all_segments)?;
                    source_storage::push(
                        &mut lanes,
                        ExpandedLane {
                            slot_start,
                            slot_len,
                            seg_start,
                            seg_len,
                            phase_bucket: 0,
                        },
                        "automation lanes",
                    )?;
                }
            }
            Track::Automation(t) => {
                if !t.enabled {
                    continue;
                }
                for lane in &t.automation {
                    if lane.points.is_empty() {
                        continue;
                    }
                    let target = match &lane.target {
                        TrackLaneTarget::Absolute(abs) => abs.clone(),
                        TrackLaneTarget::ThisTarget(param) => {
                            let owner = t.target.clone().ok_or_else(|| {
                                unsupported(t.id, "unbound automation track target")
                            })?;
                            AbsoluteTarget {
                                owner,
                                parameter: param.clone(),
                            }
                        }
                    };
                    let slot_start = all_slots.len();
                    let slot_len = resolve_absolute_target(
                        snapshot,
                        plan,
                        authored,
                        derived,
                        &target,
                        &mut all_slots,
                    )?;
                    let seg_start = all_segments.len();
                    let seg_len = expand_absolute_segments(&lane.points, &mut all_segments)?;
                    source_storage::push(
                        &mut lanes,
                        ExpandedLane {
                            slot_start,
                            slot_len,
                            seg_start,
                            seg_len,
                            phase_bucket: 0,
                        },
                        "automation lanes",
                    )?;
                }
            }
        }
    }

    // 3. Pattern & Automation clip placements.
    for placement in &data.placements {
        match placement {
            Placement::Pattern(pp) => {
                let pattern = data
                    .patterns
                    .iter()
                    .find(|p| p.id == pp.pattern)
                    .ok_or_else(|| unsupported(pp.id, "pattern"))?;
                if pattern.automation.is_empty() {
                    continue;
                }
                let clip_len = pattern.length.as_u64();
                let placed_span = pp.length_override.map_or(clip_len, |v| v.as_u64());
                for lane in &pattern.automation {
                    if lane.points.is_empty() {
                        continue;
                    }
                    let seg_start = all_segments.len();
                    let seg_len = expand_clip_segments(
                        lane,
                        ClipWindow {
                            start: pp.start,
                            clip_len,
                            placed_span,
                            loop_mode: pp.loop_mode,
                            stop_tick,
                        },
                        &mut all_segments,
                    )?;
                    if seg_len == 0 {
                        continue;
                    }
                    let slot_start = all_slots.len();
                    let slot_len = resolve_clip_lane(
                        snapshot,
                        plan,
                        authored,
                        derived,
                        pp.id,
                        lane,
                        &mut all_slots,
                    )?;
                    source_storage::push(
                        &mut lanes,
                        ExpandedLane {
                            slot_start,
                            slot_len,
                            seg_start,
                            seg_len,
                            phase_bucket: 0,
                        },
                        "automation lanes",
                    )?;
                }
            }
            Placement::Automation(ap) => {
                let enabled = data.tracks.iter().find_map(|t| match t {
                    Track::Automation(at) if at.id == ap.track => Some(at.enabled),
                    Track::Instrument(it) if it.id == ap.track => Some(true),
                    _ => None,
                });
                if !enabled.unwrap_or(false) {
                    continue;
                }
                let clip = data
                    .automation_clips
                    .iter()
                    .find(|c| c.id == ap.clip)
                    .ok_or_else(|| unsupported(ap.id, "automation clip"))?;
                let clip_len = clip.length.as_u64();
                let placed_span = ap.length_override.map_or(clip_len, |v| v.as_u64());
                for lane in &clip.lanes {
                    if lane.points.is_empty() {
                        continue;
                    }
                    let seg_start = all_segments.len();
                    let seg_len = expand_clip_segments(
                        lane,
                        ClipWindow {
                            start: ap.start,
                            clip_len,
                            placed_span,
                            loop_mode: ap.loop_mode,
                            stop_tick,
                        },
                        &mut all_segments,
                    )?;
                    if seg_len == 0 {
                        continue;
                    }
                    let slot_start = all_slots.len();
                    let slot_len = resolve_clip_lane(
                        snapshot,
                        plan,
                        authored,
                        derived,
                        ap.id,
                        lane,
                        &mut all_slots,
                    )?;
                    source_storage::push(
                        &mut lanes,
                        ExpandedLane {
                            slot_start,
                            slot_len,
                            seg_start,
                            seg_len,
                            phase_bucket: 0,
                        },
                        "automation lanes",
                    )?;
                }
            }
        }
    }

    if lanes.is_empty() {
        return Ok(Vec::new());
    }

    let stop_pos = match stop_tick {
        Some(tick) => Some(tempo_map.position_of(MusicalTick::new(tick.as_u64()))?),
        None => None,
    };

    // Pre-project segment endpoints once into a single flat pre-quoted buffer so we can compute
    // exact ramp strides within both compiled_event_share and quote.max_events().
    let mut seg_frames: Vec<(u64, u64)> =
        source_storage::reserve(quote.max_segments(), "automation segment frames")?;
    let mut breakpoint_events = 0usize;
    let mut total_ramp_slot_frames = 0u128;
    for lane in &lanes {
        let slot_count = lane.slot_len;
        let segs = &all_segments[lane.seg_start..lane.seg_start + lane.seg_len];
        for seg in segs {
            let p0 = tempo_map
                .position_of(MusicalTick::new(seg.orig_start_tick.as_u64()))?
                .as_u64();
            let p1 = tempo_map
                .position_of(MusicalTick::new(seg.emit_end_tick.as_u64()))?
                .as_u64();
            source_storage::push(&mut seg_frames, (p0, p1), "automation segment frames")?;
            if stop_pos.is_none_or(|stop| p0 < stop.as_u64()) {
                breakpoint_events = breakpoint_events.checked_add(slot_count).ok_or(
                    source_storage::SourceStorageError::Capacity {
                        name: "automation raw events",
                        limit: quote.max_events(),
                    },
                )?;
            }
            if seg.emit_end && stop_pos.is_none_or(|stop| p1 < stop.as_u64()) {
                breakpoint_events = breakpoint_events.checked_add(slot_count).ok_or(
                    source_storage::SourceStorageError::Capacity {
                        name: "automation raw events",
                        limit: quote.max_events(),
                    },
                )?;
            }
            if !matches!(seg.curve, AutomationCurve::Step) && p1 > p0 {
                let end = stop_pos.map_or(p1, |stop| p1.min(stop.as_u64()));
                if end > p0 {
                    total_ramp_slot_frames = total_ramp_slot_frames
                        .saturating_add(u128::from(end - p0).saturating_mul(slot_count as u128));
                }
            }
        }
    }

    let max_events = quote.max_events().get();
    if breakpoint_events > max_events {
        return Err(source_storage::SourceStorageError::Capacity {
            name: "automation raw events",
            limit: quote.max_events(),
        }
        .into());
    }

    // Respect compiled_event_share and the quoted event budget (minus reserved note events)
    // by packing whole lanes (keeping channel fader + post-fader sends synchronized) into
    // quantum phase buckets and choosing a stride that preserves ramp interpolation.
    let share = usize::try_from(plan.compiled_event_share().get()).unwrap_or(1);
    let budget_per_quantum = (share / 2).max(1);
    let mut cur_bucket = 0u64;
    let mut cur_load = 0usize;
    for lane in &mut lanes {
        if cur_load > 0 && cur_load.saturating_add(lane.slot_len) > budget_per_quantum {
            cur_bucket = cur_bucket.saturating_add(1);
            cur_load = 0;
        }
        lane.phase_bucket = cur_bucket;
        cur_load = cur_load.saturating_add(lane.slot_len);
    }
    let min_buckets = cur_bucket.saturating_add(1);
    let mut stride_quanta = min_buckets;
    let min_step_at_buckets = min_buckets
        .checked_mul(u64::from(QUANTUM_FRAMES))
        .ok_or(Fault::Overflow("automation step frames"))?;
    let mut ramped_slots_needing_interior = 0usize;
    for lane in &lanes {
        let phase_frames = lane
            .phase_bucket
            .checked_mul(u64::from(QUANTUM_FRAMES))
            .ok_or(Fault::Overflow("automation phase frames"))?;
        let segs = &all_segments[lane.seg_start..lane.seg_start + lane.seg_len];
        let frames = &seg_frames[lane.seg_start..lane.seg_start + lane.seg_len];
        for (seg, &(p0, emit_p1)) in segs.iter().zip(frames.iter()) {
            let orig_span = seg
                .orig_end_tick
                .as_u64()
                .saturating_sub(seg.orig_start_tick.as_u64());
            let end = stop_pos.map_or(emit_p1, |stop| emit_p1.min(stop.as_u64()));
            if !matches!(seg.curve, AutomationCurve::Step)
                && end > p0
                && orig_span > 0
                && staggered_sample_count(p0, end, min_step_at_buckets, phase_frames) > 0
            {
                ramped_slots_needing_interior =
                    ramped_slots_needing_interior.saturating_add(lane.slot_len);
            }
        }
    }

    let available_events = max_events.saturating_sub(reserved_note_events);
    let ramp_budget = available_events.saturating_sub(breakpoint_events);
    if ramped_slots_needing_interior > 0 {
        if ramp_budget < ramped_slots_needing_interior {
            return Err(source_storage::SourceStorageError::Capacity {
                name: "automation raw events",
                limit: quote.max_events(),
            }
            .into());
        }
        if total_ramp_slot_frames > 0 {
            let min_step_frames = total_ramp_slot_frames.div_ceil(ramp_budget as u128).max(1);
            let min_quanta = min_step_frames.div_ceil(u128::from(QUANTUM_FRAMES));
            let min_quanta = u64::try_from(min_quanta).unwrap_or(u64::MAX);
            if min_quanta > stride_quanta {
                stride_quanta = min_quanta;
            }
        }
        // Guarantee the exact staggered lane sample count fits within ramp_budget without
        // silently collapsing authored ramps to zero interior samples.
        let final_samples: u128;
        loop {
            let Some(candidate_step) = stride_quanta.checked_mul(u64::from(QUANTUM_FRAMES)) else {
                return Err(source_storage::SourceStorageError::Capacity {
                    name: "automation raw events",
                    limit: quote.max_events(),
                }
                .into());
            };
            let mut exact_samples: u128 = 0;
            for lane in &lanes {
                let phase_frames = lane
                    .phase_bucket
                    .checked_mul(u64::from(QUANTUM_FRAMES))
                    .ok_or(Fault::Overflow("automation phase frames"))?;
                let segs = &all_segments[lane.seg_start..lane.seg_start + lane.seg_len];
                let frames = &seg_frames[lane.seg_start..lane.seg_start + lane.seg_len];
                for (seg, &(p0, emit_p1)) in segs.iter().zip(frames.iter()) {
                    let orig_span = seg
                        .orig_end_tick
                        .as_u64()
                        .saturating_sub(seg.orig_start_tick.as_u64());
                    let end = stop_pos.map_or(emit_p1, |stop| emit_p1.min(stop.as_u64()));
                    if !matches!(seg.curve, AutomationCurve::Step) && end > p0 && orig_span > 0 {
                        let samples = staggered_sample_count(p0, end, candidate_step, phase_frames);
                        exact_samples = exact_samples.saturating_add(
                            u128::from(samples).saturating_mul(lane.slot_len as u128),
                        );
                    }
                }
            }
            if exact_samples <= ramp_budget as u128 {
                final_samples = exact_samples;
                break;
            }
            let Some(doubled) = stride_quanta.checked_mul(2) else {
                return Err(source_storage::SourceStorageError::Capacity {
                    name: "automation raw events",
                    limit: quote.max_events(),
                }
                .into());
            };
            stride_quanta = doubled;
        }
        if final_samples == 0 {
            return Err(source_storage::SourceStorageError::Capacity {
                name: "automation raw events",
                limit: quote.max_events(),
            }
            .into());
        }
    }
    let step_frames = if ramped_slots_needing_interior == 0 {
        u64::MAX
    } else {
        stride_quanta
            .checked_mul(u64::from(QUANTUM_FRAMES))
            .ok_or(Fault::Overflow("automation step frames"))?
    };

    let ticks_per_beat = f64::from(synth_engine_v2::tempo::TICKS_PER_QUARTER);

    // Collect (position, lane_order, slot, physical_value) within pre-quoted capacity.
    let mut raw: Vec<(u64, usize, ParameterSlot, f32)> =
        source_storage::reserve(quote.max_events(), "automation raw events")?;
    for (lane_ord, lane) in lanes.iter().enumerate() {
        let lane_slots = &all_slots[lane.slot_start..lane.slot_start + lane.slot_len];
        let segs = &all_segments[lane.seg_start..lane.seg_start + lane.seg_len];
        let frames = &seg_frames[lane.seg_start..lane.seg_start + lane.seg_len];
        let phase_frames = lane
            .phase_bucket
            .checked_mul(u64::from(QUANTUM_FRAMES))
            .ok_or(Fault::Overflow("automation phase frames"))?;
        let emit_all = |raw: &mut Vec<(u64, usize, ParameterSlot, f32)>,
                        pos: u64,
                        unit_val: f32|
         -> Result<()> {
            if let Some(stop) = stop_pos
                && pos >= stop.as_u64()
            {
                return Ok(());
            }
            for &(slot, map) in lane_slots {
                source_storage::push(
                    raw,
                    (pos, lane_ord, slot, map.map(unit_val)),
                    "automation raw events",
                )?;
            }
            Ok(())
        };
        for (seg, &(p0, emit_p1)) in segs.iter().zip(frames.iter()) {
            emit_all(&mut raw, p0, seg.start_val)?;
            let orig_span = seg
                .orig_end_tick
                .as_u64()
                .saturating_sub(seg.orig_start_tick.as_u64());
            let end = stop_pos.map_or(emit_p1, |stop| emit_p1.min(stop.as_u64()));
            if !matches!(seg.curve, AutomationCurve::Step)
                && end > p0
                && orig_span > 0
                && step_frames < u64::MAX
            {
                let orig_start = seg.orig_start_tick.as_u64() as f64;
                let orig_span_f64 = orig_span as f64;
                let mut next_pos = first_staggered_sample(p0, step_frames, phase_frames);
                while let Some(pos) = next_pos {
                    if pos >= end {
                        break;
                    }
                    // Evaluate musical progress in tick space via TempoMap so ramps stay true
                    // across tempo steps/ramps and preserve original nonlinear curve shapes
                    // even when clipped, emitting every fan-out slot together at `pos`.
                    let sample_tick = tempo_map.beats_at(PlanPosition::new(pos)) * ticks_per_beat;
                    let frac = ((sample_tick - orig_start) / orig_span_f64).clamp(0.0, 1.0);
                    let val = evaluate_curve(seg.start_val, seg.end_val, frac, seg.curve);
                    emit_all(&mut raw, pos, val)?;
                    next_pos = pos.checked_add(step_frames);
                }
            }
            if seg.emit_end && orig_span > 0 {
                let emit_span = seg
                    .emit_end_tick
                    .as_u64()
                    .saturating_sub(seg.orig_start_tick.as_u64());
                let end_frac = (emit_span as f64 / orig_span as f64).clamp(0.0, 1.0);
                let end_val = evaluate_curve(seg.start_val, seg.end_val, end_frac, seg.curve);
                emit_all(&mut raw, emit_p1, end_val)?;
            }
        }
    }

    // Sort by (position, slot index, lane_ord) to deduplicate same-(position, slot) keeping the last writer.
    raw.sort_by_key(|&(pos, lane_ord, slot, _)| (pos, slot.index(), lane_ord));
    let mut deduped: Vec<(u64, usize, ParameterSlot, f32)> = source_storage::reserve(
        source_storage::SourceStorageEntries::new(raw.len()),
        "automation deduped events",
    )?;
    for entry in raw {
        if let Some(last) = deduped.last_mut()
            && last.0 == entry.0
            && last.2 == entry.2
        {
            *last = entry;
        } else {
            source_storage::push(&mut deduped, entry, "automation deduped events")?;
        }
    }
    // Re-sort strictly by (position, lane_ord, slot) for deterministic emission order.
    deduped.sort_by_key(|&(pos, lane_ord, slot, _)| (pos, lane_ord, slot.index()));

    let mut events = source_storage::reserve(
        source_storage::SourceStorageEntries::new(deduped.len()),
        "automation exact events",
    )?;
    for (pos, _, slot, value) in deduped {
        let param_val = ParameterValue::new(value)?;
        source_storage::push(
            &mut events,
            ExactPlanEvent::new(
                PlanPosition::new(pos),
                ExactCompiledPayload::SetParameter {
                    slot,
                    value: param_val,
                },
            ),
            "automation exact events",
        )?;
    }
    Ok(events)
}
