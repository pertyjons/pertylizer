//! Root Matrix reference interpretation before native graph/slot projection.
//! Raw instance positions include duplicates and later-omitted owners. They are
//! source ordinals, never native node identities or publication authority.
pub(crate) mod nodes;
mod programs;
#[cfg(test)]
mod role_tests;
mod values;
use super::{
    catalogue::Parameter,
    graph_parts::{GraphConversionError, bounded_rows},
    parameters::{InterpretationError, InterpretedParameter},
    source::{JsonPointer, SourceDocument},
};
use crate::authoring::{
    copy::legacy_modules::{LegacyModuleAddress, LegacyModuleInstance},
    saved_modules::SavedModuleCount,
};
use crate::conversion::project::{ProjectRecordKind, graph_field_path, graph_record_fields};
pub use nodes::MatrixConversionError;
pub use programs::{MatrixProgramError, PreparedMatrixPrograms};
use serde_json::value::RawValue;
use std::{collections::BTreeMap, sync::Arc};
use synth_core::{
    DestAddr, ModDestination, ModSource, ModuleType, SrcAddr,
    params::{ModMatrixParam, Param},
};
pub use values::{
    MatrixObjectDisposition, MatrixValueDisposition, MatrixValueError, MatrixValueEvent,
    PreparedMatrixValues,
};

/// Replay a bounded hosted ModModule's exact-ID numeric parameters. This value
/// stage neither binds native endpoints nor admits Root Patch Script programs.
pub fn prepare_mod_grid_matrix_values(
    source: Arc<SourceDocument>,
    module_path: JsonPointer,
    module: super::catalogue::Module<'_>,
    limits: super::parameter_object::ModGridParameterLimits,
) -> Result<PreparedMatrixValues, MatrixValueError> {
    PreparedMatrixValues::prepare_mod_grid(source, module_path, module, limits)
}

