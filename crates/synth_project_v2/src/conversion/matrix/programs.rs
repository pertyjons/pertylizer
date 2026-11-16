//! Per-role Control program preparation; root Matrix parameters are not knobs.
use super::{MatrixObjectDisposition, PreparedMatrixValues};
use crate::conversion::project::{ProjectRecordKind, graph_field_anchor, graph_record_fields};
use crate::{
    conversion::{
        scripts::{
            PreparedScriptValues, ScriptCensus, ScriptCensusDiagnostic, ScriptCensusError,
            ScriptCensusIssue, ScriptSourceProfile, ScriptValueError,
        },
        source::{JsonPointer, SourceDocument},
    },
    mod_matrix::ModMatrixPosition,
};
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};

#[derive(Debug, thiserror::Error)]
pub enum MatrixProgramError {
    #[error("Matrix program owner no longer matches its captured source")]
    SourceContext,
    #[error(transparent)]
    Census(#[from] ScriptCensusError),
    #[error(transparent)]
    Values(#[from] ScriptValueError),
}
#[derive(Debug)]
#[must_use]
pub struct PreparedMatrixPrograms {
    source: Arc<SourceDocument>,
    module: JsonPointer,
    object: MatrixObjectDisposition,
    programs: BTreeMap<ModMatrixPosition, PreparedScriptValues>,
    diagnostics: Vec<ScriptCensusDiagnostic>,
}
impl PreparedMatrixValues {
    /// Successful/failed alias selection is independent for each of the sixteen
    /// fixed roles. No native child node or ScriptStateId is allocated here.
    pub fn prepare_programs(&self) -> Result<PreparedMatrixPrograms, MatrixProgramError> {
        if self.is_mod_grid() {
            return Ok(PreparedMatrixPrograms {
                source: self.source().clone(),
                module: self.module().clone(),
                object: MatrixObjectDisposition::Missing,
                programs: BTreeMap::new(),
                diagnostics: Vec::new(),
            });
        }
        let raw = self
            .source()
            .value(self.module())
            .ok_or(MatrixProgramError::SourceContext)?;
        let fields = graph_record_fields(raw, ProjectRecordKind::Module)
            .ok_or(MatrixProgramError::SourceContext)?;
        let path = graph_field_anchor(
            self.source(),
            self.module(),
            ProjectRecordKind::Module,
            "scripts",
        );
        let mut diagnostics = Vec::new();
        let mut programs = BTreeMap::new();
        let object = match fields.get("scripts") {
            None => MatrixObjectDisposition::Missing,
            Some(raw) => match serde_json::from_str::<BTreeMap<String, &RawValue>>(raw.get()) {
                Err(_) => {
                    diagnostics.push(ScriptCensusDiagnostic {
                        path,
                        issue: ScriptCensusIssue::InvalidScripts,
                    });
                    MatrixObjectDisposition::Invalid
                }
                Ok(entries) => {
                    let mut positions = BTreeSet::new();
                    for key in entries.keys() {
                        let position = key
                            .parse::<u8>()
                            .ok()
                            .and_then(|number| number.checked_sub(1))
                            .and_then(|position| ModMatrixPosition::try_from(position).ok());
                        if let Some(position) = position {
                            positions.insert(position);
                        } else {
                            diagnostics.push(ScriptCensusDiagnostic {
                                path: path.member(key),
                                issue: ScriptCensusIssue::InvalidSlot,
                            });
                        }
                    }
                    for position in positions {
                        let census = ScriptCensus::capture(
                            self.source().clone(),
                            self.module().clone(),
                            ScriptSourceProfile::MatrixSlot(position),
                        )?;
                        if census.selected_source_path().is_some() {
                            programs.insert(position, census.prepare_values()?);
                        } else {
                            diagnostics.extend(census.diagnostics().iter().cloned());
                        }
                    }
                    MatrixObjectDisposition::Present
                }
            },
        };
        Ok(PreparedMatrixPrograms {
            source: self.source().clone(),
            module: self.module().clone(),
            object,
            programs,
            diagnostics,
        })
    }
}
impl PreparedMatrixPrograms {
    pub(crate) fn into_parts(
        self,
    ) -> (
        BTreeMap<ModMatrixPosition, PreparedScriptValues>,
        Vec<ScriptCensusDiagnostic>,
        MatrixObjectDisposition,
    ) {
        (self.programs, self.diagnostics, self.object)
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn module(&self) -> &JsonPointer {
        &self.module
    }
    pub const fn object_disposition(&self) -> MatrixObjectDisposition {
        self.object
    }
    pub fn programs(&self) -> &BTreeMap<ModMatrixPosition, PreparedScriptValues> {
        &self.programs
    }
    pub fn diagnostics(&self) -> &[ScriptCensusDiagnostic] {
        &self.diagnostics
    }
}
