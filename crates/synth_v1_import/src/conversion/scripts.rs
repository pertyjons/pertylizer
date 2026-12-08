//! Script source-profile census before graph-local reference binding.
//!
//! This stage retains authoring text and reserves logical knob identities. It
//! does not publish a native node or qualify execution. Saved values are prepared
//! separately against this complete reservation history before graph binding.
pub(crate) mod nodes;
mod selection;
mod values;
use super::source::{JsonPointer, SourceDocument};
use crate::conversion::project::{
    ProjectRecordKind, graph_field_anchor, graph_field_path, graph_record_fields,
};
pub use nodes::ScriptConversionError;
use serde_json::value::RawValue;
use std::{
    collections::{BTreeMap, BTreeSet},
    sync::Arc,
};
use synth_project_v2::{
    script_bindings::{ScriptBindingError, ScriptModuleInstance, ScriptModuleSelector},
    scripts::{ScriptDataError, ScriptDomain, ScriptParameterHistory, ScriptSourceText},
    values::ParameterKey,
};
pub use values::{
    PreparedScriptValues, ScriptValueDisposition, ScriptValueError, ScriptValueEvent,
};

type Fields<'a> = BTreeMap<String, &'a RawValue>;

/// Root AudioScript keeps its structural stereo interface even for invalid or
/// mono-output text. Matrix slots use the separate single-output Control grammar
/// and do not read their parent's parameter object as Script knobs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptSourceProfile {
    RootControl,
    RootAudio,
    MatrixSlot(synth_project_v2::mod_matrix::ModMatrixPosition),
}
impl ScriptSourceProfile {
    const fn domain(self) -> ScriptDomain {
        match self {
            Self::RootControl | Self::MatrixSlot(_) => ScriptDomain::Control,
            Self::RootAudio => ScriptDomain::AudioStereo,
        }
    }
    const fn slot_number(self) -> u8 {
        match self {
            Self::RootControl | Self::RootAudio => 1,
            Self::MatrixSlot(position) => position.as_u8() + 1,
        }
    }
    const fn is_root(self) -> bool {
        !matches!(self, Self::MatrixSlot(_))
    }
}

/// Source facts for the later checked report producer; these are not report
/// capabilities and do not establish any native destination.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptCensusIssue {
    MissingScripts,
    InvalidScripts,
    MissingActiveSource,
    InvalidActiveSource,
    IgnoredSlot,
    InvalidSlot,
    ShadowedSource,
    InvalidProgram,
    NonfiniteDefault,
    InvalidParameters,
    InvalidParameterName,
    InvalidSelector,
    ParseDiagnostic,
}
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScriptCensusDiagnostic {
    pub path: JsonPointer,
    pub issue: ScriptCensusIssue,
}

#[derive(Debug, thiserror::Error)]
pub enum ScriptCensusError {
    #[error("Script census requires an existing module object")]
    Location,
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error(transparent)]
    History(#[from] ScriptDataError),
    #[error("compiled Script declaration replay has no checked source reservation/value")]
    Replay,
}

