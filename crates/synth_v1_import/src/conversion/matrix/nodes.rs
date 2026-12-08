//! Native Matrix staging; reference and Script binding waits for the full census.
mod reporting;
use super::{
    MatrixObjectDisposition, MatrixProgramError, MatrixReferenceCensus, MatrixReferenceError,
    MatrixValueError, PreparedMatrixValues,
};
use crate::conversion::{
    catalogue::{Catalogue, Module},
    graph_parts::{GraphBindings, GraphConversionError, ModGridModuleBindings, ModuleResolution},
    parameter_object::ParameterTarget,
    scripts::{
        ScriptCensusDiagnostic,
        nodes::{ScriptConversionError, ScriptNodeTrace, native_key},
    },
    source::JsonPointer,
};
use std::collections::BTreeMap;
use synth_core::{
    DestAddr, ModuleType, PortDirection, SrcAddr,
    params::{ModMatrixGridSize, ModMatrixParam, Param, SamplerParam},
};
use synth_project_v2::{
    authoring::AllocationBatch,
    graph::NodeDefinition,
    identity::{AllocationError, NodeId},
    mod_matrix::{
        ControlScriptNode, ModMatrixDataError, ModMatrixDefinition, ModMatrixPosition,
        ModMatrixSlot, ModulationParameter, ModulationSource,
    },
    script_bindings::ScriptParameterAddress,
    values::{BipolarAmount, ParameterKey, PortKey, ValueError},
};

