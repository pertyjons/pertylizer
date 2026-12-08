//! Source slot alias order and successful-program knob remapping by profile.
use super::{
    Fields, ScriptCensusDiagnostic, ScriptCensusError, ScriptCensusIssue, ScriptSourceProfile,
};
use crate::conversion::source::JsonPointer;
use std::collections::{BTreeMap, BTreeSet};
use synth_core::{
    ModuleDescriptor,
    script::{ScriptParams, knob_descriptor},
};
use synth_project_v2::{script_parameters::ScriptKnobValue, values::ParameterKey};
use synth_script::{CompileOptions, compile::compile, diag::Diagnostic};

#[derive(Debug)]
pub(super) struct CarriedDefault {
    pub name: ParameterKey,
    pub value: ScriptKnobValue,
    pub origin: JsonPointer,
}
#[derive(Debug)]
pub(super) struct ScriptSelection {
    pub text: String,
    pub path: Option<JsonPointer>,
    pub names: BTreeSet<ParameterKey>,
    pub descriptor: ModuleDescriptor,
    pub defaults: Vec<CarriedDefault>,
    pub diagnostics: Vec<Diagnostic>,
}
struct Candidate {
    path: JsonPointer,
    text: String,
    succeeded: bool,
}

pub(super) fn select_source(
    fields: &Fields<'_>,
    path: &JsonPointer,
    kind: ScriptSourceProfile,
    diagnostics: &mut Vec<ScriptCensusDiagnostic>,
) -> Result<ScriptSelection, ScriptCensusError> {
    let mut selected = ScriptSelection {
        text: String::new(),
        path: None,
        names: BTreeSet::new(),
        descriptor: ModuleDescriptor::new("script", "Script"),
        defaults: Vec::new(),
        diagnostics: Vec::new(),
    };
    let slots = match fields.get("scripts") {
        None => {
            issue(diagnostics, path.clone(), ScriptCensusIssue::MissingScripts);
            return Ok(selected);
        }
        Some(raw) => match serde_json::from_str::<Fields<'_>>(raw.get()) {
            Ok(slots) => slots,
            Err(_) => {
                issue(diagnostics, path.clone(), ScriptCensusIssue::InvalidScripts);
                return Ok(selected);
            }
        },
    };
    let mut candidates = Vec::new();
    let mut active_key = false;
    for (key, raw) in slots {
        let location = path.member(&key);
        if key.parse::<u8>() != Ok(kind.slot_number()) {
            if kind.is_root() {
                issue(diagnostics, location, ScriptCensusIssue::IgnoredSlot);
            }
            continue;
        }
        active_key = true;
        match serde_json::from_str::<String>(raw.get()) {
            Ok(text) => candidates.push(Candidate {
                path: location,
                text,
                succeeded: false,
            }),
            Err(_) => issue(
                diagnostics,
                location,
                ScriptCensusIssue::InvalidActiveSource,
            ),
        }
    }
    if !active_key {
        issue(
            diagnostics,
            path.member(&kind.slot_number().to_string()),
            ScriptCensusIssue::MissingActiveSource,
        );
    }
    let mut knobs = ScriptParams::new();
    let mut origins = BTreeMap::new();
    let mut declarations = Vec::new();
    let mut winner = None;
    for (index, candidate) in candidates.iter_mut().enumerate() {
        let (ast, _) = synth_script::parser::parse(&candidate.text);
        for parameter in ast.params {
            match ParameterKey::try_from(parameter.name.name) {
                Ok(name) => {
                    selected.names.insert(name);
                }
                Err(_) => issue(
                    diagnostics,
                    candidate.path.clone(),
                    ScriptCensusIssue::InvalidParameterName,
                ),
            }
        }
        let (program, errors) = compile(
            &candidate.text,
            &CompileOptions {
                audio_rate: kind == ScriptSourceProfile::RootAudio,
                control_ports: kind == ScriptSourceProfile::RootControl,
                ..Default::default()
            },
        );
        selected.diagnostics.extend(errors);
        if let Some(program) = program {
            origins.retain(|name, _| {
                program
                    .params
                    .iter()
                    .any(|declaration| declaration.name == *name)
            });
            for declaration in &program.params {
                origins
                    .entry(declaration.name)
                    .or_insert_with(|| candidate.path.clone());
            }
            knobs.remap(&program.params);
            declarations = program.params;
            candidate.succeeded = true;
            winner = Some(index);
        }
    }
    let chosen = winner.or_else(|| candidates.len().checked_sub(1));
    for (index, candidate) in candidates.into_iter().enumerate() {
        if Some(index) == chosen {
            selected.text = candidate.text;
            selected.path = Some(candidate.path);
        } else {
            issue(
                diagnostics,
                candidate.path,
                if candidate.succeeded {
                    ScriptCensusIssue::ShadowedSource
                } else {
                    ScriptCensusIssue::InvalidProgram
                },
            );
        }
    }
    for declaration in &declarations {
        let value = knobs
            .get(declaration.name)
            .ok_or(ScriptCensusError::Replay)?;
        let origin = origins
            .get(&declaration.name)
            .ok_or(ScriptCensusError::Replay)?;
        selected.descriptor = selected
            .descriptor
            .parameter(knob_descriptor(declaration, declaration.default));
        if !value.is_finite() {
            issue(
                diagnostics,
                origin.clone(),
                ScriptCensusIssue::NonfiniteDefault,
            );
        } else if value.to_bits() != declaration.default.to_bits() {
            selected.defaults.push(CarriedDefault {
                name: ParameterKey::try_from(declaration.name_str.to_owned())
                    .map_err(|_| ScriptCensusError::Replay)?,
                value: ScriptKnobValue::try_from(value).map_err(|_| ScriptCensusError::Replay)?,
                origin: origin.clone(),
            });
        }
    }
    Ok(selected)
}
fn issue(
    diagnostics: &mut Vec<ScriptCensusDiagnostic>,
    path: JsonPointer,
    issue: ScriptCensusIssue,
) {
    diagnostics.push(ScriptCensusDiagnostic { path, issue });
}
