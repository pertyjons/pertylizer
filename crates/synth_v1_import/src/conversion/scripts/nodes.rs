//! Root Script nodes and second-pass graph-local reference binding.
mod reporting;
use super::{PreparedScriptValues, ScriptCensus, ScriptSourceProfile};
use crate::{
    authoring::native_parameters::native_parameter_assignment,
    conversion::{
        catalogue::{Catalogue, Module, ModuleProvenance},
        graph_parts::{GraphBindings, GraphConversionError, ModuleResolution},
        parameter_object::ParameterTarget,
        source::{JsonPointer, SourceDocument},
    },
};
use std::{collections::BTreeMap, sync::Arc};
use synth_core::{
    ModuleType, PortDirection,
    params::{MsegParam, Param, SamplerParam},
};
use synth_project_v2::{
    graph::NodeDefinition,
    identity::{NodeId, ScriptStateId},
    mod_matrix::{ModMatrixPosition, ModulationParameterLayer},
    native::{MsegSegmentParameter, MsegSegmentSlot},
    script_bindings::{
        ScriptBinding, ScriptBindingError, ScriptBindingTable, ScriptBindingTarget,
        ScriptModuleSelector, ScriptParameterAddress, ScriptParameterRepresentation,
    },
    scripts::ScriptDefinition,
    values::{ParameterKey, PortKey},
};