enum ReferenceBindings<'a> {
    Patch(&'a GraphBindings),
    ModGrid(&'a ModGridModuleBindings, &'a JsonPointer),
}
impl ReferenceBindings<'_> {
    fn resolve(
        &self,
        source: &std::sync::Arc<crate::conversion::source::SourceDocument>,
        address: &str,
    ) -> Result<ModuleResolution, GraphConversionError> {
        match self {
            Self::Patch(bindings) => bindings.resolve(source, bindings.scope(), address),
            Self::ModGrid(bindings, scope) => bindings.resolve(source, scope, address),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum MatrixConversionError {
    #[error("Matrix conversion does not match the checked source/state")]
    Context,
    #[error(transparent)]
    Reference(#[from] MatrixReferenceError),
    #[error(transparent)]
    Values(#[from] MatrixValueError),
    #[error(transparent)]
    Programs(#[from] MatrixProgramError),
    #[error(transparent)]
    Script(#[from] ScriptConversionError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Data(#[from] ModMatrixDataError),
    #[error(transparent)]
    Value(#[from] ValueError),
}
#[derive(Debug, Clone, Copy)]
pub(crate) enum ReferenceIssue {
    OmittedOwner,
    UndeclaredOwner,
    InvalidAddress,
    UnsupportedKineticOutput,
    OtherGraph,
    MissingMember,
    NormalizedParameterSource,
    NonScalarDestination,
}
impl ReferenceIssue {
    fn code(self) -> &'static str {
        match self {
            Self::OmittedOwner => "v1_matrix_omitted_reference_owner",
            Self::UndeclaredOwner => "v1_matrix_undeclared_reference_owner",
            Self::InvalidAddress => "v1_matrix_invalid_reference_address",
            Self::UnsupportedKineticOutput => "v1_matrix_unsupported_kinetic_output",
            Self::OtherGraph => "v1_matrix_cross_graph_reference",
            Self::MissingMember => "v1_matrix_missing_reference_member",
            Self::NormalizedParameterSource => {
                "v1_matrix_normalized_parameter_source_unrepresented"
            }
            Self::NonScalarDestination => "v1_matrix_non_scalar_destination",
        }
    }
}
#[derive(Debug)]
pub(crate) struct ReferenceDiagnostic {
    position: ModMatrixPosition,
    source: bool,
    issue: ReferenceIssue,
}
#[derive(Debug)]
pub(crate) struct MatrixNodeTrace {
    values: PreparedMatrixValues,
    target: ParameterTarget,
    expected: NodeDefinition,
    children: BTreeMap<ModMatrixPosition, ScriptNodeTrace>,
    program_diagnostics: Vec<ScriptCensusDiagnostic>,
    program_object: MatrixObjectDisposition,
    references: Vec<ReferenceDiagnostic>,
}
impl MatrixNodeTrace {
    pub(crate) fn stage(
        census: &MatrixReferenceCensus,
        path: JsonPointer,
        target: ParameterTarget,
        module: Module<'_>,
        allocation: &mut AllocationBatch,
    ) -> Result<Self, MatrixConversionError> {
        let values = census.prepare_values(path, module)?;
        Self::stage_values(values, target, allocation)
    }
    pub(crate) fn stage_mod_grid(
        source: std::sync::Arc<crate::conversion::source::SourceDocument>,
        path: JsonPointer,
        target: ParameterTarget,
        module: Module<'_>,
        limits: crate::conversion::parameter_object::ModGridParameterLimits,
        allocation: &mut AllocationBatch,
    ) -> Result<Self, MatrixConversionError> {
        let values = super::prepare_mod_grid_matrix_values(source, path, module, limits)?;
        Self::stage_values(values, target, allocation)
    }
    fn stage_values(
        values: PreparedMatrixValues,
        target: ParameterTarget,
        allocation: &mut AllocationBatch,
    ) -> Result<Self, MatrixConversionError> {
        let (programs, program_diagnostics, program_object) =
            values.prepare_programs()?.into_parts();
        let mut children = BTreeMap::new();
        for (position, prepared) in programs {
            let node = allocation.allocate()?;
            let state = allocation.allocate()?;
            children.insert(
                position,
                ScriptNodeTrace::stage_child(
                    prepared,
                    ParameterTarget {
                        graph: target.graph,
                        node,
                    },
                    target.node,
                    position,
                    state,
                    values.provenance().clone(),
                )?,
            );
        }
        let initial = (0..16_u8)
            .map(|index| {
                Ok(ModMatrixSlot {
                    position: ModMatrixPosition::try_from(index)?,
                    source: None,
                    destination: None,
                    amount: BipolarAmount::try_from(0.0)?,
                    enabled: false,
                    script: None,
                })
            })
            .collect::<Result<Vec<_>, MatrixConversionError>>()?;
        let mut this = Self {
            values,
            target,
            expected: NodeDefinition::ModMatrix(Box::new(ModMatrixDefinition::new(
                synth_project_v2::choices::ModMatrixGridSize::Grid1x1,
                initial,
            )?)),
            children,
            program_diagnostics,
            program_object,
            references: Vec::new(),
        };
        // A complete sixteen-role definition is assembled before it can escape.
        this.expected = this.definition_from_slots(this.empty_slots()?)?;
        Ok(this)
    }
    pub(crate) const fn node(&self) -> NodeId {
        self.target.node
    }
    pub(crate) fn definition(&self) -> &NodeDefinition {
        &self.expected
    }
    pub(crate) fn scripts(&self) -> impl Iterator<Item = &ScriptNodeTrace> {
        self.children.values()
    }
    pub(crate) fn scripts_mut(&mut self) -> impl Iterator<Item = &mut ScriptNodeTrace> {
        self.children.values_mut()
    }
    fn grid(&self) -> Result<ModMatrixGridSize, MatrixConversionError> {
        self.values
            .values()
            .iter()
            .find_map(|value| {
                if let Param::ModMatrix(ModMatrixParam::GridSize(grid)) = value {
                    Some(*grid)
                } else {
                    None
                }
            })
            .ok_or(MatrixConversionError::Context)
    }
    fn role(&self, template: Param) -> Result<Param, MatrixConversionError> {
        use synth_core::ModuleParam;
        self.values
            .values()
            .iter()
            .find(|value| value.same_kind(&template))
            .copied()
            .ok_or(MatrixConversionError::Context)
    }
    fn empty_slots(&self) -> Result<Vec<ModMatrixSlot>, MatrixConversionError> {
        let mut slots = Vec::new();
        for index in 0..16_u8 {
            let position = ModMatrixPosition::try_from(index)?;
            let Param::ModMatrix(ModMatrixParam::SlotAmount(_, amount)) =
                self.role(Param::ModMatrix(ModMatrixParam::SlotAmount(
                    index,
                    synth_core::BipolarValue::CENTER,
                )))?
            else {
                return Err(MatrixConversionError::Context);
            };
            let Param::ModMatrix(ModMatrixParam::SlotEnabled(_, enabled)) =
                self.role(Param::ModMatrix(ModMatrixParam::SlotEnabled(index, false)))?
            else {
                return Err(MatrixConversionError::Context);
            };
            slots.push(ModMatrixSlot {
                position,
                source: None,
                destination: None,
                amount: BipolarAmount::try_from(amount.as_f32())?,
                enabled,
                script: self.child(position)?,
            });
        }
        Ok(slots)
    }
    fn child(
        &self,
        position: ModMatrixPosition,
    ) -> Result<Option<ControlScriptNode>, MatrixConversionError> {
        self.children
            .get(&position)
            .map(|child| {
                let NodeDefinition::Script(definition) = child.definition() else {
                    return Err(MatrixConversionError::Context);
                };
                Ok(ControlScriptNode::new(
                    child.node(),
                    String::new(),
                    definition.clone(),
                )?)
            })
            .transpose()
    }
    fn definition_from_slots(
        &self,
        slots: Vec<ModMatrixSlot>,
    ) -> Result<NodeDefinition, MatrixConversionError> {
        Ok(NodeDefinition::ModMatrix(Box::new(
            ModMatrixDefinition::new(
                synth_project_v2::choices::ModMatrixGridSize::from_index(self.grid()?.index()),
                slots,
            )?,
        )))
    }
    pub(crate) fn bind(
        &self,
        bindings: &GraphBindings,
        scripts: &BTreeMap<NodeId, &ScriptNodeTrace>,
        catalogue: &Catalogue,
    ) -> Result<(Vec<ModMatrixSlot>, Vec<ReferenceDiagnostic>), GraphConversionError> {
        self.bind_in(&ReferenceBindings::Patch(bindings), scripts, catalogue)
    }
    pub(crate) fn bind_mod_grid(
        &self,
        bindings: &ModGridModuleBindings,
        catalogue: &Catalogue,
    ) -> Result<(Vec<ModMatrixSlot>, Vec<ReferenceDiagnostic>), GraphConversionError> {
        if !self.values.is_mod_grid() || !self.children.is_empty() {
            return Err(GraphConversionError::SourceContext);
        }
        let scope = self
            .values
            .module()
            .parent()
            .and_then(|node| node.parent())
            .and_then(|nodes| nodes.parent())
            .ok_or(GraphConversionError::SourceContext)?;
        if !bindings.binds(self.values.source(), &scope, self.target.graph) {
            return Err(GraphConversionError::SourceContext);
        }
        self.bind_in(
            &ReferenceBindings::ModGrid(bindings, &scope),
            &BTreeMap::new(),
            catalogue,
        )
    }
    fn bind_in(
        &self,
        bindings: &ReferenceBindings<'_>,
        scripts: &BTreeMap<NodeId, &ScriptNodeTrace>,
        catalogue: &Catalogue,
    ) -> Result<(Vec<ModMatrixSlot>, Vec<ReferenceDiagnostic>), GraphConversionError> {
        let mut slots = self.empty_slots()?;
        let mut diagnostics = Vec::new();
        for slot in &mut slots {
            let index = slot.position.as_u8();
            let Param::ModMatrix(ModMatrixParam::SlotSource(_, source)) =
                self.role(Param::ModMatrix(ModMatrixParam::SlotSource(index, None)))?
            else {
                return Err(MatrixConversionError::Context.into());
            };
            let Param::ModMatrix(ModMatrixParam::SlotDestination(_, destination)) = self.role(
                Param::ModMatrix(ModMatrixParam::SlotDestination(index, None)),
            )?
            else {
                return Err(MatrixConversionError::Context.into());
            };
            if let Some(source) = source {
                match self.source(source, bindings, scripts, catalogue)? {
                    Ok(value) => slot.source = Some(value),
                    Err(issue) => diagnostics.push(ReferenceDiagnostic {
                        position: slot.position,
                        source: true,
                        issue,
                    }),
                }
            }
            if let Some(destination) = destination {
                match self.destination(destination, bindings, scripts, catalogue)? {
                    Ok(value) => slot.destination = Some(value),
                    Err(issue) => diagnostics.push(ReferenceDiagnostic {
                        position: slot.position,
                        source: false,
                        issue,
                    }),
                }
            }
        }
        Ok((slots, diagnostics))
    }
    pub(crate) fn finish(
        &mut self,
        mut slots: Vec<ModMatrixSlot>,
        references: Vec<ReferenceDiagnostic>,
    ) -> Result<(), MatrixConversionError> {
        for slot in &mut slots {
            slot.script = self.child(slot.position)?;
        }
        self.expected = self.definition_from_slots(slots)?;
        self.references = references;
        Ok(())
    }
    fn resolve(
        &self,
        kind: ModuleType,
        instance: u16,
        bindings: &ReferenceBindings<'_>,
    ) -> Result<
        Result<crate::conversion::graph_parts::ModuleBinding, ReferenceIssue>,
        GraphConversionError,
    > {
        Ok(
            match bindings.resolve(
                self.values.source(),
                &format!("{}-{instance}", kind.prefix()),
            )? {
                ModuleResolution::Retained(binding)
                    if binding.graph() == self.target.graph
                        && (matches!(bindings, ReferenceBindings::ModGrid(..))
                            || binding.kind().is_voice_module()) =>
                {
                    Ok(binding)
                }
                ModuleResolution::Retained(_) => Err(ReferenceIssue::OtherGraph),
                ModuleResolution::Omitted => Err(ReferenceIssue::OmittedOwner),
                ModuleResolution::Undeclared => Err(ReferenceIssue::UndeclaredOwner),
                ModuleResolution::InvalidAddress => Err(ReferenceIssue::InvalidAddress),
            },
        )
    }
    fn source(
        &self,
        source: SrcAddr,
        bindings: &ReferenceBindings<'_>,
        scripts: &BTreeMap<NodeId, &ScriptNodeTrace>,
        catalogue: &Catalogue,
    ) -> Result<Result<ModulationSource, ReferenceIssue>, GraphConversionError> {
        let (module_type, instance, name) = match source {
            SrcAddr::Module {
                module_type,
                instance,
                name,
            } => (module_type, instance, name),
            SrcAddr::Macro(value) => {
                let choice = synth_project_v2::choices::MacroSource::from_id(value.id())
                    .ok_or(GraphConversionError::SourceTopology)?;
                return Ok(Ok(ModulationSource::Macro(choice)));
            }
        };
        let binding = match self.resolve(module_type, instance, bindings)? {
            Ok(binding) => binding,
            Err(ReferenceIssue::OmittedOwner)
                if module_type == ModuleType::KineticModulator
                    && matches!(name.as_str(), "vel" | "acc") =>
            {
                return Ok(Err(ReferenceIssue::UnsupportedKineticOutput));
            }
            Err(issue) => return Ok(Err(issue)),
        };
        let module = catalogue
            .module(self.values.source().version(), binding.kind())
            .ok_or(MatrixConversionError::Context)?;
        if module
            .ports()
            .any(|port| *port.direction() == PortDirection::Output && *port.name() == name)
        {
            return Ok(Ok(ModulationSource::Signal {
                node: binding.node(),
                port: PortKey::try_from(name.as_str().to_owned())?,
            }));
        }
        if binding.kind() == ModuleType::KineticModulator && matches!(name.as_str(), "vel" | "acc")
        {
            return Ok(Err(ReferenceIssue::UnsupportedKineticOutput));
        }
        Ok(Err(
            if module
                .parameters()
                .any(|parameter| parameter.type_id() == name.as_str())
                || scripts
                    .get(&binding.node())
                    .is_some_and(|script| script.active_parameter(name.as_str()).is_some())
            {
                ReferenceIssue::NormalizedParameterSource
            } else {
                ReferenceIssue::MissingMember
            },
        ))
    }
    fn destination(
        &self,
        destination: DestAddr,
        bindings: &ReferenceBindings<'_>,
        scripts: &BTreeMap<NodeId, &ScriptNodeTrace>,
        catalogue: &Catalogue,
    ) -> Result<Result<ModulationParameter, ReferenceIssue>, GraphConversionError> {
        let binding = match self.resolve(destination.module_type, destination.instance, bindings)? {
            Ok(binding) => binding,
            Err(issue) => return Ok(Err(issue)),
        };
        let member = destination.param.as_str();
        let parameter = if let Some(script) = scripts.get(&binding.node()) {
            let Some(ScriptParameterAddress::Script { parameter, .. }) =
                script.active_parameter(member)
            else {
                return Ok(Err(ReferenceIssue::MissingMember));
            };
            parameter.into()
        } else if binding.kind() == ModuleType::Oscillator && member == "pitch" {
            ParameterKey::try_from("pitch".to_owned())?.into()
        } else {
            let module = catalogue
                .module(self.values.source().version(), binding.kind())
                .ok_or(MatrixConversionError::Context)?;
            let Some(parameter) = module
                .parameters()
                .find(|parameter| parameter.type_id() == member)
            else {
                return Ok(Err(ReferenceIssue::MissingMember));
            };
            if matches!(
                parameter.template(),
                Param::Sampler(SamplerParam::SampleSelect(_))
                    | Param::ModMatrix(
                        ModMatrixParam::SlotSource(..) | ModMatrixParam::SlotDestination(..)
                    )
            ) {
                return Ok(Err(ReferenceIssue::NonScalarDestination));
            }
            native_key(binding.node(), binding.kind(), *parameter.template())?.into()
        };
        Ok(Ok(ModulationParameter {
            node: binding.node(),
            parameter,
        }))
    }
}
