//! Resolve structural coordinates from the final canonical snapshot, never from
//! source positions. Whole nodes, edges and editor values are checked first.
use super::super::report::{
    CapabilityId, NativeReportTarget, PolicyId, ReportAction, ReportBuilder, ReportDestination,
    ReportOwner, SnapshotFieldPath,
};
use super::*;
use synth_project_v2::{
    document::ProjectDocument,
    graph::{GraphDefinition, NodeDefinition},
};

pub(super) struct Locations {
    pub(super) empty_nodes: BTreeMap<GraphId, JsonPointer>,
    pub(super) empty_edges: BTreeMap<GraphId, JsonPointer>,
    pub(super) nodes: BTreeMap<NodeId, JsonPointer>,
    pub(super) edges: BTreeMap<EdgeId, JsonPointer>,
    pub(super) positions: BTreeMap<NodeId, JsonPointer>,
}
impl GraphTrace {
    /// Any failed binding, row or parameter emission poisons report completion.
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        match self.emit_checked(report) {
            Ok(()) => Ok(()),
            Err(error) => Err(report.reject(error)),
        }
    }
    pub(crate) fn emit_captured_report(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<(), ReportError> {
        let pair = self
            .standalone_sampler_capture
            .as_ref()
            .ok_or(ReportError::Source)?;
        if !report.binds_captured(pair) {
            return Err(report.reject(ReportError::Source));
        }
        report.with_captured_origin(super::super::report::CapturedOrigin::Graph, |report| {
            self.emit_bound(report, true)
        })?;
        report.complete_captured_stage(super::super::report::CapturedStage::Graph)
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if self.standalone_sampler_capture.is_some() {
            return Err(ReportError::StandaloneCaptureRequired);
        }
        self.emit_bound(report, false)
    }
    fn emit_bound(self, report: &mut ReportBuilder<'_>, captured: bool) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) || !report.binds_catalogue(&self.revision) {
            return Err(ReportError::Source);
        }
        let locations = if self.retained {
            Some(self.locations(report.target())?)
        } else {
            if self
                .targets
                .ids()
                .any(|graph| report.target().dsp_graph(graph).is_some())
            {
                return Err(ReportError::Destination);
            }
            None
        };
        for row in &self.rows {
            emit_structural_row(row, locations.as_ref(), report)?;
        }
        let unhosted = self.targets.instrument().is_none();
        // A different execution block size can change these two vowel-CV laws.
        let vowel_inputs: std::collections::BTreeSet<_> = self
            .edges
            .iter()
            .filter(|edge| edge.to.port.as_str() == "vowel_cv")
            .map(|edge| edge.to.node)
            .collect();
        let pitch_cv_inputs: std::collections::BTreeSet<_> = self
            .edges
            .iter()
            .filter(|edge| matches!(edge.to.port.as_str(), "pitch_cv" | "freq_cv" | "fm"))
            .map(|edge| (edge.to.node, edge.to.port.as_str()))
            .collect();
        let clock_inputs: std::collections::BTreeSet<_> = self
            .edges
            .iter()
            .filter(|edge| edge.to.port.as_str() == "clock")
            .map(|edge| edge.to.node)
            .collect();
        for module in self.modules {
            let playback_difference = match &module.node.definition {
                NodeDefinition::AmFormant(_) | NodeDefinition::FormantFilter(_)
                    if vowel_inputs.contains(&module.node.id) =>
                {
                    Some("v1_vowel_cv_depends_on_processing_block_size")
                }
                NodeDefinition::VoiceSynth(_) if vowel_inputs.contains(&module.node.id) => Some(
                    crate::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::VoiceSynthMidQuantumBlockNorm
                        .capability_id(),
                ),
                NodeDefinition::MechanicalNoise(_) | NodeDefinition::DriftGenerator(_) => {
                    Some("v1_noise_sequence_uses_native_voice_identity")
                }
                NodeDefinition::AdditiveOsc(v) if v.glide_time.as_seconds().as_f32() != 0.0 => {
                    Some("native_per_oscillator_glide_playback_unqualified")
                }
                NodeDefinition::SubOscillator(v) if v.glide_time.as_seconds().as_f32() != 0.0 => {
                    Some("native_per_oscillator_glide_playback_unqualified")
                }
                _ => None,
            };
            if let Some(capability) = playback_difference {
                report.record_interpreted(
                    module.path.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new(capability.into())?,
                    },
                )?;
            }
            if matches!(module.node.definition, NodeDefinition::AmFormant(_))
                && vowel_inputs.contains(&module.node.id)
            {
                report.record_interpreted(
                    module.path.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new(
                            crate::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::AmFormantPerSampleVowelCv
                                .capability_id()
                                .into(),
                        )?,
                    },
                )?;
            }
            let pitch_port = match &module.node.definition {
                NodeDefinition::SubOscillator(_)
                | NodeDefinition::AmFormant(_)
                | NodeDefinition::PadSynth(_)
                | NodeDefinition::GranularOsc(_) => Some("pitch_cv"),
                NodeDefinition::AdditiveOsc(_)
                | NodeDefinition::RingMod(_)
                | NodeDefinition::FractalOsc(_) => Some("freq_cv"),
                NodeDefinition::WavetableOscillator(_) => Some("fm"),
                _ => None,
            };
            if pitch_port.is_some_and(|port| pitch_cv_inputs.contains(&(module.node.id, port))) {
                report.record_interpreted(
                    module.path.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new(
                            crate::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::ExtendedPitchCvRange
                                .capability_id()
                                .into(),
                        )?,
                    },
                )?;
            }
            if let NodeDefinition::TuringMachine(tm) = &module.node.definition
                && tm.range.as_normalized().as_f32() <= 0.5
                && clock_inputs.contains(&module.node.id)
            {
                report.record_interpreted(
                    module.path.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new(
                            crate::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::TuringMachineRangeAndExternalGate
                                .capability_id()
                                .into(),
                        )?,
                    },
                )?;
            }
            if module.source_kind.is_visualizer() || module.source_kind == ModuleType::SignalMonitor
            {
                report.record_interpreted(
                    module.path.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new(
                            if self.targets.instrument().is_some() {
                                "v1_project_observation_not_installed"
                            } else {
                                "v1_unhosted_observation_not_installed"
                            }
                            .to_owned(),
                        )?,
                    },
                )?;
            }
            if module.stale_prefix {
                report.record_interpreted(
                    graph_field_path(&self.source, &module.path, ProjectRecordKind::Module, "id"),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(module.node.id),
                        capability: CapabilityId::new("v1_id_prefix_type_disagreement".to_owned())?,
                    },
                )?;
            }
            if unhosted {
                if matches!(
                    module.source_kind,
                    ModuleType::Amplifier | ModuleType::StereoOutput
                ) {
                    report.record_interpreted(
                        module.path.clone(),
                        ReportAction::Unqualified {
                            owner: ReportOwner::entity(module.node.id),
                            capability: CapabilityId::new(
                                "v1_unhosted_port_migration_uses_patch_load_law".into(),
                            )?,
                        },
                    )?;
                }
                let mut script_owners = Vec::new();
                match &module.parameters {
                    ModuleParameters::Script(script) => script_owners.push(script.node()),
                    ModuleParameters::Matrix(matrix) => {
                        script_owners.extend(matrix.scripts().map(|script| script.node()))
                    }
                    _ => {}
                }
                for owner in script_owners {
                    report.record_interpreted(
                        module.path.clone(),
                        ReportAction::Unqualified {
                            owner: ReportOwner::entity(owner),
                            capability: CapabilityId::new(
                                "v1_unhosted_script_program_uses_patch_load_law".into(),
                            )?,
                        },
                    )?;
                    report.record_interpreted(
                        module.path.clone(),
                        ReportAction::Unqualified {
                            owner: ReportOwner::entity(owner),
                            capability: CapabilityId::new(
                                "v1_unhosted_references_resolve_only_declared_members".into(),
                            )?,
                        },
                    )?;
                }
                if matches!(
                    module.source_kind,
                    ModuleType::Script | ModuleType::AudioScript | ModuleType::ModMatrix
                ) {
                    report.record_interpreted(
                        module.path.clone(),
                        ReportAction::Unqualified {
                            owner: ReportOwner::entity(module.node.id),
                            capability: CapabilityId::new(
                                "v1_unhosted_header_and_references_follow_patch_load_law".into(),
                            )?,
                        },
                    )?;
                }
            }
            if captured && !matches!(module.parameters, ModuleParameters::StandaloneSampler) {
                let parameters = graph_field_path(
                    &self.source,
                    &module.path,
                    ProjectRecordKind::Module,
                    "parameters",
                );
                if self
                    .source
                    .value(&parameters)
                    .is_some_and(|raw| !raw.starts_with('{'))
                    && !matches!(module.parameters, ModuleParameters::Matrix(_))
                {
                    report.record_interpreted(
                        parameters,
                        ReportAction::Omitted {
                            reason: Omission::InvalidValue,
                        },
                    )?;
                }
                let pair = self
                    .standalone_sampler_capture
                    .as_ref()
                    .ok_or(ReportError::Source)?;
                if let Some(empty) = super::super::report::CapturedEvidence::empty_parameters(
                    Arc::clone(pair),
                    &module.path,
                )? {
                    report.record_captured(empty)?;
                }
            }
            match module.parameters {
                ModuleParameters::Scalar(trace) => (*trace).emit_report(report)?,
                ModuleParameters::Sampler(trace) => (*trace).emit_report(report)?,
                ModuleParameters::Script(trace) => (*trace).emit_report(report)?,
                ModuleParameters::Matrix(trace) => (*trace).emit_report(report)?,
                ModuleParameters::StandaloneSampler if captured => {}
                ModuleParameters::StandaloneSampler => {
                    return Err(ReportError::StandaloneCaptureRequired);
                }
            }
        }
        for trace in self.omitted_samplers {
            trace.emit_report(report)?;
        }
        for converted in self.standalone_sampler_nodes {
            converted.trace.emit_captured_report(report)?;
        }
        if self.retained {
            for graph in self.targets.ids() {
                report.record_interpreted(
                    self.scope.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(graph),
                        capability: CapabilityId::new("v1_graph_execution".to_owned())?,
                    },
                )?;
            }
        }
        Ok(())
    }
    fn locations(&self, native: NativeReportTarget<'_>) -> Result<Locations, ReportError> {
        // Ownership is part of the mapping: a patch graph and a channel graph
        // from different instruments cannot satisfy the source instrument.
        match self.targets {
            GraphTargets::Instrument(targets) => {
                if !native.instrument_pair(targets.voice(), targets.effects()) {
                    return Err(ReportError::Destination);
                }
            }
            GraphTargets::Unhosted(graph) => {
                if !native.is_unhosted_graph(graph) {
                    return Err(ReportError::Destination);
                }
                let actual = native.dsp_graph(graph).ok_or(ReportError::Destination)?;
                if actual.nodes.len() != self.modules.len()
                    || actual.edges.len() != self.edges.len()
                {
                    return Err(ReportError::Destination);
                }
            }
        }
        let mut locations = Locations {
            empty_nodes: BTreeMap::new(),
            empty_edges: BTreeMap::new(),
            nodes: BTreeMap::new(),
            edges: BTreeMap::new(),
            positions: BTreeMap::new(),
        };
        for graph in self.targets.ids() {
            let (actual, path) = native
                .graph_location(graph)
                .ok_or(ReportError::Destination)?;
            if actual.nodes.is_empty() {
                locations.empty_nodes.insert(graph, path.member("nodes"));
            }
            if actual.edges.is_empty() {
                locations.empty_edges.insert(graph, path.member("edges"));
            }
        }
        for module in &self.modules {
            let (graph, path) = native
                .graph_location(module.graph)
                .ok_or(ReportError::Destination)?;
            let (index, actual) = graph
                .nodes
                .iter()
                .enumerate()
                .find(|(_, node)| node.id == module.node.id)
                .ok_or(ReportError::Destination)?;
            if actual != &module.node {
                return Err(ReportError::Destination);
            }
            locations
                .nodes
                .insert(actual.id, path.member("nodes").member(&index.to_string()));
            let mut positions = Vec::new();
            for (layout, prefix) in native.layout_locations() {
                for (index, position) in layout.nodes.iter().enumerate() {
                    if position.node == actual.id {
                        positions.push((
                            prefix
                                .member("nodes")
                                .member(&index.to_string())
                                .member("position"),
                            position,
                        ));
                    }
                }
            }
            let [(path, actual_position)] = positions.as_slice() else {
                return Err(ReportError::Destination);
            };
            if *actual_position != &module.position {
                return Err(ReportError::Destination);
            }
            locations.positions.insert(actual.id, path.clone());
        }
        let (graph, path) = native
            .graph_location(self.targets.primary())
            .ok_or(ReportError::Destination)?;
        for expected in &self.edges {
            let (index, actual) = graph
                .edges
                .iter()
                .enumerate()
                .find(|(_, edge)| edge.id == expected.id)
                .ok_or(ReportError::Destination)?;
            if actual != expected {
                return Err(ReportError::Destination);
            }
            locations
                .edges
                .insert(actual.id, path.member("edges").member(&index.to_string()));
        }
        Ok(locations)
    }
}
pub(crate) fn graph_location(
    native: &ProjectDocument,
    id: GraphId,
) -> Option<(&GraphDefinition, JsonPointer)> {
    let data = native.data();
    for (index, instrument) in data.instruments.iter().enumerate() {
        let root = JsonPointer::root()
            .member("instruments")
            .member(&index.to_string());
        if instrument.patch.graph.id == id {
            return Some((
                &instrument.patch.graph,
                root.member("patch").member("graph"),
            ));
        }
        if instrument.channel.inserts.id == id {
            return Some((
                &instrument.channel.inserts,
                root.member("channel").member("inserts"),
            ));
        }
    }
    if data.master.effects.id == id {
        return Some((
            &data.master.effects,
            JsonPointer::root().member("master").member("effects"),
        ));
    }
    for (index, bus) in data.returns.iter().enumerate() {
        if bus.effects.id == id {
            return Some((
                &bus.effects,
                JsonPointer::root()
                    .member("returns")
                    .member(&index.to_string())
                    .member("effects"),
            ));
        }
    }
    None
}
pub(super) fn destination(
    target: &Destination,
    locations: &Locations,
) -> Result<ReportDestination, ReportError> {
    let required = |path: Option<&JsonPointer>| path.cloned().ok_or(ReportError::Destination);
    let path = match target {
        Destination::Node(node) => return Ok(ReportDestination::entity(*node)),
        Destination::Definition(node) => required(locations.nodes.get(node))?.member("definition"),
        Destination::EmptyNodes(graph) => required(locations.empty_nodes.get(graph))?,
        Destination::EmptyEdges(graph) => required(locations.empty_edges.get(graph))?,
        Destination::Edge(edge) => return Ok(ReportDestination::entity(*edge)),
        Destination::Description(node) => {
            required(locations.nodes.get(node))?.member("description")
        }
        Destination::Position(node, axis) => {
            required(locations.positions.get(node))?.member(axis.name())
        }
        Destination::EdgeValue(edge) => required(locations.edges.get(edge))?,
        Destination::Endpoint(edge, direction, field) => required(locations.edges.get(edge))?
            .member(if *direction == PortDirection::Output {
                "from"
            } else {
                "to"
            })
            .member(match field {
                EndpointPart::Node => "node",
                EndpointPart::Port => "port",
            }),
    };
    Ok(ReportDestination::SnapshotField {
        field: SnapshotFieldPath::parse(path.as_str().to_owned())?,
    })
}

