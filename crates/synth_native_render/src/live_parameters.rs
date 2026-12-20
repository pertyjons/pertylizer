//! Shared native-to-Core live parameter resolution for both single-instrument
//! audition (`LiveInputStream`) and streaming arrangement playback (`SessionAudio`).

#[cfg(not(test))]
use super::super::NativeProgram;
use super::super::{
    DerivedNodeIdentity, DerivedNodeRole, GraphProduct, LogicalBusIdentity, LogicalChannelIdentity,
    LogicalInstrumentIdentity, LogicalPatchIdentity, LogicalTrackIdentity, NativeBindings,
    NodeDefinition, namespace,
};
use std::collections::{BTreeMap, BTreeSet};
use synth_core_v2::DeviceSampleRate;
pub use synth_engine_v2::quantities::ParameterValue;
use synth_engine_v2::{
    ir::{NodeId as CoreNode, ParameterId, parameters},
    node::ParameterUnit,
    plan::{CompiledPlan, ControlRate, ParameterSlot, ParameterWritePolicy},
    quantities::CutoffFrequency,
};
use synth_project_v2::{
    authoring::{
        jobs::{JobError, JobStage},
        revision::ProjectSnapshot,
    },
    document::{InstrumentInstance, Track},
    graph::GraphNode,
    identity::{BusId, ChannelId, InstrumentId, NodeId, PatchId, TrackId},
    timeline::MixParameter,
};

/// Quantum-rate send parameter controllable live without recompilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SendParameter {
    Level,
}

/// Stable authored address for a live-controllable quantum-rate parameter.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum LiveParameterTarget {
    /// Authored node parameter addressed by `NodeId` and canonical field path
    /// (for example `"/cutoff"`, `"/resonance"`, `"/level"`, `"/parameters/0"`).
    NodeField { node: NodeId, path: String },
    /// Track performance mix (`Volume` or `Pan`; `Mute` is sample-rate and uses plan swap).
    TrackMix {
        track: TrackId,
        parameter: MixParameter,
    },
    /// Instrument channel mix (`Volume` or `Pan`), fanned out to post-fader sends.
    ChannelMix {
        channel: ChannelId,
        parameter: MixParameter,
    },
    /// Track send level (`TrackId` -> `BusId`).
    TrackSend {
        track: TrackId,
        target: BusId,
        parameter: SendParameter,
    },
    /// Return bus mix (`Volume` or `Pan`).
    ReturnMix { bus: BusId, parameter: MixParameter },
    /// Master bus output volume (`LinearGain`).
    MasterVolume { bus: BusId },
    /// Instrument output trim (`LinearGain`).
    InstanceTrim { instrument: InstrumentId },
    /// Patch output trim (`LinearGain`).
    PatchTrim { patch: PatchId },
}

impl LiveParameterTarget {
    /// Convenience constructor for an authored Filter cutoff target.
    #[must_use]
    pub fn filter_cutoff(node: NodeId) -> Self {
        Self::NodeField {
            node,
            path: "/cutoff".to_owned(),
        }
    }