/// Immutable, source-scoped input to the second graph pass. Logical parameter
/// IDs depend on the sorted name census, never on a compiler's register order.
#[derive(Debug)]
#[must_use]
pub struct ScriptCensus {
    source: Arc<SourceDocument>,
    module: JsonPointer,
    domain: ScriptDomain,
    profile: ScriptSourceProfile,
    text: ScriptSourceText,
    history: ScriptParameterHistory,
    empty_parameters: Option<JsonPointer>,
    selectors: Vec<ScriptModuleSelector>,
    diagnostics: Vec<ScriptCensusDiagnostic>,
    selection: selection::ScriptSelection,
}
impl ScriptCensus {
    pub fn prepare_values(self) -> Result<PreparedScriptValues, ScriptValueError> {
        PreparedScriptValues::prepare(self)
    }
    pub fn capture(
        source: Arc<SourceDocument>,
        module: JsonPointer,
        kind: ScriptSourceProfile,
    ) -> Result<Self, ScriptCensusError> {
        let raw = source.value(&module).ok_or(ScriptCensusError::Location)?;
        let fields = graph_record_fields(raw, ProjectRecordKind::Module)
            .ok_or(ScriptCensusError::Location)?;
        let mut diagnostics = Vec::new();
        let scripts_path =
            graph_field_anchor(&source, &module, ProjectRecordKind::Module, "scripts");
        let selection = selection::select_source(&fields, &scripts_path, kind, &mut diagnostics)?;
        let text = selection.text.clone();
        let mut issue = |path, issue| diagnostics.push(ScriptCensusDiagnostic { path, issue });
        // Parse recovery is useful even without a compilable program: retained
        // declarations still reserve names and unresolved selectors stay visible.
        let (program, parse_diagnostics) = synth_script::parser::parse(&text);
        let source_path = selection
            .path
            .clone()
            .unwrap_or_else(|| scripts_path.clone());
        let has_source = selection.path.is_some();
        if has_source && !parse_diagnostics.is_empty() {
            issue(source_path.clone(), ScriptCensusIssue::ParseDiagnostic);
        }
        let mut names = selection.names.clone();
        for parameter in program.params {
            match ParameterKey::try_from(parameter.name.name) {
                Ok(name) => {
                    names.insert(name);
                }
                Err(_) => issue(source_path.clone(), ScriptCensusIssue::InvalidParameterName),
            }
        }
        let mut empty_parameters = None;
        if let Some(raw) = fields.get("parameters").filter(|_| kind.is_root()) {
            let path = graph_field_path(&source, &module, ProjectRecordKind::Module, "parameters");
            match serde_json::from_str::<Fields<'_>>(raw.get()) {
                Err(_) => issue(path, ScriptCensusIssue::InvalidParameters),
                Ok(parameters) => {
                    if parameters.is_empty() {
                        empty_parameters = Some(path.clone());
                    }
                    for name in parameters.keys() {
                        match ParameterKey::try_from(name.clone()) {
                            Ok(name) => {
                                names.insert(name);
                            }
                            Err(_) => {
                                issue(path.member(name), ScriptCensusIssue::InvalidParameterName)
                            }
                        }
                    }
                }
            }
        }
        let mut selectors = BTreeSet::new();
        for binding in program.bindings {
            match selector(binding.address) {
                Ok(selector) => {
                    selectors.insert(selector);
                }
                Err(_) => issue(source_path.clone(), ScriptCensusIssue::InvalidSelector),
            }
        }
        let history = ScriptParameterHistory::empty().reserve(names)?;
        Ok(Self {
            source,
            module,
            domain: kind.domain(),
            profile: kind,
            text: text.into(),
            history,
            empty_parameters,
            selectors: selectors.into_iter().collect(),
            diagnostics,
            selection,
        })
    }
    pub fn source(&self) -> &Arc<SourceDocument> {
        &self.source
    }
    pub fn module(&self) -> &JsonPointer {
        &self.module
    }
    pub const fn domain(&self) -> ScriptDomain {
        self.domain
    }
    pub const fn profile(&self) -> ScriptSourceProfile {
        self.profile
    }
    pub fn text(&self) -> &ScriptSourceText {
        &self.text
    }
    pub fn selected_source_path(&self) -> Option<&JsonPointer> {
        self.selection.path.as_ref()
    }
    pub(crate) fn empty_parameters(&self) -> Option<&JsonPointer> {
        self.empty_parameters.as_ref()
    }
    pub fn history(&self) -> &ScriptParameterHistory {
        &self.history
    }
    pub fn selectors(&self) -> &[ScriptModuleSelector] {
        &self.selectors
    }
    pub fn diagnostics(&self) -> &[ScriptCensusDiagnostic] {
        &self.diagnostics
    }
}

fn selector(
    address: synth_script::ast::ModuleRef,
) -> Result<ScriptModuleSelector, ScriptBindingError> {
    // Convert value failures through the binding error's checked public boundary.
    let key = |name| ParameterKey::try_from(name).map_err(ScriptBindingError::from);
    ScriptModuleSelector::new(
        key(address.module)?,
        ScriptModuleInstance::new(address.instance.unwrap_or(1)),
        key(address.member)?,
    )
}
