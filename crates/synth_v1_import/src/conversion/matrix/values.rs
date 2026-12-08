//! Complete sixty-five-role root parameter replay, before native references.
use super::{MatrixReferenceCensus, MatrixReferenceError, MatrixReferenceValue};
use crate::conversion::project::{ProjectRecordKind, graph_field_path, graph_record_fields};
use crate::{
    authoring::saved_parameters::LegacyParameterLookup,
    conversion::{
        catalogue::{Module, ModuleProvenance},
        parameters::{InterpretedParameter, ModuleValues, ParameterDisposition, ParameterError},
        source::{JsonPointer, SourceDocument},
    },
};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, sync::Arc};
use synth_core::{
    ModuleParam, ModuleType,
    params::{ModMatrixParam, Param},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixObjectDisposition {
    Missing,
    Invalid,
    Present,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatrixValueDisposition {
    Applied,
    DeclaredDefault,
    ForeignSampleIdentity,
    UnknownField,
}
#[derive(Debug)]
pub struct MatrixValueEvent {
    path: JsonPointer,
    disposition: MatrixValueDisposition,
    requested: Option<Param>,
    effective: Option<Param>,
    common: Option<InterpretedParameter>,
    reference: Option<MatrixReferenceValue>,
    failure: Option<MatrixReferenceError>,
    shadowed: bool,
}
impl MatrixValueEvent {
    pub fn path(&self) -> &JsonPointer {
        &self.path
    }
    pub const fn disposition(&self) -> MatrixValueDisposition {
        self.disposition
    }
    pub fn requested(&self) -> Option<&Param> {
        self.requested.as_ref()
    }
    /// Stored source role, including exact structured addresses; not a native
    /// parameter projection or a claim about the source's scalar UI getter.
    pub fn effective(&self) -> Option<&Param> {
        self.effective.as_ref()
    }
    pub fn common_interpretation(&self) -> Option<&InterpretedParameter> {
        self.common.as_ref().or_else(|| {
            self.reference
                .as_ref()
                .and_then(MatrixReferenceValue::common_interpretation)
        })
    }
    pub fn reference_interpretation(&self) -> Option<&MatrixReferenceValue> {
        self.reference.as_ref()
    }
    pub fn failure(&self) -> Option<&MatrixReferenceError> {
        self.failure.as_ref()
    }
    pub const fn shadowed(&self) -> bool {
        self.shadowed
    }
}
#[derive(Debug, thiserror::Error)]
pub enum MatrixValueError {
    #[error("Matrix parameter owner is outside its source census or has the wrong kind/version")]
    SourceContext,
    #[error("Matrix frozen constructor has incomplete or duplicate parameter roles")]
    Constructor,
    #[error(transparent)]
    Reference(#[from] MatrixReferenceError),
    #[error(transparent)]
    Parameter(#[from] ParameterError),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    ModGrid(#[from] crate::conversion::parameter_object::ParameterObjectError),
}
/// Immutable source state and dispositions. No native IDs, slot projection,
/// global allocation, report destination or publication authority is supplied.
#[derive(Debug)]
#[must_use]
pub struct PreparedMatrixValues {
    mod_grid: bool,
    source: Arc<SourceDocument>,
    module: JsonPointer,
    provenance: ModuleProvenance,
    object: MatrixObjectDisposition,
    empty_parameters: Option<JsonPointer>,
    values: Vec<Param>,
    events: Vec<MatrixValueEvent>,
}
impl PreparedMatrixValues {
    pub(super) fn prepare(
        census: &MatrixReferenceCensus,
        module_path: JsonPointer,
        module: Module<'_>,
    ) -> Result<Self, MatrixValueError> {
        if module.kind() != ModuleType::ModMatrix
            || module.provenance().version() != census.source.version()
            || module_path.parent().as_ref()
                != Some(&graph_field_path(
                    &census.source,
                    &census.scope,
                    ProjectRecordKind::Patch,
                    "modules",
                ))
        {
            return Err(MatrixValueError::SourceContext);
        }
        let raw = census
            .source
            .value(&module_path)
            .ok_or(MatrixValueError::SourceContext)?;
        let fields = graph_record_fields(raw, ProjectRecordKind::Module)
            .ok_or(MatrixValueError::SourceContext)?;
        let kind = fields
            .get("type")
            .and_then(|raw| serde_json::from_str::<ModuleType>(raw.get()).ok());
        if kind != Some(ModuleType::ModMatrix) {
            return Err(MatrixValueError::SourceContext);
        }
        Self::prepare_parameters(census.source.clone(), module_path, module, Some(census))
    }
    pub(super) fn prepare_mod_grid(
        source: Arc<SourceDocument>,
        module_path: JsonPointer,
        module: Module<'_>,
        limits: crate::conversion::parameter_object::ModGridParameterLimits,
    ) -> Result<Self, MatrixValueError> {
        if module.kind() != ModuleType::ModMatrix
            || module.provenance().version() != source.version()
        {
            return Err(MatrixValueError::SourceContext);
        }
        let _checked_path = crate::conversion::parameter_object::checked_mod_grid_parameter_path(
            &source,
            module_path.clone(),
            module,
            limits,
        )?;
        Self::prepare_parameters(source, module_path, module, None)
    }
    fn prepare_parameters(
        source: Arc<SourceDocument>,
        module_path: JsonPointer,
        module: Module<'_>,
        census: Option<&MatrixReferenceCensus>,
    ) -> Result<Self, MatrixValueError> {
        let mod_grid = census.is_none();
        let record = if mod_grid {
            ProjectRecordKind::ModModule
        } else {
            ProjectRecordKind::Module
        };
        let fields = source
            .value(&module_path)
            .and_then(|raw| graph_record_fields(raw, record))
            .ok_or(MatrixValueError::SourceContext)?;
        if module.constructor().len() != 65
            || module
                .constructor()
                .iter()
                .any(|parameter| !valid_role(parameter))
            || module
                .constructor()
                .iter()
                .enumerate()
                .any(|(index, parameter)| {
                    module.constructor()[..index]
                        .iter()
                        .any(|earlier| earlier.same_kind(parameter))
                })
        {
            return Err(MatrixValueError::Constructor);
        }
        let mut state = ModuleValues::new(module);
        let path = graph_field_path(
            &source,
            &module_path,
            record,
            if mod_grid { "params" } else { "parameters" },
        );
        let mut events = Vec::new();
        let mut empty_parameters = None;
        let object = match fields.get(if mod_grid { "params" } else { "parameters" }) {
            None => MatrixObjectDisposition::Missing,
            Some(raw) => {
                match serde_json::from_str::<BTreeMap<String, &RawValue>>(raw.get()) {
                    Err(_) => MatrixObjectDisposition::Invalid,
                    Ok(parameters) => {
                        if parameters.is_empty() {
                            empty_parameters = Some(path.clone());
                        }
                        for (key, raw) in parameters {
                            let location = path.member(&key);
                            let Some(parameter) = module.parameter(
                                &key,
                                if mod_grid {
                                    LegacyParameterLookup::GlobalEffect
                                } else {
                                    LegacyParameterLookup::Patch
                                },
                            ) else {
                                events.push(MatrixValueEvent {
                                    path: location,
                                    disposition: MatrixValueDisposition::UnknownField,
                                    requested: None,
                                    effective: None,
                                    common: None,
                                    reference: None,
                                    failure: None,
                                    shadowed: false,
                                });
                                continue;
                            };
                            let reference_role = matches!(
                                parameter.template(),
                                Param::ModMatrix(
                                    ModMatrixParam::SlotSource(..)
                                        | ModMatrixParam::SlotDestination(..)
                                )
                            );
                            let (reference, common, requested, failure) = if let Some(census) =
                                census.filter(|_| reference_role)
                            {
                                match census.interpret(parameter,&key,raw.get()) {
                                Ok(input)=>{let requested=*input.requested();(Some(input),None,Some(requested),None)}
                                Err(error @ MatrixReferenceError::Interpretation(crate::conversion::parameters::InterpretationError::Choices))=>return Err(error.into()),
                                Err(error @ (MatrixReferenceError::Interpretation(_)|MatrixReferenceError::Json(_)))=>(None,None,None,Some(error)),
                                Err(error)=>return Err(error.into()),
                            }
                            } else {
                                let decoded = if mod_grid {
                                    InterpretedParameter::decode_mod_grid(parameter, raw.get())
                                } else {
                                    InterpretedParameter::decode(parameter, raw.get())
                                };
                                match decoded {
                                Ok(input)=>{let requested=*input.requested();(None,Some(input),Some(requested),None)}
                                Err(error @ crate::conversion::parameters::InterpretationError::Choices)=>return Err(MatrixReferenceError::Interpretation(error).into()),
                                Err(error)=>(None,None,None,Some(MatrixReferenceError::Interpretation(error))),
                            }
                            };
                            let request = match requested {
                                Some(request) => request,
                                None => *module
                                    .constructor()
                                    .iter()
                                    .find(|value| value.same_kind(parameter.template()))
                                    .ok_or(MatrixValueError::Constructor)?,
                            };
                            let applied = state.apply(request)?;
                            let effective = applied.effective().copied();
                            if let Some(effective) = effective {
                                for earlier in &mut events {
                                    if earlier
                                        .effective
                                        .is_some_and(|value| value.same_kind(&effective))
                                    {
                                        earlier.shadowed = true;
                                    }
                                }
                            }
                            events.push(MatrixValueEvent {
                                path: location,
                                disposition: if applied.disposition()
                                    == ParameterDisposition::IgnoredForeignSampleIdentity
                                {
                                    MatrixValueDisposition::ForeignSampleIdentity
                                } else if requested.is_none() {
                                    MatrixValueDisposition::DeclaredDefault
                                } else {
                                    MatrixValueDisposition::Applied
                                },
                                requested,
                                effective,
                                common,
                                reference,
                                failure,
                                shadowed: false,
                            });
                        }
                        MatrixObjectDisposition::Present
                    }
                }
            }
        };
        Ok(Self {
            mod_grid,
            source,
            module: module_path,
            provenance: module.provenance(),
            object,
            empty_parameters,
            values: state.values().to_vec(),
            events,
        })
    }
    pub(super) const fn is_mod_grid(&self) -> bool {
        self.mod_grid
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn module(&self) -> &JsonPointer {
        &self.module
    }
    pub fn provenance(&self) -> &ModuleProvenance {
        &self.provenance
    }
    pub(super) fn empty_parameters(&self) -> Option<&JsonPointer> {
        self.empty_parameters.as_ref()
    }
    pub const fn object_disposition(&self) -> MatrixObjectDisposition {
        self.object
    }
    pub fn values(&self) -> &[Param] {
        &self.values
    }
    pub fn events(&self) -> &[MatrixValueEvent] {
        &self.events
    }
}
fn valid_role(parameter: &Param) -> bool {
    match parameter {
        Param::ModMatrix(ModMatrixParam::GridSize(_)) => true,
        Param::ModMatrix(
            ModMatrixParam::SlotSource(slot, _)
            | ModMatrixParam::SlotDestination(slot, _)
            | ModMatrixParam::SlotAmount(slot, _)
            | ModMatrixParam::SlotEnabled(slot, _),
        ) => synth_project_v2::mod_matrix::ModMatrixPosition::try_from(*slot).is_ok(),
        _ => false,
    }
}