#[derive(Debug, thiserror::Error)]
pub enum ScriptConversionError {
    #[error("Script conversion source and module kind do not match")]
    SourceContext,
    #[error("Script source getter for {kind:?}.{parameter} still needs qualification")]
    PendingGetter { kind: ModuleType, parameter: String },
    #[error("Script native scalar projection for {kind:?}.{parameter} is not implemented")]
    PendingProjection { kind: ModuleType, parameter: String },
    #[error(transparent)]
    Census(#[from] super::ScriptCensusError),
    #[error(transparent)]
    Values(#[from] super::ScriptValueError),
    #[error(transparent)]
    Binding(#[from] ScriptBindingError),
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum BindingIssue {
    InvalidAddress,
    OmittedOwner,
    UndeclaredOwner,
    OtherGraph,
    MissingMember,
    InactiveKnob,
    NonScalarIdentity,
    PreviousBlockSignal,
    UnsupportedKineticOutput,
    NonScalarRouting,
    DescriptorNormalizationUnqualified,
}
impl BindingIssue {
    fn code(self) -> &'static str {
        match self {
            Self::InvalidAddress => "v1_script_invalid_source_address",
            Self::OmittedOwner => "v1_script_omitted_binding_owner",
            Self::UndeclaredOwner => "v1_script_undeclared_binding_owner",
            Self::OtherGraph => "v1_script_cross_graph_binding",
            Self::MissingMember => "v1_script_missing_source_member",
            Self::InactiveKnob => "v1_script_inactive_knob_binding",
            Self::NonScalarIdentity => "v1_script_non_scalar_identity_binding",
            Self::PreviousBlockSignal => "v1_script_previous_block_signal_timing",
            Self::UnsupportedKineticOutput => "v1_script_unsupported_kinetic_output",
            Self::NonScalarRouting => "v1_script_non_scalar_routing_binding",
            Self::DescriptorNormalizationUnqualified => {
                "v1_script_descriptor_normalization_unqualified"
            }
        }
    }
}
#[derive(Debug)]
pub(crate) struct ScriptNodeTrace {
    prepared: PreparedScriptValues,
    target: ParameterTarget,
    provenance: ModuleProvenance,
    expected: NodeDefinition,
    issues: Vec<BindingIssue>,
    parent: Option<(NodeId, ModMatrixPosition)>,
}
impl ScriptNodeTrace {
    pub(crate) fn stage(
        source: Arc<SourceDocument>,
        path: JsonPointer,
        target: ParameterTarget,
        module: Module<'_>,
        state: ScriptStateId,
    ) -> Result<Self, ScriptConversionError> {
        let kind = match module.kind() {
            ModuleType::Script => ScriptSourceProfile::RootControl,
            ModuleType::AudioScript => ScriptSourceProfile::RootAudio,
            _ => return Err(ScriptConversionError::SourceContext),
        };
        if source.version() != module.provenance().version() {
            return Err(ScriptConversionError::SourceContext);
        }
        let census = ScriptCensus::capture(source, path, kind)?;
        let prepared = census.prepare_values()?;
        let definition = ScriptDefinition::new(
            prepared.census().domain(),
            prepared.census().text().clone(),
            state,
            prepared.parameter_state().clone(),
            ScriptBindingTable::empty(),
        );
        Ok(Self {
            prepared,
            target,
            provenance: module.provenance(),
            expected: NodeDefinition::Script(definition),
            issues: Vec::new(),
            parent: None,
        })
    }
    pub(crate) fn stage_child(
        prepared: PreparedScriptValues,
        target: ParameterTarget,
        parent: NodeId,
        position: ModMatrixPosition,
        state: ScriptStateId,
        provenance: ModuleProvenance,
    ) -> Result<Self, ScriptConversionError> {
        if prepared.census().profile() != ScriptSourceProfile::MatrixSlot(position)
            || provenance.kind() != ModuleType::ModMatrix
            || provenance.version() != prepared.census().source().version()
        {
            return Err(ScriptConversionError::SourceContext);
        }
        let definition = ScriptDefinition::new(
            prepared.census().domain(),
            prepared.census().text().clone(),
            state,
            prepared.parameter_state().clone(),
            ScriptBindingTable::empty(),
        );
        Ok(Self {
            prepared,
            target,
            provenance,
            expected: NodeDefinition::Script(definition),
            issues: Vec::new(),
            parent: Some((parent, position)),
        })
    }
    pub(crate) fn active_parameter(&self, member: &str) -> Option<ScriptParameterAddress> {
        if !self
            .prepared
            .descriptor()
            .parameters
            .iter()
            .any(|parameter| parameter.type_id == member)
        {
            return None;
        }
        let key = ParameterKey::try_from(member.to_owned()).ok()?;
        Some(ScriptParameterAddress::Script {
            node: self.node(),
            parameter: self.prepared.census().history().get(&key)?,
        })
    }
    pub(crate) fn definition(&self) -> &NodeDefinition {
        &self.expected
    }
    pub(crate) fn node(&self) -> NodeId {
        self.target.node
    }
    /// All retained roots and all dynamic knob histories exist before this read.
    pub(crate) fn bind(
        &self,
        bindings: &GraphBindings,
        scripts: &BTreeMap<NodeId, &Self>,
        catalogue: &Catalogue,
    ) -> Result<(ScriptBindingTable, Vec<BindingIssue>), GraphConversionError> {
        let mut rows = Vec::new();
        let mut issues = Vec::new();
        for selector in self.prepared.census().selectors() {
            match self.resolve(selector, bindings, scripts, catalogue)? {
                Ok(target) => {
                    if matches!(target, ScriptBindingTarget::Signal { .. }) {
                        issues.push(BindingIssue::PreviousBlockSignal);
                    }
                    if matches!(target, ScriptBindingTarget::Parameter { .. }) {
                        // The authored representation is explicit, but the native
                        // model does not carry V1 range/curve metadata. Preserve
                        // the reference without claiming equivalent execution.
                        issues.push(BindingIssue::DescriptorNormalizationUnqualified);
                    }
                    rows.push(ScriptBinding {
                        selector: selector.clone(),
                        target,
                    });
                }
                Err(issue) => issues.push(issue),
            }
        }
        Ok((
            ScriptBindingTable::new(rows).map_err(ScriptConversionError::from)?,
            issues,
        ))
    }
    pub(crate) fn finish(
        &mut self,
        table: ScriptBindingTable,
        issues: Vec<BindingIssue>,
    ) -> Result<(), ScriptConversionError> {
        let NodeDefinition::Script(script) = &self.expected else {
            return Err(ScriptConversionError::SourceContext);
        };
        self.expected = NodeDefinition::Script(script.with_bindings(table));
        self.issues = issues;
        Ok(())
    }
    fn resolve(
        &self,
        selector: &ScriptModuleSelector,
        bindings: &GraphBindings,
        scripts: &BTreeMap<NodeId, &Self>,
        catalogue: &Catalogue,
    ) -> Result<Result<ScriptBindingTarget, BindingIssue>, GraphConversionError> {
        let address = format!(
            "{}-{}",
            selector.module().as_str(),
            selector.instance().as_u32()
        );
        let binding =
            match bindings.resolve(self.prepared.census().source(), bindings.scope(), &address)? {
                ModuleResolution::Retained(binding) => binding,
                ModuleResolution::Omitted => {
                    return Ok(Err(
                        if selector.module().as_str() == ModuleType::KineticModulator.prefix()
                            && matches!(selector.member().as_str(), "vel" | "acc")
                        {
                            BindingIssue::UnsupportedKineticOutput
                        } else {
                            BindingIssue::OmittedOwner
                        },
                    ));
                }
                ModuleResolution::Undeclared => return Ok(Err(BindingIssue::UndeclaredOwner)),
                ModuleResolution::InvalidAddress => return Ok(Err(BindingIssue::InvalidAddress)),
            };
        if binding.graph() != self.target.graph || !binding.kind().is_voice_module() {
            return Ok(Err(BindingIssue::OtherGraph));
        }
        let module = catalogue
            .module(self.prepared.census().source().version(), binding.kind())
            .ok_or(ScriptConversionError::SourceContext)?;
        let member = selector.member().as_str();
        // Actual V1 lookup gives a real output port priority over a parameter.
        if module.ports().any(|port| {
            *port.direction() == PortDirection::Output && port.name().as_str() == member
        }) {
            return Ok(Ok(ScriptBindingTarget::Signal {
                node: binding.node(),
                port: PortKey::try_from(member.to_owned())?,
            }));
        }
        if binding.kind() == ModuleType::KineticModulator && matches!(member, "vel" | "acc") {
            return Ok(Err(BindingIssue::UnsupportedKineticOutput));
        }
        let address = if let Some(script) = scripts.get(&binding.node()) {
            if !script
                .prepared
                .descriptor()
                .parameters
                .iter()
                .any(|parameter| parameter.type_id == member)
            {
                return Ok(Err(
                    if script
                        .prepared
                        .census()
                        .history()
                        .get(selector.member())
                        .is_some()
                    {
                        BindingIssue::InactiveKnob
                    } else {
                        BindingIssue::MissingMember
                    },
                ));
            }
            let parameter = script
                .prepared
                .census()
                .history()
                .get(selector.member())
                .ok_or(ScriptConversionError::SourceContext)?;
            ScriptParameterAddress::Script {
                node: binding.node(),
                parameter,
            }
        } else {
            let Some(parameter) = module
                .parameters()
                .find(|parameter| parameter.type_id() == member)
            else {
                return Ok(Err(BindingIssue::MissingMember));
            };
            if matches!(
                parameter.template(),
                Param::Sampler(SamplerParam::SampleSelect(_))
            ) {
                return Ok(Err(BindingIssue::NonScalarIdentity));
            }
            if matches!(
                parameter.template(),
                Param::ModMatrix(
                    synth_core::ModMatrixParam::SlotSource(..)
                        | synth_core::ModMatrixParam::SlotDestination(..)
                )
            ) {
                return Ok(Err(BindingIssue::NonScalarRouting));
            }
            if !qualified_static_getter(binding.kind()) {
                return Err(ScriptConversionError::PendingGetter {
                    kind: binding.kind(),
                    parameter: member.to_owned(),
                }
                .into());
            }
            let key = native_key(binding.node(), binding.kind(), *parameter.template())?;
            ScriptParameterAddress::Native {
                node: binding.node(),
                parameter: key,
            }
        };
        Ok(Ok(ScriptBindingTarget::Parameter {
            address,
            layer: ModulationParameterLayer::Base,
            representation: ScriptParameterRepresentation::NormalizedDescriptor,
        }))
    }
}
fn qualified_static_getter(kind: ModuleType) -> bool {
    matches!(
        kind,
        ModuleType::Amplifier
            | ModuleType::AudioInput
            | ModuleType::Envelope
            | ModuleType::Filter
            | ModuleType::Lfo
            | ModuleType::Mixer
            | ModuleType::Mseg
            | ModuleType::Noise
            | ModuleType::Oscillator
            | ModuleType::StereoOutput
            | ModuleType::WavetableOsc
            | ModuleType::Sampler
            | ModuleType::ModMatrix
            | ModuleType::SignalMonitor
    )
}

/// Existing declared native keys, independent of serialized collection order.
pub(crate) fn native_key(
    node: NodeId,
    kind: ModuleType,
    parameter: Param,
) -> Result<ParameterKey, ScriptConversionError> {
    let fail = || ScriptConversionError::PendingProjection {
        kind,
        parameter: format!("{parameter:?}"),
    };
    let role = match parameter {
        Param::Mseg(MsegParam::SegmentTime(slot, _)) => Some((slot, MsegSegmentParameter::Time)),
        Param::Mseg(MsegParam::SegmentLevel(slot, _)) => Some((slot, MsegSegmentParameter::Level)),
        Param::Mseg(MsegParam::SegmentCurve(slot, _)) => Some((slot, MsegSegmentParameter::Curve)),
        _ => None,
    };
    if let Some((slot, role)) = role {
        return MsegSegmentSlot::try_from(slot)
            .map_err(|_| fail())?
            .parameter_key(role)
            .map_err(|_| fail());
    }
    match parameter {
        Param::ModMatrix(synth_core::ModMatrixParam::GridSize(_)) => {
            return ParameterKey::try_from("grid_size".to_owned()).map_err(|_| fail());
        }
        Param::ModMatrix(synth_core::ModMatrixParam::SlotAmount(slot, _)) => {
            return synth_project_v2::mod_matrix::ModMatrixPosition::try_from(slot)
                .map_err(|_| fail())?
                .parameter_key(synth_project_v2::mod_matrix::ModMatrixParameter::Amount)
                .map_err(|_| fail());
        }
        Param::ModMatrix(synth_core::ModMatrixParam::SlotEnabled(slot, _)) => {
            return synth_project_v2::mod_matrix::ModMatrixPosition::try_from(slot)
                .map_err(|_| fail())?
                .parameter_key(synth_project_v2::mod_matrix::ModMatrixParameter::Enabled)
                .map_err(|_| fail());
        }
        _ => {}
    }
    let (field, _) = native_parameter_assignment(node, kind, parameter).map_err(|_| fail())?;
    field
        .strip_prefix('/')
        .and_then(|field| ParameterKey::try_from(field.to_owned()).ok())
        .ok_or_else(fail)
}
