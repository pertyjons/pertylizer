//! Live fields of authored nodes.
use super::*;

/// Returns `(field_path, Core ParameterId, nyquist_guarded)` pairs for a native node.
fn node_live_fields(node: &GraphNode) -> Vec<(String, ParameterId, bool)> {
    match &node.definition {
        NodeDefinition::Filter(_) => vec![
            ("/cutoff".to_owned(), parameters::FILTER_CUTOFF, true),
            ("/resonance".to_owned(), parameters::FILTER_RESONANCE, false),
        ],
        NodeDefinition::Oscillator(_) => {
            vec![("/level".to_owned(), parameters::OSCILLATOR_LEVEL, false)]
        }
        NodeDefinition::Amplifier(_) => vec![
            (
                "/level".to_owned(),
                parameters::VOICE_AMPLIFIER_LEVEL,
                false,
            ),
            ("/pan".to_owned(), parameters::VOICE_AMPLIFIER_PAN, false),
        ],
        NodeDefinition::Lfo(_) => vec![
            ("/rate".to_owned(), parameters::LFO_RATE, false),
            ("/depth".to_owned(), parameters::LFO_DEPTH, false),
        ],
        NodeDefinition::Envelope(_) => vec![
            ("/attack".to_owned(), parameters::ENVELOPE_ATTACK, false),
            ("/decay".to_owned(), parameters::ENVELOPE_DECAY, false),
            ("/sustain".to_owned(), parameters::ENVELOPE_SUSTAIN, false),
            ("/release".to_owned(), parameters::ENVELOPE_RELEASE, false),
            (
                "/velocity_sensitivity".to_owned(),
                parameters::ENVELOPE_VELOCITY_SENSITIVITY,
                false,
            ),
        ],
        NodeDefinition::Sampler(_) => vec![
            ("/level".to_owned(), parameters::SAMPLER_LEVEL, false),
            (
                "/velocity_sensitivity".to_owned(),
                parameters::SAMPLER_VELOCITY_SENSITIVITY,
                false,
            ),
        ],
        NodeDefinition::Distortion(_) => vec![
            ("/drive".to_owned(), parameters::DISTORTION_DRIVE, false),
            ("/tone".to_owned(), parameters::DISTORTION_TONE, false),
            ("/mix".to_owned(), parameters::DISTORTION_MIX, false),
        ],
        NodeDefinition::Delay(_) => vec![
            ("/time_left".to_owned(), parameters::DELAY_TIME_LEFT, false),
            (
                "/time_right".to_owned(),
                parameters::DELAY_TIME_RIGHT,
                false,
            ),
            ("/feedback".to_owned(), parameters::DELAY_FEEDBACK, false),
            ("/mix".to_owned(), parameters::DELAY_MIX, false),
            (
                "/high_cut_position".to_owned(),
                parameters::DELAY_TONE,
                false,
            ),
        ],
        NodeDefinition::SpectralBlur(_) => vec![(
            "/freeze".to_owned(),
            parameters::SPECTRAL_BLUR_FREEZE,
            false,
        )],
        NodeDefinition::GranularFx(_) => {
            vec![("/freeze".to_owned(), parameters::GRANULAR_FX_FREEZE, false)]
        }
        NodeDefinition::Script(script) => script
            .parameters()
            .entries()
            .iter()
            .map(|entry| {
                (
                    format!("/parameters/{}", entry.id.as_u16()),
                    ParameterId::new(entry.id.as_u16()),
                    false,
                )
            })
            .collect(),
        _ => Vec::new(),
    }
}

impl LiveParameterTable {
    pub(super) fn insert_single(
        &mut self,
        target: LiveParameterTarget,
        slot: ParameterSlot,
        unit: ParameterUnit,
        nyquist_guarded: bool,
    ) {
        self.insert_single_bounded(target, slot, unit, nyquist_guarded, None);
    }

    pub(super) fn insert_single_bounded(
        &mut self,
        target: LiveParameterTarget,
        slot: ParameterSlot,
        unit: ParameterUnit,
        nyquist_guarded: bool,
        native_range: Option<(f32, f32)>,
    ) {
        self.entries.entry(target).or_insert(LiveEntry {
            slots: vec![slot],
            unit,
            nyquist_guarded,
            native_range,
        });
    }

    pub(super) fn collect_node(
        &mut self,
        plan: &CompiledPlan,
        authored: &NativeBindings<NodeId, CoreNode>,
        node: &GraphNode,
    ) {
        let Some(&core_node) = authored.get(&node.id) else {
            return;
        };
        for (path, param_id, nyquist_guarded) in node_live_fields(node) {
            if let Some(slot) = plan.resolve_parameter(core_node, param_id)
                && let Some(unit) = is_live_eligible(plan, slot)
            {
                self.insert_single(
                    LiveParameterTarget::NodeField {
                        node: node.id,
                        path,
                    },
                    slot,
                    unit,
                    nyquist_guarded,
                );
            }
        }
    }
}
