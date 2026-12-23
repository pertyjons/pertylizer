//! Compares the parameters of one graph node.
use super::*;
use synth_project_v2::{
    identity::NodeId,
    native::{DelayDefinition, EnvelopeDefinition},
    scripts::ScriptDefinition,
};

pub(super) fn pv(value: f32) -> Option<ParameterValue> {
    ParameterValue::new(value).ok()
}

pub(super) fn push_if_changed<T: PartialEq + Copy>(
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

fn field(node: NodeId, path: &str) -> LiveParameterTarget {
    LiveParameterTarget::NodeField {
        node,
        path: path.to_owned(),
    }
}

/// Moves live differences from the new nodes to the old ones as edits. Any other
/// difference stays, so that the caller's comparison finds it.
pub(super) fn collect_node_edits(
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
        match (&mut old.definition, &new.definition) {
            (NodeDefinition::Filter(l), NodeDefinition::Filter(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/cutoff"),
                    &mut l.cutoff,
                    r.cutoff,
                    |v| v.as_hertz().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/resonance"),
                    &mut l.resonance,
                    r.resonance,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Oscillator(l), NodeDefinition::Oscillator(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/level"),
                    &mut l.level,
                    r.level,
                    |v| v.as_gain().as_f32(),
                );
            }
            (NodeDefinition::Amplifier(l), NodeDefinition::Amplifier(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/level"),
                    &mut l.level,
                    r.level,
                    |v| v.as_gain().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/pan"),
                    &mut l.pan,
                    r.pan,
                    |v| v.as_f32(),
                );
            }
            (NodeDefinition::Lfo(l), NodeDefinition::Lfo(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/rate"),
                    &mut l.rate,
                    r.rate,
                    |v| v.as_hertz().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/depth"),
                    &mut l.depth,
                    r.depth,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Envelope(l), NodeDefinition::Envelope(r)) => {
                envelope(edits, revision, node, l, r)
            }
            (NodeDefinition::Sampler(l), NodeDefinition::Sampler(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/level"),
                    &mut l.level,
                    r.level,
                    |v| v.as_gain().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/velocity_sensitivity"),
                    &mut l.velocity_sensitivity,
                    r.velocity_sensitivity,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Distortion(l), NodeDefinition::Distortion(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/drive"),
                    &mut l.drive,
                    r.drive,
                    |v| v.as_normalized().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/tone"),
                    &mut l.tone,
                    r.tone,
                    |v| v.as_normalized().as_f32(),
                );
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/mix"),
                    &mut l.mix,
                    r.mix,
                    |v| v.as_normalized().as_f32(),
                );
            }
            (NodeDefinition::Delay(l), NodeDefinition::Delay(r)) => {
                delay(edits, revision, node, l, r)
            }
            (NodeDefinition::SpectralBlur(l), NodeDefinition::SpectralBlur(r)) => {
                push_if_changed(
                    edits,
                    revision,
                    field(node, "/freeze"),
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
                    field(node, "/freeze"),
                    &mut l.freeze,
                    r.freeze,
                    |v| {
                        if v { 1.0 } else { 0.0 }
                    },
                );
            }
            (NodeDefinition::Script(l), NodeDefinition::Script(r)) => {
                script(edits, after, node, l, r)
            }
            _ => {}
        }
    }
}

fn envelope(
    edits: &mut Vec<Edit>,
    revision: ProjectRevision,
    node: NodeId,
    l: &mut EnvelopeDefinition,
    r: &EnvelopeDefinition,
) {
    push_if_changed(
        edits,
        revision,
        field(node, "/attack"),
        &mut l.attack,
        r.attack,
        |v| v.as_seconds().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/decay"),
        &mut l.decay,
        r.decay,
        |v| v.as_seconds().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/sustain"),
        &mut l.sustain,
        r.sustain,
        |v| v.as_normalized().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/release"),
        &mut l.release,
        r.release,
        |v| v.as_seconds().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/velocity_sensitivity"),
        &mut l.velocity_sensitivity,
        r.velocity_sensitivity,
        |v| v.as_normalized().as_f32(),
    );
}

fn delay(
    edits: &mut Vec<Edit>,
    revision: ProjectRevision,
    node: NodeId,
    l: &mut DelayDefinition,
    r: &DelayDefinition,
) {
    push_if_changed(
        edits,
        revision,
        field(node, "/time_left"),
        &mut l.time_left,
        r.time_left,
        |v| v.as_seconds().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/time_right"),
        &mut l.time_right,
        r.time_right,
        |v| v.as_seconds().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/feedback"),
        &mut l.feedback,
        r.feedback,
        |v| v.as_normalized().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/mix"),
        &mut l.mix,
        r.mix,
        |v| v.as_normalized().as_f32(),
    );
    push_if_changed(
        edits,
        revision,
        field(node, "/high_cut_position"),
        &mut l.high_cut_position,
        r.high_cut_position,
        |v| v.as_normalized().as_f32(),
    );
}

/// Takes over every changed Script value or none of them.
fn script(
    edits: &mut Vec<Edit>,
    after: &ProjectSnapshot,
    node: NodeId,
    l: &mut ScriptDefinition,
    r: &ScriptDefinition,
) {
    let revision = after.revision();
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
        return;
    }
    let mut pending = Vec::new();
    let mut valid = true;
    for entry in r.parameter_state().values() {
        if left_vals.get(&entry.id) != Some(&entry.value) {
            let path = format!("/parameters/{}", entry.id.as_u16());
            let in_range = script_field_value(after, node, &path).is_some_and(|(_, ok)| ok);
            let Some(value) = in_range.then(|| pv(entry.value.as_f32())).flatten() else {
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
