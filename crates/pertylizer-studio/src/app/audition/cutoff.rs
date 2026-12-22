//! Cold live-parameter control lane. Neither the device callback nor the engine takes this lock.
use std::{
    collections::BTreeMap,
    sync::{
        Mutex,
        atomic::{AtomicU64, Ordering},
    },
};
use synth_engine_v2::host::live::UpdateVersion;
use synth_native_render::owned_patch::jobs::{
    ArrangementPlayback, LiveParameterTarget, ParameterValue, SendParameter,
};
use synth_project_v2::{
    authoring::{
        jobs::{JobError, JobStage},
        revision::{ProjectRevision, ProjectSnapshot},
    },
    document::Track,
    graph::{GraphNode, NodeDefinition},
    identity::InstrumentId,
    timeline::MixParameter,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Phase {
    Preview,
    Restored,
    Committed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Scope {
    Instrument(InstrumentId),
    Arrangement,
}

#[derive(Clone, Debug)]
pub(super) struct Edit {
    pub phase: Phase,
    pub revision: ProjectRevision,
    pub target: LiveParameterTarget,
    pub value: ParameterValue,
}

pub(super) fn format_applied(edit: &Edit) -> String {
    let phase = match edit.phase {
        Phase::Committed => "applied",
        Phase::Preview => "preview",
        Phase::Restored => "restored",
    };
    let val = edit.value.as_f32();
    if let Some(node) = edit.target.cutoff_node() {
        return format!("Cutoff {val} Hz {phase} · Filter {}", node.as_u64());
    }
    match &edit.target {
        LiveParameterTarget::NodeField { node, path } => {
            format!(
                "{} {val} {phase} · Node {}",
                path.trim_start_matches('/'),
                node.as_u64()
            )
        }
        LiveParameterTarget::TrackMix { track, parameter } => {
            format!(
                "Track {} {} {val} {phase}",
                track.as_u64(),
                mix_name(*parameter)
            )
        }
        LiveParameterTarget::ChannelMix { channel, parameter } => {
            format!(
                "Channel {} {} {val} {phase}",
                channel.as_u64(),
                mix_name(*parameter)
            )
        }
        LiveParameterTarget::TrackSend { track, target, .. } => {
            format!(
                "Track {} send {} {val} {phase}",
                track.as_u64(),
                target.as_u64()
            )
        }
        LiveParameterTarget::ReturnMix { bus, parameter } => {
            format!(
                "Return {} {} {val} {phase}",
                bus.as_u64(),
                mix_name(*parameter)
            )
        }
        LiveParameterTarget::MasterVolume { .. } => {
            format!("Master volume {val} {phase}")
        }
        LiveParameterTarget::InstanceTrim { instrument } => {
            format!("Instrument {} trim {val} {phase}", instrument.as_u64())
        }
        LiveParameterTarget::PatchTrim { patch } => {
            format!("Patch {} trim {val} {phase}", patch.as_u64())
        }
    }
}

pub(super) fn format_rejection(target: &LiveParameterTarget, reason: &str) -> String {
    if let Some(node) = target.cutoff_node() {
        return format!(
            "Filter {} · Cutoff preview skipped · {reason}",
            node.as_u64()
        );
    }
    match target {
        LiveParameterTarget::NodeField { node, path } => {
            format!(
                "Node {} {} · Live preview skipped · {reason}",
                node.as_u64(),
                path.trim_start_matches('/')
            )
        }
        LiveParameterTarget::TrackMix { track, parameter } => {
            format!(
                "Track {} {} · Live preview skipped · {reason}",
                track.as_u64(),
                mix_name(*parameter)
            )
        }
        LiveParameterTarget::ChannelMix { channel, parameter } => {
            format!(
                "Channel {} {} · Live preview skipped · {reason}",
                channel.as_u64(),
                mix_name(*parameter)
            )
        }
        LiveParameterTarget::TrackSend { track, target, .. } => {
            format!(
                "Track {} send {} · Live preview skipped · {reason}",
                track.as_u64(),
                target.as_u64()
            )
        }
        LiveParameterTarget::ReturnMix { bus, parameter } => {
            format!(
                "Return {} {} · Live preview skipped · {reason}",
                bus.as_u64(),
                mix_name(*parameter)
            )
        }
        LiveParameterTarget::MasterVolume { .. } => {
            format!("Master volume · Live preview skipped · {reason}")
        }
        LiveParameterTarget::InstanceTrim { instrument } => {
            format!(
                "Instrument {} trim · Live preview skipped · {reason}",
                instrument.as_u64()
            )
        }
        LiveParameterTarget::PatchTrim { patch } => {
            format!(
                "Patch {} trim · Live preview skipped · {reason}",
                patch.as_u64()
            )
        }
    }
}

fn mix_name(param: MixParameter) -> &'static str {
    match param {
        MixParameter::Volume => "volume",
        MixParameter::Pan => "pan",
        MixParameter::Mute => "mute",
    }
}

fn pv(value: f32) -> Option<ParameterValue> {
    ParameterValue::new(value).ok()
}

fn push_if_changed<T: PartialEq + Copy>(
    edits: &mut Vec<Edit>,
    revision: ProjectRevision,
    target: LiveParameterTarget,
    old_field: &mut T,
    new_field: T,
    to_f32: impl FnOnce(T) -> f32,
) {
    if *old_field != new_field
        && let Some(value) = pv(to_f32(new_field))
    {
        *old_field = new_field;
        edits.push(Edit {
            phase: Phase::Committed,
            revision,
            target,
            value,
        });
    }
}

fn collect_node_edits(
    edits: &mut Vec<Edit>,
    after: &ProjectSnapshot,
    old_nodes: &mut [GraphNode],
    new_nodes: &[GraphNode],
) {
    let revision = after.revision();
    for (old, new) in old_nodes.iter_mut().zip(new_nodes) {
        if old.id != new.id || old == new {
            continue;
        }
        let node = old.id;
        let field = |path: &str| LiveParameterTarget::NodeField {
            node,
            path: path.to_owned(),
        };
        match (&mut old.definition, &new.definition) {
            (NodeDefinition::Filter(l), NodeDefinition::Filter(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/cutoff"),
                    &mut l.cutoff,
                    r.cutoff,
                    |v| v.as_hertz().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/resonance"),
                    &mut l.resonance,
                    r.resonance,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Oscillator(l), NodeDefinition::Oscillator(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/level"),
                    &mut l.level,
                    r.level,
                    |v| v.as_gain().as_f32(),
                );
            }
            (NodeDefinition::Amplifier(l), NodeDefinition::Amplifier(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/level"),
                    &mut l.level,
                    r.level,
                    |v| v.as_gain().as_f32(),
                );
                push_if_changed(edits, revision, field("/pan"), &mut l.pan, r.pan, |v| {
                    v.as_f32()
                });
            }
            (NodeDefinition::Lfo(l), NodeDefinition::Lfo(r)) => {
                push_if_changed(edits, revision, field("/rate"), &mut l.rate, r.rate, |v| {
                    v.as_hertz().as_f32()
                });
                push_if_changed(
                    edits,
                    revision,
                    field("/depth"),
                    &mut l.depth,
                    r.depth,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Envelope(l), NodeDefinition::Envelope(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/attack"),
                    &mut l.attack,
                    r.attack,
                    |v| v.as_seconds().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/decay"),
                    &mut l.decay,
                    r.decay,
                    |v| v.as_seconds().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/sustain"),
                    &mut l.sustain,
                    r.sustain,
                    |v| v.as_normalized().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/release"),
                    &mut l.release,
                    r.release,
                    |v| v.as_seconds().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/velocity_sensitivity"),
                    &mut l.velocity_sensitivity,
                    r.velocity_sensitivity,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Sampler(l), NodeDefinition::Sampler(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/level"),
                    &mut l.level,
                    r.level,
                    |v| v.as_gain().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/velocity_sensitivity"),
                    &mut l.velocity_sensitivity,
                    r.velocity_sensitivity,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Distortion(l), NodeDefinition::Distortion(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/drive"),
                    &mut l.drive,
                    r.drive,
                    |v| v.as_normalized().as_f32(),
                );
                push_if_changed(edits, revision, field("/tone"), &mut l.tone, r.tone, |v| {
                    v.as_normalized().as_f32()
                });
                push_if_changed(edits, revision, field("/mix"), &mut l.mix, r.mix, |v| {
                    v.as_normalized().as_f32()
                });
            }
            (NodeDefinition::Delay(l), NodeDefinition::Delay(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/time_left"),
                    &mut l.time_left,
                    r.time_left,
                    |v| v.as_seconds().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/time_right"),
                    &mut l.time_right,
                    r.time_right,
                    |v| v.as_seconds().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field("/feedback"),
                    &mut l.feedback,
                    r.feedback,
                    |v| v.as_normalized().as_f32(),
                );
                push_if_changed(edits, revision, field("/mix"), &mut l.mix, r.mix, |v| {
                    v.as_normalized().as_f32()
                });
                push_if_changed(
                    edits,
                    revision,
                    field("/high_cut_position"),
                    &mut l.high_cut_position,
                    r.high_cut_position,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::SpectralBlur(l), NodeDefinition::SpectralBlur(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/freeze"),
                    &mut l.freeze,
                    r.freeze,
                    |v| {
                        if v { 1.0 } else { 0.0 }
                    },
                );
            }
            (NodeDefinition::GranularFx(l), NodeDefinition::GranularFx(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field("/freeze"),
                    &mut l.freeze,
                    r.freeze,
                    |v| {
                        if v { 1.0 } else { 0.0 }
                    },
                );
            }
            (NodeDefinition::Script(l), NodeDefinition::Script(r)) => {
                let left_vals: BTreeMap<_, _> = l
                    .parameter_state()
                    .values()
                    .iter()
                    .map(|entry| (entry.id, entry.value))
                    .collect();
                let right_vals: BTreeMap<_, _> = r
                    .parameter_state()
                    .values()
                    .iter()
                    .map(|entry| (entry.id, entry.value))
                    .collect();
                // Any removed stored value must revert to its declaration default, so fall back
                // to full compilation rather than leaving the old runtime value playing.
                if !left_vals.keys().all(|id| right_vals.contains_key(id)) {
                    continue;
                }
                let mut pending = Vec::new();
                let mut valid = true;
                for entry in r.parameter_state().values() {
                    if left_vals.get(&entry.id) != Some(&entry.value) {
                        let path = format!("/parameters/{}", entry.id.as_u16());
                        let in_range =
                            script_field_value(after, node, &path).is_some_and(|(_, ok)| ok);
                        let Some(value) = in_range.then(|| pv(entry.value.as_f32())).flatten()
                        else {
                            valid = false;
                            break;
                        };
                        pending.push(Edit {
                            phase: Phase::Committed,
                            revision,
                            target: LiveParameterTarget::NodeField { node, path },
                            value,
                        });
                    }
                }
                if valid
                    && !pending.is_empty()
                    && let Ok(updated) = l.with_values(r.parameter_state().values().to_vec())
                {
                    edits.extend(pending);
                    *l = updated;
                }
            }
            _ => {}
        }
    }
}

/// Classify a consecutive revision step whose ONLY differences are live-eligible quantum-rate
/// parameters within `scope`. Comparing the complete mutated candidate against `after` guarantees
/// any structural, routing, non-live, or newly added field change returns `None`.
pub(super) fn classify(
    before: &ProjectSnapshot,
    after: &ProjectSnapshot,
    scope: Scope,
) -> Option<Vec<Edit>> {
    let previous = before.revision();
    let revision = after.revision();
    if previous.instance() != revision.instance()
        || previous.ordinal().as_u64().checked_add(1)? != revision.ordinal().as_u64()
        || !before
            .assets()
            .iter()
            .map(|asset| (asset.id(), asset.encoding()))
            .eq(after
                .assets()
                .iter()
                .map(|asset| (asset.id(), asset.encoding())))
    {
        return None;
    }

    let mut candidate = before.document().candidate();
    let target_data = after.document().data();
    let mut edits = Vec::new();

    if candidate.instruments.len() != target_data.instruments.len() {
        return None;
    }
    for (old_inst, new_inst) in candidate
        .instruments
        .iter_mut()
        .zip(&target_data.instruments)
    {
        if old_inst.id != new_inst.id {
            return None;
        }
        if matches!(scope, Scope::Instrument(id) if id != old_inst.id) {
            continue;
        }
        collect_node_edits(
            &mut edits,
            after,
            &mut old_inst.patch.graph.nodes,
            &new_inst.patch.graph.nodes,
        );
        collect_node_edits(
            &mut edits,
            after,
            &mut old_inst.channel.inserts.nodes,
            &new_inst.channel.inserts.nodes,
        );
        push_if_changed(
            &mut edits,
            revision,
            LiveParameterTarget::InstanceTrim {
                instrument: old_inst.id,
            },
            &mut old_inst.trim,
            new_inst.trim,
            |v| v.as_gain().as_f32(),
        );
        push_if_changed(
            &mut edits,
            revision,
            LiveParameterTarget::PatchTrim {
                patch: old_inst.patch.id,
            },
            &mut old_inst.patch.output_trim,
            new_inst.patch.output_trim,
            |v| v.as_gain().as_f32(),
        );
        push_if_changed(
            &mut edits,
            revision,
            LiveParameterTarget::ChannelMix {
                channel: old_inst.channel.id,
                parameter: MixParameter::Volume,
            },
            &mut old_inst.channel.mix.volume,
            new_inst.channel.mix.volume,
            |v| v.as_normalized().as_f32(),
        );
        push_if_changed(
            &mut edits,
            revision,
            LiveParameterTarget::ChannelMix {
                channel: old_inst.channel.id,
                parameter: MixParameter::Pan,
            },
            &mut old_inst.channel.mix.pan,
            new_inst.channel.mix.pan,
            |v| v.as_f32(),
        );
    }

    if scope == Scope::Arrangement {
        if candidate.tracks.len() != target_data.tracks.len()
            || candidate.returns.len() != target_data.returns.len()
        {
            return None;
        }
        for (old_track, new_track) in candidate.tracks.iter_mut().zip(&target_data.tracks) {
            if let (Track::Instrument(l), Track::Instrument(r)) = (old_track, new_track)
                && l.id == r.id
            {
                push_if_changed(
                    &mut edits,
                    revision,
                    LiveParameterTarget::TrackMix {
                        track: l.id,
                        parameter: MixParameter::Volume,
                    },
                    &mut l.mix.volume,
                    r.mix.volume,
                    |v| v.as_normalized().as_f32(),
                );
                push_if_changed(
                    &mut edits,
                    revision,
                    LiveParameterTarget::TrackMix {
                        track: l.id,
                        parameter: MixParameter::Pan,
                    },
                    &mut l.mix.pan,
                    r.mix.pan,
                    |v| v.as_f32(),
                );
                for (ls, rs) in l.sends.iter_mut().zip(&r.sends) {
                    if ls.target == rs.target && ls.pre_fader == rs.pre_fader {
                        push_if_changed(
                            &mut edits,
                            revision,
                            LiveParameterTarget::TrackSend {
                                track: l.id,
                                target: ls.target,
                                parameter: SendParameter::Level,
                            },
                            &mut ls.level,
                            rs.level,
                            |v| v.as_normalized().as_f32(),
                        );
                    }
                }
            }
        }
        for (old_bus, new_bus) in candidate.returns.iter_mut().zip(&target_data.returns) {
            if old_bus.id != new_bus.id {
                return None;
            }
            collect_node_edits(
                &mut edits,
                after,
                &mut old_bus.effects.nodes,
                &new_bus.effects.nodes,
            );
            push_if_changed(
                &mut edits,
                revision,
                LiveParameterTarget::ReturnMix {
                    bus: old_bus.id,
                    parameter: MixParameter::Volume,
                },
                &mut old_bus.mix.volume,
                new_bus.mix.volume,
                |v| v.as_normalized().as_f32(),
            );
            push_if_changed(
                &mut edits,
                revision,
                LiveParameterTarget::ReturnMix {
                    bus: old_bus.id,
                    parameter: MixParameter::Pan,
                },
                &mut old_bus.mix.pan,
                new_bus.mix.pan,
                |v| v.as_f32(),
            );
        }
    }

    collect_node_edits(
        &mut edits,
        after,
        &mut candidate.master.effects.nodes,
        &target_data.master.effects.nodes,
    );
    push_if_changed(
        &mut edits,
        revision,
        LiveParameterTarget::MasterVolume {
            bus: candidate.master.id,
        },
        &mut candidate.master.volume,
        target_data.master.volume,
        |v| v.as_gain().as_f32(),
    );

    if edits.is_empty() || &candidate != target_data {
        return None;
    }
    Some(edits)
}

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
fn script_field_value(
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
pub(super) fn read_target_value(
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

/// Scoped to one press. Equal values within a gesture can be separate writes.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
#[must_use]
pub(super) struct PublicationId(u64);

#[derive(Clone, Debug)]
pub(super) struct Publication {
    pub id: PublicationId,
    pub edit: Edit,
    /// Highest `Phase::Committed` publication ID covered by this publication (either itself
    /// when `Committed`, or a prior `Committed` edit coalesced on the same target).
    pub covered_committed: Option<PublicationId>,
}

pub(super) struct Confirmed {
    pub latest: Option<Publication>,
    pub latest_committed: Option<PublicationId>,
}

#[derive(Default)]
pub(super) struct ArrangementSubmit {
    pub rejected_commit: Option<ProjectRevision>,
    pub dismissed_preview: bool,
}

#[derive(Default)]
struct Pending {
    last: PublicationId,
    entries: Vec<Publication>,
    cleared_overrides: Vec<LiveParameterTarget>,
}

#[derive(Default)]
pub(super) struct Lane {
    pending: Mutex<Pending>,
    receipt: Mutex<Option<Publication>>,
    /// Highest confirmed `Phase::Committed` publication ID, tracked independently of the
    /// single-slot UI status receipt so newer previews can never hide a committed confirmation.
    last_committed: AtomicU64,
    /// Highest rejected non-committed (`Preview`/`Restored`) publication ID so the UI can clear
    /// its matching `waiting` marker without disturbing newer gestures.
    last_dismissed: AtomicU64,
}

fn lane_error<T>(_: std::sync::PoisonError<T>) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: "Preview parameter queue failed".into(),
    }
}

impl Lane {
    pub fn record_committed(&self, id: PublicationId) {
        self.last_committed.fetch_max(id.0, Ordering::AcqRel);
    }

    pub fn last_committed(&self) -> PublicationId {
        PublicationId(self.last_committed.load(Ordering::Acquire))
    }

    pub fn record_dismissed(&self, id: PublicationId) {
        self.last_dismissed.fetch_max(id.0, Ordering::AcqRel);
    }

    pub fn last_dismissed(&self) -> PublicationId {
        PublicationId(self.last_dismissed.load(Ordering::Acquire))
    }

    /// One wake-up covers every newer receipt until the UI takes it.
    pub fn acknowledge(&self, publication: Publication) -> Result<bool, JobError> {
        if let Some(committed) = publication.covered_committed {
            self.record_committed(committed);
        }
        Ok(self
            .receipt
            .lock()
            .map_err(lane_error)?
            .replace(publication)
            .is_none())
    }

    pub fn take_receipt(&self) -> Result<Option<Publication>, JobError> {
        Ok(self.receipt.lock().map_err(lane_error)?.take())
    }

    pub fn publish(&self, edit: Edit) -> Result<Publication, JobError> {
        // Bound by the live parameter set, independent of drag length.
        // A drag can publish many values at the same project revision.
        // Keep the most recent publication last even across different targets.
        let mut pending = self.pending.lock().map_err(lane_error)?;
        let id = PublicationId(
            pending
                .last
                .0
                .checked_add(1)
                .ok_or(JobError::Limit("parameter publications"))?,
        );
        pending.last = id;
        let mut prior_committed = None;
        pending.entries.retain(|previous| {
            if previous.edit.target == edit.target {
                if let Some(cid) = previous.covered_committed {
                    prior_committed =
                        Some(prior_committed.map_or(cid, |old: PublicationId| old.max(cid)));
                }
                false
            } else {
                true
            }
        });
        let covered_committed = if edit.phase == Phase::Committed {
            Some(id)
        } else {
            prior_committed
        };
        let publication = Publication {
            id,
            edit,
            covered_committed,
        };
        pending
            .cleared_overrides
            .retain(|previous| previous != &publication.edit.target);
        pending.entries.push(publication.clone());
        Ok(publication)
    }

    /// Clear any pending preview entry and cached arrangement preview override for `target`
    /// when a drag ends without a valid restore value for the running plan.
    pub fn clear_override(&self, target: LiveParameterTarget) -> Result<(), JobError> {
        let mut pending = self.pending.lock().map_err(lane_error)?;
        pending.entries.retain(|previous| {
            previous.edit.target != target || previous.edit.phase == Phase::Committed
        });
        if !pending.cleared_overrides.contains(&target) {
            pending.cleared_overrides.push(target);
        }
        Ok(())
    }

    pub fn submit(
        &self,
        mut set: impl FnMut(&LiveParameterTarget, ParameterValue) -> Result<UpdateVersion, JobError>,
        batch: &mut Vec<(Publication, UpdateVersion)>,
    ) -> Result<(), JobError> {
        let changes = {
            let mut guard = self.pending.lock().map_err(lane_error)?;
            guard.cleared_overrides.clear();
            std::mem::take(&mut guard.entries)
        };
        batch.clear();
        for publication in changes {
            let version = set(&publication.edit.target, publication.edit.value)?;
            batch.push((publication, version));
        }
        Ok(())
    }

    /// Drain pending live edits onto a streaming `ArrangementPlayback`, tracking active
    /// uncommitted preview overrides (to survive concurrent structural replacements) and
    /// appending in-flight receipts to confirm once applied.
    ///
    /// When a `Phase::Restored` arrives from an older plan revision than `installed_snapshot`,
    /// the restore value is resolved from `installed_snapshot` so a stale UI cancel cannot
    /// overwrite a parameter changed by a newly installed replacement.
    ///
    /// Returns the revision of a rejected `Phase::Committed` edit (if any) so the caller can
    /// desynchronize the live lane and trigger a full background replacement instead of silently
    /// diverging from the authored document.
    pub fn submit_arrangement(
        &self,
        playback: &mut ArrangementPlayback,
        installed_snapshot: &ProjectSnapshot,
        preview_overrides: &mut BTreeMap<LiveParameterTarget, ParameterValue>,
        in_flight: &mut Vec<(Publication, UpdateVersion)>,
    ) -> Result<ArrangementSubmit, JobError> {
        let (changes, cleared) = match self.pending.try_lock() {
            Ok(mut guard) => (
                std::mem::take(&mut guard.entries),
                std::mem::take(&mut guard.cleared_overrides),
            ),
            Err(std::sync::TryLockError::WouldBlock) => return Ok(ArrangementSubmit::default()),
            Err(std::sync::TryLockError::Poisoned(_)) => {
                return Err(JobError::Execution {
                    stage: JobStage::Rendering,
                    message: "Preview parameter queue failed".into(),
                });
            }
        };
        for target in cleared {
            preview_overrides.remove(&target);
        }
        let installed_ordinal = installed_snapshot.revision().ordinal().as_u64();
        let mut outcome = ArrangementSubmit::default();
        for mut publication in changes {
            if !playback.has_live_target(&publication.edit.target) {
                preview_overrides.remove(&publication.edit.target);
                if publication.edit.phase == Phase::Committed
                    || publication.covered_committed.is_some()
                {
                    outcome.rejected_commit = Some(publication.edit.revision);
                }
                if publication.edit.phase != Phase::Committed {
                    self.record_dismissed(publication.id);
                    outcome.dismissed_preview = true;
                }
                continue;
            }
            if publication.edit.phase == Phase::Restored
                && publication.edit.revision.ordinal().as_u64() < installed_ordinal
            {
                let Some(fresh_value) =
                    read_target_value(installed_snapshot, &publication.edit.target)
                else {
                    preview_overrides.remove(&publication.edit.target);
                    self.record_dismissed(publication.id);
                    outcome.dismissed_preview = true;
                    continue;
                };
                publication.edit.value = fresh_value;
                publication.edit.revision = installed_snapshot.revision();
            }
            match playback.set_parameter(&publication.edit.target, publication.edit.value) {
                Ok(version) => {
                    match publication.edit.phase {
                        Phase::Preview => {
                            preview_overrides
                                .insert(publication.edit.target.clone(), publication.edit.value);
                        }
                        Phase::Restored | Phase::Committed => {
                            preview_overrides.remove(&publication.edit.target);
                        }
                    }
                    in_flight.retain(|(prior, _)| prior.edit.target != publication.edit.target);
                    in_flight.push((publication, version));
                }
                Err(JobError::Execution { .. }) => {
                    // Rejecting an out-of-domain preview/restore or a target dropped by a
                    // queued structural replacement must never tear down arrangement playback,
                    // while a rejected committed edit signals the UI to re-sync via replacement.
                    preview_overrides.remove(&publication.edit.target);
                    if publication.edit.phase == Phase::Committed
                        || publication.covered_committed.is_some()
                    {
                        outcome.rejected_commit = Some(publication.edit.revision);
                    }
                    if publication.edit.phase != Phase::Committed {
                        self.record_dismissed(publication.id);
                        outcome.dismissed_preview = true;
                    }
                }
                Err(error) => return Err(error),
            }
        }
        Ok(outcome)
    }
}

/// Each 256-frame render crosses four 64-frame control boundaries. Confirm every
/// submitted slot before acknowledging the latest UI publication.
pub(super) fn applied(
    applied: impl Fn(&LiveParameterTarget) -> Option<UpdateVersion>,
    batch: &[(Publication, UpdateVersion)],
) -> Result<Confirmed, JobError> {
    if batch
        .iter()
        .any(|(publication, version)| applied(&publication.edit.target) != Some(*version))
    {
        return Err(JobError::Execution {
            stage: JobStage::Rendering,
            message: "Renderer did not confirm the submitted parameter version".into(),
        });
    }
    let latest_committed = batch.iter().filter_map(|(p, _)| p.covered_committed).max();
    Ok(Confirmed {
        latest: batch.last().map(|(publication, _)| publication.clone()),
        latest_committed,
    })
}

/// Drain any confirmed publications from `in_flight` on `ArrangementPlayback`, returning
/// both the newest confirmed publication (for UI status) and the highest confirmed
/// `Phase::Committed` publication ID (tracked independently of previews).
pub(super) fn confirm_arrangement(
    playback: &ArrangementPlayback,
    in_flight: &mut Vec<(Publication, UpdateVersion)>,
) -> Confirmed {
    let mut latest = None;
    let mut latest_committed: Option<PublicationId> = None;
    in_flight.retain(|(publication, version)| {
        if playback.applied_parameter(&publication.edit.target) == Some(*version) {
            if let Some(cid) = publication.covered_committed {
                latest_committed = Some(latest_committed.map_or(cid, |prev| prev.max(cid)));
            }
            latest = Some(publication.clone());
            false
        } else {
            true
        }
    });
    Confirmed {
        latest,
        latest_committed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use synth_native_render::owned_patch::jobs::audition::Audition;
    use synth_project_v2::identity::NodeId;

    #[test]
    fn only_consecutive_edits_on_the_playing_instrument_qualify()
    -> Result<(), crate::document::Error> {
        let mut song = crate::song::Song::connection_lab()?;
        let instrument = InstrumentId::try_from(23)?;
        let filter = NodeId::try_from(43)?;
        let before = song.core.snapshot();
        song.write_field_json(before.revision().expected(), filter, "/cutoff", "1000")?;
        let middle = song.core.snapshot();
        song.write_field_json(middle.revision().expected(), filter, "/cutoff", "500")?;
        let after = song.core.snapshot();
        assert!(classify(&before, &after, Scope::Instrument(instrument)).is_none());
        assert!(
            classify(
                &before,
                &middle,
                Scope::Instrument(InstrumentId::try_from(24)?)
            )
            .is_none()
        );
        let first = classify(&before, &middle, Scope::Instrument(instrument))
            .ok_or("first cutoff")?
            .pop()
            .ok_or("empty")?;
        let last = classify(&middle, &after, Scope::Instrument(instrument))
            .ok_or("second cutoff")?
            .pop()
            .ok_or("empty")?;
        let lane = Lane::default();
        let first = lane.publish(first)?;
        let last = lane.publish(last)?;
        {
            let pending = lane.pending.lock().map_err(lane_error)?;
            assert_eq!(pending.entries.len(), 1);
            assert_eq!(pending.entries[0].edit.revision, after.revision());
        }
        assert!(lane.acknowledge(first)?);
        assert!(!lane.acknowledge(last)?);
        assert_eq!(
            lane.take_receipt()?.ok_or("receipt")?.edit.revision,
            after.revision()
        );
        assert!(lane.take_receipt()?.is_none());
        Ok(())
    }

    #[test]
    fn rejects_non_live_and_mixed_compound_edits_while_accepting_live_fields()
    -> Result<(), crate::document::Error> {
        let mut song = crate::song::Song::connection_lab()?;
        let instrument = InstrumentId::try_from(23)?;
        let filter = NodeId::try_from(43)?;
        let osc = NodeId::try_from(42)?;

        // Resonance is now a live quantum-rate parameter.
        let before = song.core.snapshot();
        song.write_field_json(before.revision().expected(), filter, "/resonance", "0.4")?;
        let middle = song.core.snapshot();
        let res_edits =
            classify(&before, &middle, Scope::Instrument(instrument)).ok_or("resonance live")?;
        assert_eq!(res_edits.len(), 1);
        assert_eq!(
            res_edits[0].target,
            LiveParameterTarget::NodeField {
                node: filter,
                path: "/resonance".to_owned(),
            }
        );

        // Compound edit touching ONLY live parameters qualifies as a batch.
        song.write_fields_json(
            middle.revision().expected(),
            filter,
            &[
                ("/cutoff".into(), "800".into()),
                ("/resonance".into(), "0.3".into()),
            ],
        )?;
        let after_pair = song.core.snapshot();
        let pair_edits =
            classify(&middle, &after_pair, Scope::Instrument(instrument)).ok_or("live pair")?;
        assert_eq!(pair_edits.len(), 2);

        // Structural / non-live edit (oscillator waveform) must be rejected.
        song.write_field_json(
            after_pair.revision().expected(),
            osc,
            "/waveform",
            "\"Square\"",
        )?;
        let after_wave = song.core.snapshot();
        assert!(classify(&after_pair, &after_wave, Scope::Instrument(instrument)).is_none());

        // Compound edit mixing live cutoff + non-live filter mode must be rejected.
        song.write_fields_json(
            after_wave.revision().expected(),
            filter,
            &[
                ("/cutoff".into(), "900".into()),
                ("/mode".into(), "\"Highpass\"".into()),
            ],
        )?;
        assert!(
            classify(
                &after_wave,
                &song.core.snapshot(),
                Scope::Instrument(instrument)
            )
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn batch_confirms_both_filters_and_acknowledges_by_revision()
    -> Result<(), crate::document::Error> {
        use synth_core_v2::{DeviceSampleRate, MidiNote};
        use synth_native_render::owned_patch::jobs::audition::CutoffControls;
        let mut song = crate::song::Song::of(serde_json::from_value(
            crate::audition_tests::two_filters()?,
        )?)?;
        let instrument = InstrumentId::try_from(23)?;
        let mut plan = Audition::prepare(
            &song.core.snapshot(),
            instrument,
            MidiNote::new(69)?,
            DeviceSampleRate::DVD_QUALITY,
            CutoffControls::Available,
        )?;
        plan.press()?;
        let lane = Lane::default();
        for (id, value) in [(43, "800"), (55, "900"), (43, "700")] {
            let before = song.core.snapshot();
            song.write_field_json(
                before.revision().expected(),
                NodeId::try_from(id)?,
                "/cutoff",
                value,
            )?;
            for edit in classify(
                &before,
                &song.core.snapshot(),
                Scope::Instrument(instrument),
            )
            .ok_or("cutoff")?
            {
                lane.publish(edit)?;
            }
        }
        let mut batch = Vec::new();
        lane.submit(|t, v| plan.set_parameter(t, v), &mut batch)?;
        assert_eq!(batch.len(), 2);
        assert!(applied(|t| plan.applied_parameter(t), &batch).is_err());
        plan.render(&mut [0.; super::super::device::BLOCK * 2])?;
        let newest = applied(|t| plan.applied_parameter(t), &batch)?
            .latest
            .ok_or("missing receipt")?;
        assert!(lane.acknowledge(newest)?);
        assert_eq!(
            lane.take_receipt()?.ok_or("no receipt")?.edit.revision,
            song.core.snapshot().revision()
        );
        for (publication, version) in batch {
            assert_eq!(
                plan.applied_parameter(&publication.edit.target),
                Some(version)
            );
        }
        plan.interrupt()?;
        Ok(())
    }

    #[test]
    fn rejects_other_instruments_and_accepts_envelope_release_live()
    -> Result<(), crate::document::Error> {
        let mut song = crate::song::Song::connection_lab()?;
        let before = song.core.snapshot();
        song.write_field_json(
            before.revision().expected(),
            NodeId::try_from(44)?,
            "/release",
            "0.1",
        )?;
        let after_rel = song.core.snapshot();
        let rel = classify(
            &before,
            &after_rel,
            Scope::Instrument(InstrumentId::try_from(23)?),
        )
        .ok_or("release live")?;
        assert_eq!(rel.len(), 1);
        assert_eq!(
            read_target_value(&after_rel, &rel[0].target).map(ParameterValue::as_f32),
            Some(0.1)
        );

        let mut song = crate::song::Song::open()?;
        let before = song.core.snapshot();
        song.write_field_json(
            before.revision().expected(),
            NodeId::try_from(506)?,
            "/cutoff",
            "654",
        )?;
        let after = song.core.snapshot();
        assert!(
            classify(
                &before,
                &after,
                Scope::Instrument(InstrumentId::try_from(15)?)
            )
            .is_some()
        );
        assert!(classify(&before, &after, Scope::Arrangement).is_some());
        assert!(
            before
                .document()
                .data()
                .instruments
                .iter()
                .any(|i| i.id.as_u64() == 5)
        );
        assert!(
            classify(
                &before,
                &after,
                Scope::Instrument(InstrumentId::try_from(5)?)
            )
            .is_none()
        );
        Ok(())
    }

    #[test]
    fn rejects_added_pcm_assets() -> Result<(), crate::document::Error> {
        use synth_project_v2::{
            assets::{
                CanonicalAsset, PcmShape, SourceChannelCount, SourceFrameCount, SourceSampleRate,
            },
            authoring::operations::{PcmSampleImport, ProjectOperation, SampleImportMetadata},
            sampling::{SampleDefaults, SampleOrigin, SampleSource},
        };
        let mut song = crate::song::Song::connection_lab()?;
        let before = song.core.snapshot();
        let shape = PcmShape::new(
            SourceSampleRate::try_from(synth_core_v2::DeviceSampleRate::DVD_QUALITY)?,
            SourceChannelCount::try_from(1)?,
            SourceFrameCount::try_from(8)?,
        );
        let sample = PcmSampleImport::new(
            CanonicalAsset::from_pcm(shape, &[0.25; 8])?,
            None,
            SampleImportMetadata {
                name: "Preview sample".into(),
                description: String::new(),
                defaults: SampleDefaults::new(None, None, None)?,
                source: SampleSource::new(SampleOrigin::Imported { path_hint: None }, None),
            },
            None,
        )?;
        song.apply(ProjectOperation::ImportPcmSample(sample))?;
        let after = song.core.snapshot();
        assert_eq!(
            after.assets().iter().count(),
            before.assets().iter().count() + 1
        );
        assert!(
            classify(
                &before,
                &after,
                Scope::Instrument(InstrumentId::try_from(23)?)
            )
            .is_none()
        );
        assert!(classify(&before, &after, Scope::Arrangement).is_none());
        Ok(())
    }

    #[test]
    fn submit_arrangement_ignores_out_of_band_restore_and_clears_override()
    -> Result<(), crate::document::Error> {
        let mut song = crate::app::arrangement::lab()?;
        let track = song.core.snapshot().document().data().tracks[0].id();
        let pattern = song.core.snapshot().document().data().patterns[0].id;
        let filter = song.core.snapshot().document().data().instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
            .map(|n| n.id)
            .ok_or("missing filter")?;
        song.apply(
            synth_project_v2::authoring::operations::ProjectOperation::PlaceClip(
                synth_project_v2::authoring::operations::PlaceClip {
                    source: synth_project_v2::authoring::operations::ClipSource::Pattern {
                        pattern,
                        transpose: synth_project_v2::values::Transpose::try_from(
                            synth_core_v2::Semitones::ZERO,
                        )?,
                        gain: synth_project_v2::values::LinearGain::try_from(
                            synth_core_v2::Gain::UNITY,
                        )?,
                    },
                    track: synth_project_v2::authoring::operations::TrackTarget::Existing(track),
                    start: synth_project_v2::automation::SongTick::new(0),
                    length_override: None,
                    loop_mode: synth_project_v2::timeline::LoopMode::Clip,
                    node_bindings: Vec::new(),
                },
            ),
        )?;
        let snap = song.core.snapshot();
        let mut playback =
            ArrangementPlayback::prepare(&snap, synth_core_v2::DeviceSampleRate::DVD_QUALITY)?;
        let lane = Lane::default();
        let target = LiveParameterTarget::NodeField {
            node: filter,
            path: "/cutoff".to_owned(),
        };
        let mut overrides = BTreeMap::new();
        let mut in_flight = Vec::new();
        // Valid preview populates preview_overrides.
        lane.publish(Edit {
            phase: Phase::Preview,
            revision: snap.revision(),
            target: target.clone(),
            value: ParameterValue::new(5_000.0)?,
        })?;
        assert!(
            lane.submit_arrangement(&mut playback, &snap, &mut overrides, &mut in_flight)?
                .rejected_commit
                .is_none()
        );
        assert_eq!(overrides.get(&target).map(|v| v.as_f32()), Some(5_000.0));
        assert_eq!(in_flight.len(), 1);
        // Out-of-band Nyquist restore clears preview_overrides without erroring playback.
        lane.publish(Edit {
            phase: Phase::Restored,
            revision: snap.revision(),
            target: target.clone(),
            value: ParameterValue::new(24_000.0)?,
        })?;
        let restore_outcome =
            lane.submit_arrangement(&mut playback, &snap, &mut overrides, &mut in_flight)?;
        assert!(restore_outcome.rejected_commit.is_none());
        assert!(restore_outcome.dismissed_preview);
        assert!(!overrides.contains_key(&target));
        // Explicit clear_override also clears a cached preview override.
        lane.publish(Edit {
            phase: Phase::Preview,
            revision: snap.revision(),
            target: target.clone(),
            value: ParameterValue::new(4_000.0)?,
        })?;
        assert!(
            lane.submit_arrangement(&mut playback, &snap, &mut overrides, &mut in_flight)?
                .rejected_commit
                .is_none()
        );
        assert!(overrides.contains_key(&target));
        lane.clear_override(target.clone())?;
        assert!(
            lane.submit_arrangement(&mut playback, &snap, &mut overrides, &mut in_flight)?
                .rejected_commit
                .is_none()
        );
        assert!(!overrides.contains_key(&target));
        // A preview for an unavailable/removed target must not be cached in preview_overrides.
        let missing_target = LiveParameterTarget::NodeField {
            node: NodeId::try_from(999_999)?,
            path: "/cutoff".to_owned(),
        };
        lane.publish(Edit {
            phase: Phase::Preview,
            revision: snap.revision(),
            target: missing_target.clone(),
            value: ParameterValue::new(1_500.0)?,
        })?;
        let missing_outcome =
            lane.submit_arrangement(&mut playback, &snap, &mut overrides, &mut in_flight)?;
        assert!(missing_outcome.rejected_commit.is_none());
        assert!(missing_outcome.dismissed_preview);
        assert!(!overrides.contains_key(&missing_target));
        // A rejected Committed edit reports its revision so the UI desynchronizes and recompiles.
        lane.publish(Edit {
            phase: Phase::Committed,
            revision: snap.revision(),
            target: target.clone(),
            value: ParameterValue::new(24_000.0)?,
        })?;
        assert_eq!(
            lane.submit_arrangement(&mut playback, &snap, &mut overrides, &mut in_flight)?
                .rejected_commit,
            Some(snap.revision())
        );
        playback.stop()?;
        Ok(())
    }
}
