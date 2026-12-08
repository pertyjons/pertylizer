//! Saved root knob requests, with logical rather than compiler-slot identity.
use super::{Fields, ScriptCensus, ScriptCensusIssue};
use crate::conversion::project::{ProjectRecordKind, graph_field_path};
use crate::conversion::{
    parameters::{decimal_changed, numeric},
    report::DiagnosticNumber,
    source::JsonPointer,
};
use std::collections::BTreeMap;
use synth_core::ModuleDescriptor;
use synth_project_v2::{
    script_parameters::{
        ScriptKnobValue, ScriptParameterState, ScriptParameterStateError, ScriptStoredValue,
    },
    scripts::ScriptParameterId,
    values::ParameterKey,
};
use synth_script::diag::Diagnostic;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptValueDisposition {
    AliasDefaultCarryover,
    Stored,
    UnknownChoiceZero,
    ForeignSampleIdentity,
    InvalidValue,
    NonfiniteValue,
    UnrepresentableName,
}
/// A source leaf's disposition. Later aliases mark an earlier write shadowed;
/// inactive numeric values are retained for editing, not claimed to run in V1.
#[derive(Debug)]
pub struct ScriptValueEvent {
    pub path: JsonPointer,
    pub parameter: Option<ScriptParameterId>,
    pub source_active: bool,
    pub disposition: ScriptValueDisposition,
    pub scalar_request: Option<DiagnosticNumber>,
    pub numeric_changed: bool,
    pub shadowed: bool,
}
#[derive(Debug, thiserror::Error)]
pub enum ScriptValueError {
    #[error("Script value preparation cannot resolve its reserved logical name")]
    Reservation,
    #[error(transparent)]
    State(#[from] ScriptParameterStateError),
}
/// Checked authoring state, still without graph bindings, global state identity,
/// a native node or candidate-bound report authority. No compiled artifact is
/// stored in the native DTO.
#[derive(Debug)]
#[must_use]
pub struct PreparedScriptValues {
    census: ScriptCensus,
    state: ScriptParameterState,
    events: Vec<ScriptValueEvent>,
    compiler_diagnostics: Vec<Diagnostic>,
    descriptor: ModuleDescriptor,
}
impl PreparedScriptValues {
    pub(super) fn prepare(mut census: ScriptCensus) -> Result<Self, ScriptValueError> {
        let compiler_diagnostics = census.selection.diagnostics.clone();
        // Match the actual root loader's descriptor lookup, including stable
        // type-id precedence, display aliases, case and underscore/space rules.
        let descriptor = census.selection.descriptor.clone();
        let mut events = Vec::new();
        let mut stored = BTreeMap::new();
        for carried in &census.selection.defaults {
            let id = census
                .history()
                .get(&carried.name)
                .ok_or(ScriptValueError::Reservation)?;
            stored.insert(id, carried.value);
            events.push(ScriptValueEvent {
                path: carried.origin.clone(),
                parameter: Some(id),
                source_active: true,
                disposition: ScriptValueDisposition::AliasDefaultCarryover,
                scalar_request: Some(DiagnosticNumber::from_binary32(carried.value.as_f32())),
                numeric_changed: false,
                shadowed: false,
            });
        }
        let path = graph_field_path(
            census.source(),
            census.module(),
            ProjectRecordKind::Module,
            "parameters",
        );
        if let Some(raw) = census
            .source()
            .value(&path)
            .filter(|_| census.profile().is_root())
        {
            // Missing/malformed objects already have their owning census
            // disposition. They select sparse source defaults, not stored zero.
            if let Ok(fields) = serde_json::from_str::<Fields<'_>>(raw) {
                for (key, raw) in fields {
                    apply(
                        &census,
                        &descriptor,
                        path.member(&key),
                        &key,
                        raw.get(),
                        &mut stored,
                        &mut events,
                    )?;
                }
            }
        }
        // A display alias need not itself be a valid logical name. Once it
        // resolves to a reserved declaration, it is not an invalid saved key.
        census.diagnostics.retain(|diagnostic| {
            diagnostic.issue != ScriptCensusIssue::InvalidParameterName
                || !events
                    .iter()
                    .any(|event| event.source_active && event.path == diagnostic.path)
        });
        let state = ScriptParameterState::new(
            census.history().clone(),
            stored
                .into_iter()
                .map(|(id, value)| ScriptStoredValue { id, value })
                .collect(),
        )?;
        Ok(Self {
            census,
            state,
            events,
            compiler_diagnostics,
            descriptor,
        })
    }
    pub fn census(&self) -> &ScriptCensus {
        &self.census
    }
    pub fn parameter_state(&self) -> &ScriptParameterState {
        &self.state
    }
    pub fn events(&self) -> &[ScriptValueEvent] {
        &self.events
    }
    pub fn compiler_diagnostics(&self) -> &[Diagnostic] {
        &self.compiler_diagnostics
    }
    pub(crate) fn descriptor(&self) -> &ModuleDescriptor {
        &self.descriptor
    }
}

