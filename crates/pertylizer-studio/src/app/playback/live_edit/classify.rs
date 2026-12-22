//! Decides which document changes can be applied live.
use super::*;

/// Classify a consecutive revision step whose ONLY differences are live-eligible quantum-rate
/// parameters within `scope`. Comparing the complete mutated candidate against `after` guarantees
/// any structural, routing, non-live, or newly added field change returns `None`.
pub(in crate::app::playback) fn classify(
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
