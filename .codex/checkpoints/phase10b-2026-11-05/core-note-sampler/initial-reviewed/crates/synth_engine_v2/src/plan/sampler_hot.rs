//! Checked note-to-map binding and direct row cut lookup; scanned at runtime.
use super::{CompiledPlan, NoteMagnitudeTarget, ParameterWritePolicy};
impl CompiledPlan {
    pub(crate) fn sampler_note_context(
        &self,
        magnitude: &NoteMagnitudeTarget,
        key: crate::quantities::KeyIdentity,
        velocity: crate::quantities::NoteVelocity,
    ) -> Option<crate::sample::prepared::SamplerContext> {
        if magnitude.parameter.plan() != self.id
            || magnitude.prepared.plan() != self.id
            || magnitude.prepared.node() != magnitude.node
        {
            return None;
        }
        let parameter = self.parameter_targets.get(magnitude.parameter.index())?;
        if parameter.node != magnitude.node
            || parameter.control != magnitude.control
            || parameter.write_policy != ParameterWritePolicy::NoteContext
        {
            return None;
        }
        if magnitude.magnitude != crate::node::NoteMagnitude::Trigger {
            return None;
        }
        let (crate::node::kernels::PreparedNode::Sampler { map, .. }
        | crate::node::kernels::PreparedNode::NoteSampler { map, .. }) =
            self.prepared_nodes.get(magnitude.prepared.slot().index())?
        else {
            return None;
        };
        if parameter.sampler_map != Some(*map) {
            return None;
        }
        self.sampler_map_resources()
            .select_context(*map, key, velocity)
    }
    pub(crate) fn sampler_cut_for_row(
        &self,
        row: usize,
    ) -> Option<crate::sample::prepared::SamplerContext> {
        let target = self.parameter_targets.get(row)?;
        let map = target.sampler_map?;
        // A direct address owns its player even with the legacy singleton map.
        // Stop must cut that player's released OneShot tail as well as a held
        // note. Ordinary singleton samplers retain their existing scalar path.
        let direct = target.control == crate::node::kernels::SAMPLER_TRIGGER
            && matches!(
                self.prepared_for_node(target.node),
                Some(crate::node::kernels::PreparedNode::NoteSampler { map: owned, .. })
                    if *owned == map
            );
        if !direct
            && (target.write_policy != ParameterWritePolicy::NoteContext
                || !self.sampler_map_resources().uses_selection(map))
        {
            return None;
        }

        Some(crate::sample::prepared::SamplerContext::cut(map))
    }
}