fn apply(
    census: &ScriptCensus,
    descriptor: &ModuleDescriptor,
    path: JsonPointer,
    key: &str,
    raw: &str,
    stored: &mut BTreeMap<ScriptParameterId, ScriptKnobValue>,
    events: &mut Vec<ScriptValueEvent>,
) -> Result<(), ScriptValueError> {
    let active = descriptor.find_parameter(key);
    let name = active.map_or(key, |parameter| parameter.type_id.as_str());
    let id = ParameterKey::try_from(name.to_owned())
        .ok()
        .and_then(|name| census.history().get(&name));
    if active.is_some() && id.is_none() {
        return Err(ScriptValueError::Reservation);
    }
    let (scalar, disposition) = decode(raw, active.is_some());
    let mut event = ScriptValueEvent {
        path,
        parameter: id,
        source_active: active.is_some(),
        disposition,
        scalar_request: scalar.map(DiagnosticNumber::from_binary32),
        numeric_changed: scalar.is_some_and(|scalar| {
            matches!(raw.as_bytes().first(), Some(b'-' | b'0'..=b'9'))
                && decimal_changed(raw, scalar)
        }),
        shadowed: false,
    };
    if let Some(id) = id {
        match disposition {
            ScriptValueDisposition::AliasDefaultCarryover
            | ScriptValueDisposition::Stored
            | ScriptValueDisposition::UnknownChoiceZero => {
                let value = scalar
                    .and_then(|scalar| ScriptKnobValue::try_from(scalar).ok())
                    .ok_or(ScriptValueError::Reservation)?;
                shadow(events, id);
                stored.insert(id, value);
            }
            ScriptValueDisposition::InvalidValue | ScriptValueDisposition::NonfiniteValue => {
                // Malformed/unrepresentable active requests restore declaration
                // defaults through absence, even after an earlier saved alias.
                if active.is_some() {
                    shadow(events, id);
                    stored.remove(&id);
                }
            }
            ScriptValueDisposition::ForeignSampleIdentity
            | ScriptValueDisposition::UnrepresentableName => {}
        }
    } else {
        event.disposition = ScriptValueDisposition::UnrepresentableName;
    }
    events.push(event);
    Ok(())
}
fn shadow(events: &mut [ScriptValueEvent], id: ScriptParameterId) {
    for earlier in events {
        if earlier.parameter == Some(id)
            && earlier.disposition != ScriptValueDisposition::ForeignSampleIdentity
        {
            earlier.shadowed = true;
        }
    }
}
fn decode(raw: &str, active: bool) -> (Option<f32>, ScriptValueDisposition) {
    let scalar = match raw.as_bytes().first() {
        Some(b'-' | b'0'..=b'9') => numeric(raw).ok(),
        Some(b't' | b'f') => serde_json::from_str::<bool>(raw)
            .ok()
            .map(|value| f32::from(u8::from(value))),
        Some(b'"') if active => return (Some(0.0), ScriptValueDisposition::UnknownChoiceZero),
        Some(b'{') => {
            #[derive(serde::Deserialize)]
            struct Sample {
                #[serde(rename = "sample_id")]
                _identity: u64,
            }
            if serde_json::from_str::<Sample>(raw).is_ok() {
                // Identity has no scalar getter and must never become a knob
                // float. The exact original identity remains in source bytes.
                return (None, ScriptValueDisposition::ForeignSampleIdentity);
            }
            None
        }
        _ => None,
    };
    match scalar {
        Some(value) if value.is_finite() => (Some(value), ScriptValueDisposition::Stored),
        Some(value) => (Some(value), ScriptValueDisposition::NonfiniteValue),
        None => (None, ScriptValueDisposition::InvalidValue),
    }
}