#[derive(Debug, thiserror::Error)]
pub enum MatrixReferenceError {
    #[error("Matrix reference census requires an existing source module array")]
    Location,
    #[error("Matrix reference census exceeds its trusted module limit")]
    Limit,
    #[error("Matrix reference parameter or source version does not match")]
    Parameter,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    Interpretation(#[from] InterpretationError),
}
/// Exact source-scoped prepass used by the V1 Patch string upgrade. A declaration
/// contributes by its parsed id prefix, independently of its claimed node type.
#[derive(Debug)]
#[must_use]
pub struct MatrixReferenceCensus {
    source: Arc<SourceDocument>,
    scope: JsonPointer,
    instances: BTreeMap<ModuleType, Vec<LegacyModuleInstance>>,
}
impl MatrixReferenceCensus {
    pub fn prepare_values(
        &self,
        module_path: JsonPointer,
        module: super::catalogue::Module<'_>,
    ) -> Result<PreparedMatrixValues, MatrixValueError> {
        PreparedMatrixValues::prepare(self, module_path, module)
    }
    pub fn capture(
        source: Arc<SourceDocument>,
        scope: JsonPointer,
        limit: SavedModuleCount,
    ) -> Result<Self, MatrixReferenceError> {
        let raw = source
            .value(&graph_field_path(
                &source,
                &scope,
                ProjectRecordKind::Patch,
                "modules",
            ))
            .ok_or(MatrixReferenceError::Location)?;
        let rows = bounded_rows(raw, limit.get()).map_err(|error| match error {
            GraphConversionError::Limit => MatrixReferenceError::Limit,
            GraphConversionError::Json(error) => MatrixReferenceError::Json(error),
            _ => MatrixReferenceError::Location,
        })?;
        let mut instances = BTreeMap::<_, Vec<_>>::new();
        for row in rows {
            let Some(fields) = graph_record_fields(row.get(), ProjectRecordKind::Module) else {
                continue;
            };
            let Some(id) = fields
                .get("id")
                .and_then(|id| serde_json::from_str::<String>(id.get()).ok())
            else {
                continue;
            };
            if let Ok(address) = id.parse::<LegacyModuleAddress>() {
                instances
                    .entry(address.kind())
                    .or_default()
                    .push(address.instance());
            }
        }
        for list in instances.values_mut() {
            list.sort_unstable();
        }
        Ok(Self {
            source,
            scope,
            instances,
        })
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn scope(&self) -> &JsonPointer {
        &self.scope
    }
    pub fn instances(&self, kind: ModuleType) -> &[LegacyModuleInstance] {
        self.instances.get(&kind).map_or(&[], Vec::as_slice)
    }
    /// Interpret one recognized source/destination descriptor. Root key suffixes
    /// control string upgrading; descriptor aliases do not invent that suffix.
    /// Other JSON shapes retain the common numeric/bool/foreign-identity stages.
    /// Parent walkers supply a bounded source leaf; this value-stage API does
    /// not establish report destinations or native membership.
    pub fn interpret(
        &self,
        parameter: Parameter<'_>,
        key: &str,
        raw: &str,
    ) -> Result<MatrixReferenceValue, MatrixReferenceError> {
        if parameter.provenance().kind() != ModuleType::ModMatrix
            || parameter.provenance().version() != self.source.version()
            || !matches!(
                parameter.template(),
                Param::ModMatrix(
                    ModMatrixParam::SlotSource(..) | ModMatrixParam::SlotDestination(..)
                )
            )
        {
            return Err(MatrixReferenceError::Parameter);
        }
        let value: &RawValue = serde_json::from_str(raw)?;
        if !value.get().starts_with('"') {
            return Ok(MatrixReferenceValue {
                original: raw.to_owned(),
                upgraded: None,
                input: ReferenceInput::Common(InterpretedParameter::decode(parameter, raw)?),
            });
        }
        let text: String = serde_json::from_str(value.get())?;
        let upgraded = if key.ends_with("_source") {
            self.upgrade_source(&text)
        } else if key.ends_with("_dest") {
            self.upgrade_destination(&text)
        } else {
            None
        };
        let selected = upgraded.as_deref().unwrap_or(&text);
        let requested = match parameter.template() {
            Param::ModMatrix(ModMatrixParam::SlotSource(slot, _)) => {
                Param::ModMatrix(ModMatrixParam::SlotSource(*slot, SrcAddr::parse(selected)))
            }
            Param::ModMatrix(ModMatrixParam::SlotDestination(slot, _)) => Param::ModMatrix(
                ModMatrixParam::SlotDestination(*slot, DestAddr::parse(selected)),
            ),
            _ => return Err(MatrixReferenceError::Parameter),
        };
        Ok(MatrixReferenceValue {
            original: raw.to_owned(),
            upgraded,
            input: ReferenceInput::Address(requested),
        })
    }
    fn upgrade_source(&self, text: &str) -> Option<String> {
        if text.contains('-') {
            return None;
        }
        let legacy = ModSource::ALL
            .iter()
            .copied()
            .find(|source| source.id() == text)?;
        let (kind, position) = legacy.module_type_and_position()?;
        let instance = self.instances(kind).get(position)?.as_u16();
        match SrcAddr::from_mod_source(legacy)? {
            SrcAddr::Module { name, .. } => {
                Some(SrcAddr::module(kind, instance, name.as_str()).to_address_string())
            }
            SrcAddr::Macro(_) => None,
        }
    }
    fn upgrade_destination(&self, text: &str) -> Option<String> {
        if text.contains('-') {
            return None;
        }
        let legacy = ModDestination::ALL
            .iter()
            .copied()
            .find(|destination| destination.id() == text)?;
        let (kind, position, member) = legacy.module_target_position()?;
        let instance = self.instances(kind).get(position)?.as_u16();
        Some(DestAddr::new(kind, instance, member).to_address_string())
    }
}
#[derive(Debug)]
enum ReferenceInput {
    Common(InterpretedParameter),
    Address(Param),
}
/// A typed source request, including exact foreign sample identities. It does
/// not resolve native membership, graph scope, scalar projection or slot lifetime.
#[derive(Debug)]
#[must_use]
pub struct MatrixReferenceValue {
    original: String,
    upgraded: Option<String>,
    input: ReferenceInput,
}
impl MatrixReferenceValue {
    pub fn original(&self) -> &str {
        &self.original
    }
    pub fn upgraded_address(&self) -> Option<&str> {
        self.upgraded.as_deref()
    }
    pub fn requested(&self) -> &Param {
        match &self.input {
            ReferenceInput::Common(input) => input.requested(),
            ReferenceInput::Address(parameter) => parameter,
        }
    }
    pub fn common_interpretation(&self) -> Option<&InterpretedParameter> {
        match &self.input {
            ReferenceInput::Common(input) => Some(input),
            ReferenceInput::Address(_) => None,
        }
    }
}