pub(super) fn emit_structural_row(
    row: &Row,
    locations: Option<&Locations>,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    if (row.captured_only && report.captured_pair().is_none() && !report.is_complete_project())
        || (matches!(row.origin, RowOrigin::ProjectOnlySource) && !report.is_complete_project())
    {
        return Ok(());
    }
    if let Disposition::Omitted(reason) = row.disposition
        && report.is_complete_project()
    {
        report.omit_interpreted_value(row.path.clone(), reason)?;
        return Ok(());
    }
    let action = match &row.disposition {
        Disposition::Omitted(reason) => ReportAction::Omitted { reason: *reason },
        disposition => {
            let destination = destination(
                row.destination.as_ref().ok_or(ReportError::Destination)?,
                locations.ok_or(ReportError::Destination)?,
            )?;
            match disposition {
                Disposition::Exact => ReportAction::Exact { destination },
                Disposition::Normalized(reason, policy) => ReportAction::Normalized {
                    destination,
                    reason: *reason,
                    policy: PolicyId::new((*policy).to_owned())?,
                    evidence: None,
                },
                Disposition::ZeroCanonicalization(evidence) => ReportAction::Normalized {
                    destination,
                    reason: Normalization::SourceType,
                    policy: PolicyId::new("native_zero_canonicalization_v1".to_owned())?,
                    evidence: Some(evidence.clone()),
                },
                Disposition::Omitted(_) => return Err(ReportError::Destination),
            }
        }
    };
    if report.is_complete_project() && matches!(row.origin, RowOrigin::DefaultAnchor) {
        report.record(row.path.clone(), action)?;
    } else {
        report.record_interpreted(row.path.clone(), action)?;
    }
    Ok(())
}
