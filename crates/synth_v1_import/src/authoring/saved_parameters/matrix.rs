//! Captured ModMatrix value/reference conversion, separate from scalar modules.
use super::*;
use crate::authoring::{
    copy::legacy_modules::{LegacyModuleAddress, LegacyModuleIdentityPlan},
    saved_modules::SavedNativeModuleContext,
};
use std::sync::Arc;
use synth_core::{DestAddr, PortDirection, SrcAddr, params::ModMatrixParam};
use synth_project_v2::{
    mod_matrix::{
        ModMatrixDefinition, ModMatrixPosition, ModMatrixSlot, ModulationParameter,
        ModulationSource,
    },
    values::{BipolarAmount, ParameterKey, PortKey},
};

#[derive(Debug)]
#[must_use]
pub(crate) struct MatrixBindings(BTreeMap<LegacyModuleAddress, (NodeId, ModuleDescriptor)>);
impl MatrixBindings {
    pub(crate) fn from_module_addresses(
        entries: impl IntoIterator<Item = (LegacyModuleAddress, NodeId, ModuleDescriptor)>,
    ) -> Result<Arc<Self>> {
        let mut bindings = BTreeMap::new();
        for (address, node, descriptor) in entries {
            if bindings.insert(address, (node, descriptor)).is_some() {
                return Err(input(
                    node,
                    "matrix bindings",
                    "duplicate captured module address",
                ));
            }
        }
        Ok(Arc::new(Self(bindings)))
    }
    pub(crate) fn capture(
        plan: &LegacyModuleIdentityPlan,
        contexts: &[SavedNativeModuleContext],
    ) -> Result<Arc<Self>> {
        let contexts: BTreeMap<_, _> = contexts
            .iter()
            .map(|context| (context.node, context))
            .collect();
        let mut entries = BTreeMap::new();
        for binding in plan.bindings() {
            let context = contexts.get(&binding.node()).ok_or_else(|| {
                input(binding.node(), "matrix bindings", "missing checked context")
            })?;
            entries.insert(
                binding.address(),
                (binding.node(), context.descriptor.clone()),
            );
        }
        Ok(Arc::new(Self(entries)))
    }
    fn resolve(
        &self,
        owner: NodeId,
        field: &str,
        kind: ModuleType,
        instance: u16,
    ) -> Result<&(NodeId, ModuleDescriptor)> {
        let address: LegacyModuleAddress = format!("{}-{instance}", kind.prefix())
            .parse()
            .map_err(|_| input(owner, field, "invalid legacy endpoint address"))?;
        self.0.get(&address).ok_or_else(|| {
            input(
                owner,
                field,
                "endpoint is absent from the captured source graph",
            )
        })
    }
}
fn key<P: From<ParameterKey>>(owner: NodeId, field: &str, text: &str) -> Result<P> {
    ParameterKey::try_from(text.to_owned())
        .map(P::from)
        .map_err(|_| input(owner, field, "invalid native parameter key"))
}
fn source(
    owner: NodeId,
    field: &str,
    value: Option<SrcAddr>,
    bindings: &MatrixBindings,
) -> Result<Option<ModulationSource>> {
    value.map(|value|match value {
        SrcAddr::Macro(value) => {
            let choice = synth_project_v2::choices::MacroSource::from_id(value.id())
                .ok_or_else(|| input(owner, field, "unrecognized modulation macro"))?;
            Ok(ModulationSource::Macro(choice))
        }
        SrcAddr::Module{module_type,instance,name}=>{
            let (node,descriptor)=bindings.resolve(owner,field,module_type,instance)?;
            if !descriptor.ports.iter().any(|port|port.name==name && port.direction==PortDirection::Output) {
                return Err(input(owner,field,"parameter-read or unknown source port requires a qualified normalization and layer law"));
            }
            Ok(ModulationSource::Signal{node:*node,port:PortKey::try_from(name.as_str().to_owned()).map_err(|_|input(owner,field,"invalid source port"))?})
        }
    }).transpose()
}
fn destination(
    owner: NodeId,
    field: &str,
    value: Option<DestAddr>,
    bindings: &MatrixBindings,
) -> Result<Option<ModulationParameter>> {
    value
        .map(|value| {
            let (node, descriptor) =
                bindings.resolve(owner, field, value.module_type, value.instance)?;
            // V1 also declares a pitch-only modulation role, distinct from an
            // editable parameter. Its separately qualified scale is not guessed
            // from a descriptor alias or accepted for any other module kind.
            let pitch_role =
                value.module_type == ModuleType::Oscillator && value.param.as_str() == "pitch";
            if !pitch_role
                && !descriptor
                    .parameters
                    .iter()
                    .any(|parameter| parameter.type_id == value.param.as_str())
            {
                return Err(input(
                    owner,
                    field,
                    "destination member is not a captured parameter or qualified pitch role",
                ));
            }
            Ok(ModulationParameter {
                node: *node,
                parameter: key(owner, field, value.param.as_str())?,
            })
        })
        .transpose()
}
fn role(owner: NodeId, parameter: Param) -> Result<String> {
    let Param::ModMatrix(parameter) = parameter else {
        return Err(input(owner, "snapshot", "foreign matrix parameter"));
    };
    Ok(match parameter {
        ModMatrixParam::GridSize(_) => "grid_size".to_owned(),
        ModMatrixParam::SlotSource(slot, _)
        | ModMatrixParam::SlotDestination(slot, _)
        | ModMatrixParam::SlotAmount(slot, _)
        | ModMatrixParam::SlotEnabled(slot, _) => {
            let position = ModMatrixPosition::try_from(slot).map_err(|_| {
                input(
                    owner,
                    "snapshot",
                    "matrix slot is outside sixteen predefined roles",
                )
            })?;
            let suffix = match parameter {
                ModMatrixParam::SlotSource(..) => "source",
                ModMatrixParam::SlotDestination(..) => "dest",
                ModMatrixParam::SlotAmount(..) => "amount",
                ModMatrixParam::SlotEnabled(..) => "enabled",
                ModMatrixParam::GridSize(_) => {
                    return Err(input(owner, "snapshot", "unexpected grid role"));
                }
            };
            format!("slot_{}_{suffix}", position.as_u8() + 1)
        }
    })
}
fn path(owner: NodeId, parameter: Param) -> Result<String> {
    let field = role(owner, parameter)?;
    if field == "grid_size" {
        return Ok("/grid_size".to_owned());
    }
    let Param::ModMatrix(parameter) = parameter else {
        return Err(input(owner, "snapshot", "foreign matrix parameter"));
    };
    let (slot, suffix) = match parameter {
        ModMatrixParam::SlotSource(slot, _) => (slot, "source"),
        ModMatrixParam::SlotDestination(slot, _) => (slot, "destination"),
        ModMatrixParam::SlotAmount(slot, _) => (slot, "amount"),
        ModMatrixParam::SlotEnabled(slot, _) => (slot, "enabled"),
        ModMatrixParam::GridSize(_) => {
            return Err(input(owner, "snapshot", "unexpected grid role"));
        }
    };
    Ok(format!("/slots/{slot}/{suffix}"))
}
fn snapshot(
    owner: NodeId,
    parameters: &[Param],
    bindings: &MatrixBindings,
) -> Result<NodeDefinition> {
    let mut roles = BTreeMap::new();
    for parameter in parameters {
        let field = role(owner, *parameter)?;
        if roles.insert(field.clone(), *parameter).is_some() {
            return Err(input(owner, &field, "duplicate matrix snapshot role"));
        }
    }
    if roles.len() != 65 {
        return Err(input(
            owner,
            "snapshot",
            "matrix snapshot must contain all sixty-five roles",
        ));
    }
    let Some(Param::ModMatrix(ModMatrixParam::GridSize(grid))) = roles.get("grid_size") else {
        return Err(input(owner, "grid_size", "missing matrix grid role"));
    };
    let mut slots = Vec::with_capacity(16);
    for slot in 0_u8..16 {
        let field = |suffix: &str| format!("slot_{}_{suffix}", slot + 1);
        let Some(Param::ModMatrix(ModMatrixParam::SlotSource(_, s))) = roles.get(&field("source"))
        else {
            return Err(input(owner, &field("source"), "missing matrix source role"));
        };
        let Some(Param::ModMatrix(ModMatrixParam::SlotDestination(_, d))) =
            roles.get(&field("dest"))
        else {
            return Err(input(
                owner,
                &field("dest"),
                "missing matrix destination role",
            ));
        };
        let Some(Param::ModMatrix(ModMatrixParam::SlotAmount(_, amount))) =
            roles.get(&field("amount"))
        else {
            return Err(input(owner, &field("amount"), "missing matrix amount role"));
        };
        let Some(Param::ModMatrix(ModMatrixParam::SlotEnabled(_, enabled))) =
            roles.get(&field("enabled"))
        else {
            return Err(input(
                owner,
                &field("enabled"),
                "missing matrix enabled role",
            ));
        };
        slots.push(ModMatrixSlot {
            position: ModMatrixPosition::try_from(slot)
                .map_err(|_| input(owner, "snapshot", "invalid slot role"))?,
            source: source(owner, &field("source"), *s, bindings)?,
            destination: destination(owner, &field("dest"), *d, bindings)?,
            amount: BipolarAmount::try_from(amount.as_f32()).map_err(|_| {
                input(
                    owner,
                    &field("amount"),
                    "matrix amount outside bipolar domain",
                )
            })?,
            enabled: *enabled,
            script: None,
        });
    }
    let native_grid = synth_project_v2::choices::ModMatrixGridSize::from_index(grid.index());
    Ok(NodeDefinition::ModMatrix(Box::new(
        ModMatrixDefinition::new(native_grid, slots)
            .map_err(|_| input(owner, "snapshot", "invalid matrix role coverage"))?,
    )))
}
fn decode(
    owner: NodeId,
    field: &str,
    declaration: &ParameterDescriptor,
    raw: &RawValue,
) -> Result<Param> {
    let Param::ModMatrix(parameter) = declaration.id else {
        return Err(input(owner, field, "foreign matrix descriptor parameter"));
    };
    match parameter {
        ModMatrixParam::SlotSource(slot, _) => {
            let text: String = serde_json::from_str(raw.get())
                .map_err(|source| SavedParameterError::Json { owner, source })?;
            let value = if text == "none" {
                None
            } else {
                Some(
                    SrcAddr::parse(&text)
                        .ok_or_else(|| input(owner, field, "unrecognized matrix source address"))?,
                )
            };
            Ok(Param::ModMatrix(ModMatrixParam::SlotSource(slot, value)))
        }
        ModMatrixParam::SlotDestination(slot, _) => {
            let text: String = serde_json::from_str(raw.get())
                .map_err(|source| SavedParameterError::Json { owner, source })?;
            let value = if text == "none" {
                None
            } else {
                Some(DestAddr::parse(&text).ok_or_else(|| {
                    input(owner, field, "unrecognized matrix destination address")
                })?)
            };
            Ok(Param::ModMatrix(ModMatrixParam::SlotDestination(
                slot, value,
            )))
        }
        ModMatrixParam::SlotAmount(slot, _) => {
            let _validated: BipolarAmount = serde_json::from_str(raw.get())
                .map_err(|_| input(owner, field, "saved matrix amount outside bipolar domain"))?;
            let amount = BipolarAmount::try_from(numeric(owner, field, raw)?)
                .map_err(|_| input(owner, field, "saved matrix amount outside bipolar domain"))?;
            Ok(Param::ModMatrix(ModMatrixParam::SlotAmount(
                slot,
                synth_core::BipolarValue::new(amount.as_bipolar().as_f32()),
            )))
        }
        ModMatrixParam::SlotEnabled(slot, _) => {
            let enabled = match raw.get() {
                "true" => true,
                "false" => false,
                _ => numeric(owner, field, raw)? > 0.5,
            };
            Ok(Param::ModMatrix(ModMatrixParam::SlotEnabled(slot, enabled)))
        }
        ModMatrixParam::GridSize(_) => {
            let choices = declaration
                .choices
                .as_ref()
                .ok_or_else(|| input(owner, field, "missing matrix grid choices"))?;
            let ordinal = if raw.get().starts_with('"') {
                let text: String = serde_json::from_str(raw.get())
                    .map_err(|source| SavedParameterError::Json { owner, source })?;
                choices
                    .iter()
                    .position(|choice| choice.id == text)
                    .ok_or_else(|| input(owner, field, "unknown matrix grid choice"))?
            } else {
                let number = numeric(owner, field, raw)?;
                if number < 0.0 || !integral_token(raw.get()) {
                    return Err(input(
                        owner,
                        field,
                        "matrix grid index must be nonnegative and integral",
                    ));
                }
                if number == 0.0 {
                    0
                } else {
                    format!("{number:.0}")
                        .parse::<usize>()
                        .map_err(|_| input(owner, field, "unrepresentable matrix grid index"))?
                }
            };
            if ordinal >= choices.len() {
                return Err(input(
                    owner,
                    field,
                    "matrix grid index outside declared choices",
                ));
            }
            let ordinal = u16::try_from(ordinal)
                .map_err(|_| input(owner, field, "unrepresentable matrix grid choice"))?;
            Ok(declaration.id.with_f32(f32::from(ordinal)))
        }
    }
}
#[derive(Debug)]
#[must_use]
pub(crate) struct SavedMatrixDraft {
    owner: NodeId,
    bindings: Arc<MatrixBindings>,
    definition: NodeDefinition,
    resolutions: Vec<SavedParameterResolution>,
    defaulted: Vec<String>,
}
impl SavedMatrixDraft {
    pub(crate) const fn definition(&self) -> &NodeDefinition {
        &self.definition
    }
    pub(crate) fn resolutions(&self) -> &[SavedParameterResolution] {
        &self.resolutions
    }
    pub(crate) fn defaulted_fields(&self) -> &[String] {
        &self.defaulted
    }
    pub(crate) fn admit(self, effective: &[Param]) -> Result<Self> {
        let effective = snapshot(self.owner, effective, &self.bindings)?;
        let authored =
            serde_json::to_value(&self.definition).map_err(|source| SavedParameterError::Json {
                owner: self.owner,
                source,
            })?;
        let effective =
            serde_json::to_value(effective).map_err(|source| SavedParameterError::Json {
                owner: self.owner,
                source,
            })?;
        let mut differences = Vec::new();
        differences_at(self.owner, "", &authored, &effective, &mut differences)?;
        if !differences.is_empty() {
            return Err(SavedParameterError::Fidelity {
                owner: self.owner,
                differences,
            });
        }
        Ok(self)
    }
    pub(crate) fn into_definition(self) -> NodeDefinition {
        self.definition
    }
}
pub(crate) fn prepare(
    owner: NodeId,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
    bindings: Arc<MatrixBindings>,
) -> Result<SavedMatrixDraft> {
    prepare_with_context(
        owner,
        constructor,
        descriptor,
        saved,
        bindings,
        ParameterContext::Patch,
    )
}
pub(crate) fn prepare_mod_grid(
    owner: NodeId,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
    bindings: Arc<MatrixBindings>,
) -> Result<SavedMatrixDraft> {
    prepare_with_context(
        owner,
        constructor,
        descriptor,
        saved,
        bindings,
        ParameterContext::ModGrid,
    )
}
fn prepare_with_context(
    owner: NodeId,
    constructor: &[Param],
    descriptor: &ModuleDescriptor,
    saved: &SavedNativeParameters,
    bindings: Arc<MatrixBindings>,
    context: ParameterContext,
) -> Result<SavedMatrixDraft> {
    let _checked_constructor = snapshot(owner, constructor, &bindings)?;
    let mut parameters = constructor
        .iter()
        .map(|parameter| Ok((role(owner, *parameter)?, *parameter)))
        .collect::<Result<BTreeMap<_, _>>>()?;
    let mut defaulted = constructor
        .iter()
        .map(|parameter| path(owner, *parameter))
        .collect::<Result<BTreeSet<_>>>()?;
    let mut seen = BTreeSet::new();
    let mut resolutions = Vec::new();
    for (field, raw) in &saved.entries {
        let declaration = if matches!(context, ParameterContext::ModGrid) {
            descriptor
                .parameters
                .iter()
                .find(|parameter| parameter.type_id == *field)
        } else {
            descriptor.find_parameter(field)
        }
        .ok_or_else(|| input(owner, field, "unknown matrix parameter key"))?;
        let replacement = if matches!(context, ParameterContext::ModGrid) {
            if !matches!(declaration.id, Param::ModMatrix(_)) {
                return Err(input(owner, field, "foreign matrix descriptor parameter"));
            }
            declaration.id.with_f32(context.numeric(owner, field, raw)?)
        } else {
            decode(owner, field, declaration, raw)?
        };
        let target = role(owner, replacement)?;
        if !seen.insert(target.clone()) {
            return Err(input(
                owner,
                field,
                "ambiguous aliases update the same matrix role",
            ));
        }
        let canonical_path = path(owner, replacement)?;
        defaulted.remove(&canonical_path);
        if parameters.insert(target.clone(), replacement).is_none() {
            return Err(input(
                owner,
                field,
                "descriptor role absent from complete constructor",
            ));
        }
        resolutions.push(SavedParameterResolution {
            key: field.clone(),
            raw: raw.get().to_owned(),
            paths: vec![canonical_path],
            shadowed_paths: Vec::new(),
            encoding: match replacement {
                Param::ModMatrix(
                    ModMatrixParam::SlotSource(..) | ModMatrixParam::SlotDestination(..),
                ) => {
                    if matches!(context, ParameterContext::ModGrid) {
                        SavedValueEncoding::LegacyNumericChoice
                    } else {
                        SavedValueEncoding::Choice
                    }
                }
                Param::ModMatrix(ModMatrixParam::GridSize(_)) => {
                    if raw.get().starts_with('"') {
                        SavedValueEncoding::Choice
                    } else {
                        SavedValueEncoding::LegacyNumericChoice
                    }
                }
                Param::ModMatrix(ModMatrixParam::SlotEnabled(..)) => {
                    if matches!(raw.get(), "true" | "false") {
                        SavedValueEncoding::Boolean
                    } else {
                        SavedValueEncoding::LegacyNumericBoolean
                    }
                }
                _ => SavedValueEncoding::Numeric,
            },
        });
    }
    let definition = snapshot(
        owner,
        &parameters.into_values().collect::<Vec<_>>(),
        &bindings,
    )?;
    Ok(SavedMatrixDraft {
        owner,
        bindings,
        definition,
        resolutions,
        defaulted: defaulted.into_iter().collect(),
    })
}

#[cfg(test)]
#[path = "../../../tests/support/owned_patch_matrix_contract.rs"]
mod tests;