    /// Returns the authored filter `NodeId` if this target is a `"/cutoff"` field.
    #[must_use]
    pub fn cutoff_node(&self) -> Option<NodeId> {
        match self {
            Self::NodeField { node, path } if path == "/cutoff" => Some(*node),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub(super) struct LiveEntry {
    pub(super) slots: Vec<ParameterSlot>,
    pub(super) unit: ParameterUnit,
    pub(super) nyquist_guarded: bool,
    /// Optional native authored bounds tighter than the Core `ParameterUnit`
    /// (for example `UnitValue` `[0.0, 1.0]` controls lowered to `LinearAmplitude`).
    pub(super) native_range: Option<(f32, f32)>,
}

#[derive(Debug, Default)]
pub(super) struct LiveParameterTable {
    entries: BTreeMap<LiveParameterTarget, LiveEntry>,
    flat_slots: Vec<ParameterSlot>,
    rate: Option<DeviceSampleRate>,
}

fn rendering(reason: impl std::fmt::Display) -> JobError {
    JobError::Execution {
        stage: JobStage::Rendering,
        message: reason.to_string(),
    }
}

pub(super) fn is_live_eligible(plan: &CompiledPlan, slot: ParameterSlot) -> Option<ParameterUnit> {
    if slot.plan() != plan.id() {
        return None;
    }
    let target = plan.parameter_targets().get(slot.index())?;
    if target.rate != ControlRate::Quantum
        || target.write_policy == ParameterWritePolicy::NoteContext
        || plan.note_targets().iter().any(|t| t.parameter == slot)
        || plan.note_magnitudes().iter().any(|t| t.parameter == slot)
    {
        return None;
    }
    Some(target.unit)
}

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

fn derived_slot(
    plan: &CompiledPlan,
    derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
    role: DerivedNodeRole,
    param: ParameterId,
) -> Option<(ParameterSlot, ParameterUnit)> {
    let identity = DerivedNodeIdentity::new(role).ok()?;
    let core_node = *derived.get(&identity)?;
    let slot = plan.resolve_parameter(core_node, param)?;
    let unit = is_live_eligible(plan, slot)?;
    Some((slot, unit))
}

impl LiveParameterTable {
    pub(super) fn empty(rate: DeviceSampleRate) -> Self {
        Self {
            entries: BTreeMap::new(),
            flat_slots: Vec::new(),
            rate: Some(rate),
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(super) fn slots(&self) -> &[ParameterSlot] {
        &self.flat_slots
    }

    pub(super) fn targets(&self) -> impl Iterator<Item = &LiveParameterTarget> {
        self.entries.keys()
    }

    pub(super) fn entry(&self, target: &LiveParameterTarget) -> Option<&LiveEntry> {
        self.entries.get(target)
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.flat_slots.clear();
    }

    /// Resolve every eligible quantum-rate parameter across the full compiled arrangement
    /// (all patch nodes, channel inserts, track mix, channel mix + post-fader sends,
    /// track sends, return buses/effects, master volume/effects, and trims).
    #[cfg(not(test))]
    pub(super) fn for_program(
        snapshot: &ProjectSnapshot,
        program: &NativeProgram,
        rate: DeviceSampleRate,
    ) -> Self {
        let mut table = Self::empty(rate);
        let plan = program.plan();
        let authored = program.authored();
        let derived = program.derived();
        let data = snapshot.document().data();

        // 1. Authored nodes across instruments, returns, and master.
        for inst in &data.instruments {
            for node in inst
                .patch
                .graph
                .nodes
                .iter()
                .chain(inst.channel.inserts.nodes.iter())
            {
                table.collect_node(plan, authored, node);
            }
        }
        for bus in &data.returns {
            for node in &bus.effects.nodes {
                table.collect_node(plan, authored, node);
            }
        }
        for node in &data.master.effects.nodes {
            table.collect_node(plan, authored, node);
        }

        // 2. Derived mix, send, bus, and trim stages.
        table.collect_derived_mix(snapshot, plan, derived, None);
        table.rebuild_flat_slots(None);
        table
    }

    /// Resolve eligible quantum-rate parameters for a single-instrument audition graph.
    /// When `required_cutoff` is `Some(node)`, only that filter's `/cutoff` is resolved.
    /// `max_slots` keeps total registered slots strictly below `LiveInputStream`'s session
    /// share while prioritizing filter cutoffs first.
    pub(super) fn for_audition(
        snapshot: &ProjectSnapshot,
        instance: &InstrumentInstance,
        graph: &GraphProduct,
        rate: DeviceSampleRate,
        required_cutoff: Option<NodeId>,
        max_slots: Option<usize>,
    ) -> (Self, Vec<NodeId>) {
        let mut table = Self::empty(rate);
        let mut expected_cutoffs = Vec::new();
        let plan = &graph.plan;
        let authored = &graph.authored;
        let derived = &graph.derived;

        // First collect filter cutoffs so we can accurately report any missing or
        // cap-excluded filter cutoffs and always prioritize them ahead of other controls.
        for node in &instance.patch.graph.nodes {
            if !matches!(node.definition, NodeDefinition::Filter(_))
                || matches!(required_cutoff, Some(id) if id != node.id)
            {
                continue;
            }
            expected_cutoffs.push(node.id);
            let slot = authored
                .get(&node.id)
                .and_then(|id| plan.resolve_parameter(*id, parameters::FILTER_CUTOFF))
                .and_then(|slot| is_live_eligible(plan, slot).map(|unit| (slot, unit)));
            if let Some((slot, unit)) = slot {
                table.insert_single(
                    LiveParameterTarget::filter_cutoff(node.id),
                    slot,
                    unit,
                    true,
                );
            }
        }

        if required_cutoff.is_none() {
            for node in instance
                .patch
                .graph
                .nodes
                .iter()
                .chain(instance.channel.inserts.nodes.iter())
            {
                table.collect_node(plan, authored, node);
            }
            for node in &snapshot.document().data().master.effects.nodes {
                table.collect_node(plan, authored, node);
            }
            table.collect_derived_mix(snapshot, plan, derived, Some(instance.id));
        }

        table.rebuild_flat_slots(max_slots);
        let missing_cutoffs = expected_cutoffs
            .into_iter()
            .filter(|&node| {
                !table
                    .entries
                    .contains_key(&LiveParameterTarget::filter_cutoff(node))
            })
            .collect();
        (table, missing_cutoffs)
    }

    fn insert_single(
        &mut self,
        target: LiveParameterTarget,
        slot: ParameterSlot,
        unit: ParameterUnit,
        nyquist_guarded: bool,
    ) {
        self.insert_single_bounded(target, slot, unit, nyquist_guarded, None);
    }

    fn insert_single_bounded(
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

    fn collect_node(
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

    fn collect_derived_mix(
        &mut self,
        snapshot: &ProjectSnapshot,
        plan: &CompiledPlan,
        derived: &NativeBindings<DerivedNodeIdentity, CoreNode>,
        only_instrument: Option<InstrumentId>,
    ) {
        let ns = namespace(snapshot);
        let data = snapshot.document().data();

        // Instrument trims, patch trims, and channel mix (+ post-fader sends).
        for inst in &data.instruments {
            if only_instrument.is_some_and(|id| id != inst.id) {
                continue;
            }
            if let Ok(owner) = LogicalInstrumentIdentity::new(ns, inst.id.as_u64())
                && let Some((slot, unit)) = derived_slot(
                    plan,
                    derived,
                    DerivedNodeRole::InstanceTrim { owner },
                    parameters::TRIM_LEVEL,
                )
            {
                self.insert_single(
                    LiveParameterTarget::InstanceTrim {
                        instrument: inst.id,
                    },
                    slot,
                    unit,
                    false,
                );
            }
            if let Ok(owner) = LogicalPatchIdentity::new(ns, inst.patch.id.as_u64())
                && let Some((slot, unit)) = derived_slot(
                    plan,
                    derived,
                    DerivedNodeRole::PatchOutputTrim { owner },
                    parameters::TRIM_LEVEL,
                )
            {
                self.insert_single(
                    LiveParameterTarget::PatchTrim {
                        patch: inst.patch.id,
                    },
                    slot,
                    unit,
                    false,
                );
            }
            if let Ok(channel_owner) = LogicalChannelIdentity::new(ns, inst.channel.id.as_u64()) {
                for (param, core_param, send_param) in [
                    (
                        MixParameter::Volume,
                        parameters::CHANNEL_FADER,
                        parameters::POST_FADER_SEND_FADER,
                    ),
                    (
                        MixParameter::Pan,
                        parameters::CHANNEL_PAN,
                        parameters::POST_FADER_SEND_PAN,
                    ),
                ] {
                    if let Some((primary, unit)) = derived_slot(
                        plan,
                        derived,
                        DerivedNodeRole::ChannelMix {
                            owner: channel_owner,
                        },
                        core_param,
                    ) {
                        let mut slots = vec![primary];
                        for track in &data.tracks {
                            if let Track::Instrument(t) = track
                                && t.instrument == Some(inst.id)
                                && let Ok(track_owner) =
                                    LogicalTrackIdentity::new(ns, t.id.as_u64())
                            {
                                for send in &t.sends {
                                    if send.pre_fader {
                                        continue;
                                    }
                                    if let Ok(bus_owner) =
                                        LogicalBusIdentity::new(ns, send.target.as_u64())
                                        && let Some((send_slot, _)) = derived_slot(
                                            plan,
                                            derived,
                                            DerivedNodeRole::TrackSend {
                                                owner: track_owner,
                                                target: bus_owner,
                                            },
                                            send_param,
                                        )
                                        && !slots.contains(&send_slot)
                                    {
                                        slots.push(send_slot);
                                    }
                                }
                            }
                        }
                        let native_range = match param {
                            MixParameter::Volume => Some((0.0, 1.0)),
                            MixParameter::Pan | MixParameter::Mute => None,
                        };
                        self.entries.insert(
                            LiveParameterTarget::ChannelMix {
                                channel: inst.channel.id,
                                parameter: param,
                            },
                            LiveEntry {
                                slots,
                                unit,
                                nyquist_guarded: false,
                                native_range,
                            },
                        );
                    }
                }
            }
        }

        // Track performance mix and track sends (only for full arrangement).
        if only_instrument.is_none() {
            for track in &data.tracks {
                let Track::Instrument(t) = track else {
                    continue;
                };
                let shared_tracks = t.instrument.is_some_and(|inst_id| {
                    data.tracks
                        .iter()
                        .filter(|other| {
                            matches!(other, Track::Instrument(it) if it.instrument == Some(inst_id))
                        })
                        .count()
                        > 1
                });
                let Ok(track_owner) = LogicalTrackIdentity::new(ns, t.id.as_u64()) else {
                    continue;
                };
                if !shared_tracks {
                    for (param, core_param, native_range) in [
                        (
                            MixParameter::Volume,
                            parameters::BALANCE_LEVEL,
                            Some((0.0, 1.0)),
                        ),
                        (MixParameter::Pan, parameters::BALANCE_PAN, None),
                    ] {
                        if let Some((slot, unit)) = derived_slot(
                            plan,
                            derived,
                            DerivedNodeRole::TrackPerformanceMix { owner: track_owner },
                            core_param,
                        ) {
                            self.insert_single_bounded(
                                LiveParameterTarget::TrackMix {
                                    track: t.id,
                                    parameter: param,
                                },
                                slot,
                                unit,
                                false,
                                native_range,
                            );
                        }
                    }
                }
                for send in &t.sends {
                    let Ok(bus_owner) = LogicalBusIdentity::new(ns, send.target.as_u64()) else {
                        continue;
                    };
                    let core_param = if send.pre_fader {
                        parameters::SEND_LEVEL
                    } else {
                        parameters::POST_FADER_SEND_LEVEL
                    };
                    if let Some((slot, unit)) = derived_slot(
                        plan,
                        derived,
                        DerivedNodeRole::TrackSend {
                            owner: track_owner,
                            target: bus_owner,
                        },
                        core_param,
                    ) {
                        self.insert_single_bounded(
                            LiveParameterTarget::TrackSend {
                                track: t.id,
                                target: send.target,
                                parameter: SendParameter::Level,
                            },
                            slot,
                            unit,
                            false,
                            Some((0.0, 1.0)),
                        );
                    }
                }
            }

            // Return buses.
            for bus in &data.returns {
                let Ok(bus_owner) = LogicalBusIdentity::new(ns, bus.id.as_u64()) else {
                    continue;
                };
                for (param, core_param, native_range) in [
                    (
                        MixParameter::Volume,
                        parameters::CHANNEL_FADER,
                        Some((0.0, 1.0)),
                    ),
                    (MixParameter::Pan, parameters::CHANNEL_PAN, None),
                ] {
                    if let Some((slot, unit)) = derived_slot(
                        plan,
                        derived,
                        DerivedNodeRole::ReturnMix { owner: bus_owner },
                        core_param,
                    ) {
                        self.insert_single_bounded(
                            LiveParameterTarget::ReturnMix {
                                bus: bus.id,
                                parameter: param,
                            },
                            slot,
                            unit,
                            false,
                            native_range,
                        );
                    }
                }
            }
        }

        // Master volume fader: omit when any Mod Grid targets master volume (either statically
        // folded into `MasterFader` by `master_gain_for_route` or modulated at runtime) so live
        // base-volume edits never strip modulation; edits fall back to running replacement.
        let master_modulated = data.mod_grids.iter().any(|grid| {
            grid.data().nodes.iter().any(|node| {
                matches!(
                    &node.config,
                    synth_project_v2::mod_grid::ModGridConfig::Target {
                        target: synth_project_v2::mod_grid::ModGridTarget::Absolute(target),
                        ..
                    } if target.owner == synth_project_v2::automation::TargetOwner::Bus(data.master.id)
                        && matches!(
                            &target.parameter,
                            synth_project_v2::parameter_reference::ParameterSelector::Native(key)
                                if key.as_str() == "volume"
                        )
                )
            })
        });
        if !master_modulated
            && let Ok(master_owner) = LogicalBusIdentity::new(ns, data.master.id.as_u64())
            && let Some((slot, unit)) = derived_slot(
                plan,
                derived,
                DerivedNodeRole::MasterFader {
                    owner: master_owner,
                },
                parameters::TRIM_LEVEL,
            )
        {
            self.insert_single(
                LiveParameterTarget::MasterVolume {
                    bus: data.master.id,
                },
                slot,
                unit,
                false,
            );
        }
    }

    fn rebuild_flat_slots(&mut self, max_slots: Option<usize>) {
        // Order filter cutoffs first so any slot cap keeps cutoffs live ahead of extras.
        let mut ordered: Vec<LiveParameterTarget> = self.entries.keys().cloned().collect();
        ordered.sort_by_key(|target| (target.cutoff_node().is_none(), target.clone()));

        let mut seen = BTreeSet::new();
        let mut kept = BTreeMap::new();
        let mut flat = Vec::new();
        for target in ordered {
            let Some(entry) = self.entries.get(&target) else {
                continue;
            };
            let added = entry
                .slots
                .iter()
                .filter(|slot| !seen.contains(*slot))
                .count();
            if max_slots.is_some_and(|cap| flat.len().saturating_add(added) > cap) {
                continue;
            }
            for &slot in &entry.slots {
                if seen.insert(slot) {
                    flat.push(slot);
                }
            }
            kept.insert(target, entry.clone());
        }
        self.entries = kept;
        self.flat_slots = flat;
    }

    pub(super) fn validate_value(
        &self,
        target: &LiveParameterTarget,
        value: ParameterValue,
    ) -> Result<(&[ParameterSlot], ParameterValue), JobError> {
        let entry = self
            .entries
            .get(target)
            .ok_or_else(|| rendering(format!("Live parameter unavailable for {target:?}")))?;
        let raw = value.as_f32();
        if entry.nyquist_guarded {
            let rate = self.rate.ok_or_else(|| rendering("Missing sample rate"))?;
            if raw >= rate.as_f32() / 2.0 {
                return Err(rendering("Cutoff reaches or exceeds Nyquist"));
            }
            let cutoff = CutoffFrequency::new(raw).map_err(rendering)?;
            return Ok((&entry.slots, ParameterValue::from_cutoff(cutoff)));
        }
        let valid = match entry.unit {
            ParameterUnit::ScriptScalar(range) => {
                (range.minimum()..=range.maximum()).contains(&raw)
            }
            ParameterUnit::BipolarValue => (-1.0..=1.0).contains(&raw),
            ParameterUnit::NormalizedValue => (0.0..=1.0).contains(&raw),
            ParameterUnit::Seconds => raw >= 0.0,
            ParameterUnit::DelayFeedback => (0.0..=0.95).contains(&raw),
            ParameterUnit::DelayTime => (0.001..=2.0).contains(&raw),
            ParameterUnit::Gate => raw == 0.0 || raw == 1.0,
            ParameterUnit::QualityFactor => raw > 0.0,
            ParameterUnit::Hertz | ParameterUnit::LinearAmplitude | ParameterUnit::LinearGain => {
                raw >= 0.0
            }
        };
        if !valid {
            return Err(rendering(format!(
                "Value {raw} outside live parameter domain {:?}",
                entry.unit
            )));
        }
        if let Some((min, max)) = entry.native_range
            && !(min..=max).contains(&raw)
        {
            return Err(rendering(format!(
                "Value {raw} outside native parameter range {min}..={max}"
            )));
        }
        Ok((&entry.slots, value))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::owned_patch::jobs::offline_export;
    use crate::owned_patch::{GraphRoute, MixPolicy, VoiceOwnership, compile_route};
    use std::io::Cursor;
    use synth_project_v2::archive::{self, ArchiveLimits, DecodedArchive};

    #[test]
    fn for_audition_reports_cap_excluded_filter_cutoffs() -> Result<(), Box<dyn std::error::Error>>
    {
        let source = include_bytes!(
            "../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip"
        );
        let DecodedArchive::Native {
            document, assets, ..
        } = archive::decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT)?
        else {
            return Err("native project".into());
        };
        let snapshot = crate::owned_patch_cases::capture(document.into_candidate(), assets);
        let instance = &snapshot.document().data().instruments[0];
        let filter_id = instance
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
            .map(|n| n.id)
            .ok_or("missing filter")?;
        let (_, host, limits) = offline_export::settings(DeviceSampleRate::DVD_QUALITY)?;
        let graph = compile_route(
            &snapshot,
            GraphRoute::Audition(instance),
            host,
            &limits,
            MixPolicy::FloatHeadroom,
            VoiceOwnership::Exclusive,
        )?;

        let (table_full, missing_full) = LiveParameterTable::for_audition(
            &snapshot,
            instance,
            &graph,
            DeviceSampleRate::DVD_QUALITY,
            None,
            Some(16),
        );
        assert!(missing_full.is_empty());
        assert!(
            table_full
                .entry(&LiveParameterTarget::filter_cutoff(filter_id))
                .is_some()
        );

        // When the slot cap excludes the filter cutoff, it must be reported in `missing_cutoffs`.
        let (table_capped, missing_capped) = LiveParameterTable::for_audition(
            &snapshot,
            instance,
            &graph,
            DeviceSampleRate::DVD_QUALITY,
            None,
            Some(0),
        );
        assert!(table_capped.is_empty());
        assert_eq!(missing_capped, vec![filter_id]);
        Ok(())
    }
}
