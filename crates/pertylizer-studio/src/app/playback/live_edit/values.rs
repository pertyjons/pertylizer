//! Reads parameter values from a snapshot.
use super::*;

fn read_node_field(node: &GraphNode, path: &str) -> Option<f32> {
    match (&node.definition, path) {
        (NodeDefinition::Filter(f), "/cutoff") => Some(f.cutoff.as_hertz().as_f32()),
        (NodeDefinition::Filter(f), "/resonance") => Some(f.resonance.as_normalized().as_f32()),
        (NodeDefinition::Oscillator(o), "/level") => Some(o.level.as_gain().as_f32()),
        (NodeDefinition::Amplifier(a), "/level") => Some(a.level.as_gain().as_f32()),
        (NodeDefinition::Amplifier(a), "/pan") => Some(a.pan.as_f32()),
        (NodeDefinition::Lfo(l), "/rate") => Some(l.rate.as_hertz().as_f32()),
        (NodeDefinition::Lfo(l), "/depth") => Some(l.depth.as_normalized().as_f32()),
        (NodeDefinition::Envelope(e), "/attack") => Some(e.attack.as_seconds().as_f32()),
        (NodeDefinition::Envelope(e), "/decay") => Some(e.decay.as_seconds().as_f32()),
        (NodeDefinition::Envelope(e), "/sustain") => Some(e.sustain.as_normalized().as_f32()),
        (NodeDefinition::Envelope(e), "/release") => Some(e.release.as_seconds().as_f32()),
        (NodeDefinition::Envelope(e), "/velocity_sensitivity") => {
            Some(e.velocity_sensitivity.as_normalized().as_f32())
        }
        (NodeDefinition::Sampler(s), "/level") => Some(s.level.as_gain().as_f32()),
        (NodeDefinition::Sampler(s), "/velocity_sensitivity") => {
            Some(s.velocity_sensitivity.as_normalized().as_f32())
        }
        (NodeDefinition::Distortion(d), "/drive") => Some(d.drive.as_normalized().as_f32()),
        (NodeDefinition::Distortion(d), "/tone") => Some(d.tone.as_normalized().as_f32()),
        (NodeDefinition::Distortion(d), "/mix") => Some(d.mix.as_normalized().as_f32()),
        (NodeDefinition::Delay(d), "/time_left") => Some(d.time_left.as_seconds().as_f32()),
        (NodeDefinition::Delay(d), "/time_right") => Some(d.time_right.as_seconds().as_f32()),
        (NodeDefinition::Delay(d), "/feedback") => Some(d.feedback.as_normalized().as_f32()),
        (NodeDefinition::Delay(d), "/mix") => Some(d.mix.as_normalized().as_f32()),
        (NodeDefinition::Delay(d), "/high_cut_position") => {
            Some(d.high_cut_position.as_normalized().as_f32())
        }
        (NodeDefinition::SpectralBlur(s), "/freeze") => Some(if s.freeze { 1.0 } else { 0.0 }),
        (NodeDefinition::GranularFx(g), "/freeze") => Some(if g.freeze { 1.0 } else { 0.0 }),
        (NodeDefinition::Script(s), p) => {
            let id: u16 = p.strip_prefix("/parameters/")?.parse().ok()?;
            s.parameter_state()
                .values()
                .iter()
                .find(|entry| entry.id.as_u16() == id)
                .map(|entry| entry.value.as_f32())
        }
        _ => None,
    }
}

/// Resolve a Script parameter's effective value (stored value or declaration default)
/// and whether it lies within the active declaration's range.
pub(super) fn script_field_value(
    snapshot: &ProjectSnapshot,
    node: synth_project_v2::identity::NodeId,
    path: &str,
) -> Option<(f32, bool)> {
    let (_, _, owner) = synth_project_v2::authoring::parameter_fields::nodes(snapshot.document())
        .find(|(_, id, _)| *id == node)?;
    let descriptor = owner
        .descriptors()
        .ok()?
        .into_iter()
        .find(|d| d["path"].as_str() == Some(path))?;
    let value: f32 = serde_json::from_value(descriptor["native_value"].clone()).ok()?;
    let in_range = descriptor["playback_diagnostic"].is_null();
    Some((value, in_range))
}

/// Read the currently committed document value for any live target (used for Escape/cancel restore).
pub(in crate::app::playback) fn read_target_value(
    snapshot: &ProjectSnapshot,
    target: &LiveParameterTarget,
) -> Option<ParameterValue> {
    let data = snapshot.document().data();
    let raw = match target {
        LiveParameterTarget::NodeField { node, path } => data
            .instruments
            .iter()
            .flat_map(|i| {
                i.patch
                    .graph
                    .nodes
                    .iter()
                    .chain(i.channel.inserts.nodes.iter())
            })
            .chain(data.returns.iter().flat_map(|b| b.effects.nodes.iter()))
            .chain(data.master.effects.nodes.iter())
            .find(|n| n.id == *node)
            .and_then(|n| {
                read_node_field(n, path).or_else(|| {
                    matches!(n.definition, NodeDefinition::Script(_))
                        .then(|| script_field_value(snapshot, *node, path).map(|(v, _)| v))
                        .flatten()
                })
            })?,
        LiveParameterTarget::TrackMix { track, parameter } => {
            data.tracks.iter().find_map(|t| match t {
                Track::Instrument(inst) if inst.id == *track => Some(match parameter {
                    MixParameter::Volume => inst.mix.volume.as_normalized().as_f32(),
                    MixParameter::Pan => inst.mix.pan.as_f32(),
                    MixParameter::Mute => return None,
                }),
                _ => None,
            })?
        }
        LiveParameterTarget::ChannelMix { channel, parameter } => data
            .instruments
            .iter()
            .find(|i| i.channel.id == *channel)
            .and_then(|i| match parameter {
                MixParameter::Volume => Some(i.channel.mix.volume.as_normalized().as_f32()),
                MixParameter::Pan => Some(i.channel.mix.pan.as_f32()),
                MixParameter::Mute => None,
            })?,
        LiveParameterTarget::TrackSend { track, target, .. } => {
            data.tracks.iter().find_map(|t| match t {
                Track::Instrument(inst) if inst.id == *track => inst
                    .sends
                    .iter()
                    .find(|s| s.target == *target)
                    .map(|s| s.level.as_normalized().as_f32()),
                _ => None,
            })?
        }
        LiveParameterTarget::ReturnMix { bus, parameter } => data
            .returns
            .iter()
            .find(|b| b.id == *bus)
            .and_then(|b| match parameter {
                MixParameter::Volume => Some(b.mix.volume.as_normalized().as_f32()),
                MixParameter::Pan => Some(b.mix.pan.as_f32()),
                MixParameter::Mute => None,
            })?,
        LiveParameterTarget::MasterVolume { bus } if data.master.id == *bus => {
            data.master.volume.as_gain().as_f32()
        }
        LiveParameterTarget::MasterVolume { .. } => return None,
        LiveParameterTarget::InstanceTrim { instrument } => data
            .instruments
            .iter()
            .find(|i| i.id == *instrument)
            .map(|i| i.trim.as_gain().as_f32())?,
        LiveParameterTarget::PatchTrim { patch } => data
            .instruments
            .iter()
            .find(|i| i.patch.id == *patch)
            .map(|i| i.patch.output_trim.as_gain().as_f32())?,
    };
    pv(raw)
}
