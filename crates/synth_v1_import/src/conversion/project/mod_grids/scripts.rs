//! Mod Grid's fresh, unprogrammed Script host and inactive authored knob requests.
use super::*;
use serde_json::value::RawValue;
use synth_project_v2::{
    graph::NodeDefinition,
    identity::{NodeId, ScriptStateId},
    script_bindings::ScriptBindingTable,
    script_parameters::{ScriptKnobValue, ScriptParameterState, ScriptStoredValue},
    scripts::{ScriptDefinition, ScriptDomain, ScriptParameterHistory, ScriptParameterId},
    values::ParameterKey,
};

#[derive(Debug, thiserror::Error)]
pub enum ModScriptError {
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    History(#[from] synth_project_v2::scripts::ScriptDataError),
    #[error(transparent)]
    State(#[from] synth_project_v2::script_parameters::ScriptParameterStateError),
    #[error("Mod Grid Script parameter has no reserved logical identity")]
    Context,
}

#[derive(Debug)]
enum Event {
    InvalidName(JsonPointer),
    Parameter {
        path: JsonPointer,
        id: ScriptParameterId,
        disposition: KnobDisposition,
    },
}
#[derive(Debug, Clone, Copy)]
enum KnobDisposition {
    Retained { numeric_changed: bool },
    Invalid,
    InvalidNumeric,
    Nonfinite,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ParamsInput {
    Missing,
    Map,
    Rejected,
}
#[derive(Debug)]
pub(super) struct ModScriptTrace {
    source: Arc<SourceDocument>,
    body: JsonPointer,
    params: JsonPointer,
    params_input: ParamsInput,
    node: NodeId,
    expected: ScriptDefinition,
    events: Vec<Event>,
}
impl ModScriptTrace {
    pub(super) fn prepare(
        body: &ProjectSourceRecord,
        node: NodeId,
        state: ScriptStateId,
        limit: LegacyModParameterCount,
    ) -> Result<Self, ModScriptError> {
        let field = body.field("params")?;
        if let Some(field) = &field
            && field.raw().starts_with(['{', '['])
        {
            let _bounded = ProjectSourceRecord::capture(
                body.source().clone(),
                field.path().clone(),
                ProjectRecordKind::RackUnknown,
                SourceRecordFieldCount::new(limit.get()),
            )?;
        }
        let parsed = field.as_ref().and_then(|field| {
            serde_json::from_str::<BTreeMap<String, &RawValue>>(field.raw()).ok()
        });
        let params_input = if field.is_none() {
            ParamsInput::Missing
        } else if parsed.is_some() {
            ParamsInput::Map
        } else {
            ParamsInput::Rejected
        };
        let params = metadata::field_path(body, "params")?;
        let mut events = vec![];
        let mut requests = vec![];
        for (key, raw) in parsed.unwrap_or_default() {
            let path = params.member(&key);
            match ParameterKey::try_from(key) {
                Ok(name) => requests.push((name, path, raw)),
                Err(_) => events.push(Event::InvalidName(path)),
            }
        }
        let history = ScriptParameterHistory::empty()
            .reserve(requests.iter().map(|(name, _, _)| name.clone()))?;
        let mut values = vec![];
        for (name, path, raw) in requests {
            let id = history.get(&name).ok_or(ModScriptError::Context)?;
            let numeric = serde_json::from_str::<f32>(raw.get()).ok();
            let value = numeric.and_then(|value| ScriptKnobValue::try_from(value).ok());
            let disposition = match numeric {
                None if matches!(
                    raw.get().trim_start().as_bytes().first(),
                    Some(b'-' | b'0'..=b'9')
                ) =>
                {
                    KnobDisposition::InvalidNumeric
                }
                None => KnobDisposition::Invalid,
                Some(value) if !value.is_finite() => KnobDisposition::Nonfinite,
                Some(value) => KnobDisposition::Retained {
                    numeric_changed: crate::conversion::parameters::decimal_changed(
                        raw.get(),
                        value,
                    ),
                },
            };
            if let Some(value) = value {
                values.push(ScriptStoredValue { id, value });
            }
            events.push(Event::Parameter {
                path,
                id,
                disposition,
            });
        }
        let expected = ScriptDefinition::new(
            ScriptDomain::Control,
            String::new().into(),
            state,
            ScriptParameterState::new(history, values)?,
            ScriptBindingTable::empty(),
        );
        Ok(Self {
            source: body.source().clone(),
            body: body.path().clone(),
            params,
            params_input,
            node,
            expected,
            events,
        })
    }
    pub(super) const fn node(&self) -> NodeId {
        self.node
    }
    pub(super) fn definition(&self) -> NodeDefinition {
        NodeDefinition::Script(self.expected.clone())
    }
    pub(super) fn emit(
        self,
        report: &mut ReportBuilder<'_>,
        graph: GraphId,
        prefix: &str,
    ) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let actual = report
            .candidate()?
            .data()
            .mod_grids
            .iter()
            .find(|grid| grid.data().id == graph)
            .and_then(|grid| grid.module_definitions().find(|(id, _)| *id == self.node));
        if !matches!(actual, Some((_, NodeDefinition::Script(value))) if value == &self.expected) {
            return Err(ReportError::Destination);
        }
        for (field, reason) in [
            ("source", Normalization::SourceDefault),
            ("state", Normalization::SourceDefault),
            ("bindings", Normalization::SourceDefault),
        ] {
            report.record(
                self.body.clone(),
                normalized(
                    ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(format!("{prefix}/script/{field}"))?,
                    },
                    reason,
                    "v1_mod_grid_fresh_script_host_v1",
                )?,
            )?;
        }
        if self.params_input == ParamsInput::Map {
            report.record_interpreted(
                self.params.clone(),
                ReportAction::Exact {
                    destination: ReportDestination::entity(self.node),
                },
            )?;
        }
        if self.params_input == ParamsInput::Map && report.is_complete_project() {
            // V1's unprogrammed Mod Grid Script host executes none of these
            // requests. Their canonical stored intent remains in the child rows.
            // This is an execution-only disposition, never a whole-value loss.
            report.record_interpreted(
                self.params.clone(),
                ReportAction::Omitted {
                    reason: Omission::SourceIgnored,
                },
            )?;
        }
        if self.params_input == ParamsInput::Rejected {
            report.omit_interpreted_value(self.params, Omission::InvalidValue)?;
        }
        if emit_events(self.events, self.node, report)? {
            report.record(
                self.body.clone(),
                ReportAction::Unqualified {
                    owner: ReportOwner::entity(self.node),
                    capability: CapabilityId::new("v1_mod_grid_nonfinite_script_request".into())?,
                },
            )?;
        }
        report.record(
            self.body,
            ReportAction::Unqualified {
                owner: ReportOwner::entity(self.node),
                capability: CapabilityId::new("v1_mod_grid_empty_script_host_execution".into())?,
            },
        )
    }
}
fn emit_events(
    events: Vec<Event>,
    node: NodeId,
    report: &mut ReportBuilder<'_>,
) -> Result<bool, ReportError> {
    let mut nonfinite = false;
    for event in events {
        match event {
            Event::InvalidName(path) => {
                report.omit_interpreted_value(path, Omission::InvalidIdentity)?
            }
            Event::Parameter {
                path,
                id,
                disposition,
            } => {
                let (reason, policy) = match disposition {
                    KnobDisposition::Retained {
                        numeric_changed: true,
                    } => (
                        Normalization::SourceNumeric,
                        "v1_mod_grid_direct_f32_decode_v1",
                    ),
                    KnobDisposition::Retained {
                        numeric_changed: false,
                    } => (
                        Normalization::SourceType,
                        "v1_mod_grid_inactive_script_knob_request_v1",
                    ),
                    KnobDisposition::Invalid => (
                        Normalization::NativeAbsence,
                        "v1_mod_grid_invalid_script_sparse_absence_v1",
                    ),
                    KnobDisposition::InvalidNumeric => (
                        Normalization::NativeAbsence,
                        "v1_mod_grid_invalid_numeric_script_sparse_absence_v1",
                    ),
                    KnobDisposition::Nonfinite => (
                        Normalization::NativeAbsence,
                        "v1_mod_grid_direct_f32_nonfinite_sparse_absence_v1",
                    ),
                };
                report.record_interpreted(
                    path.clone(),
                    normalized(
                        ReportDestination::ScriptParameter {
                            node,
                            parameter: id,
                        },
                        reason,
                        policy,
                    )?,
                )?;
                match disposition {
                    KnobDisposition::Retained { .. } | KnobDisposition::Nonfinite => {
                        report.record_interpreted(
                            path.clone(),
                            ReportAction::Omitted {
                                reason: Omission::SourceIgnored,
                            },
                        )?;
                    }
                    KnobDisposition::Invalid | KnobDisposition::InvalidNumeric => {
                        report.omit_interpreted_value(path.clone(), Omission::InvalidValue)?;
                    }
                }
                nonfinite |= matches!(disposition, KnobDisposition::Nonfinite);
            }
        }
    }
    Ok(nonfinite)
}
fn normalized(
    destination: ReportDestination,
    reason: Normalization,
    policy: &str,
) -> Result<ReportAction, ReportError> {
    Ok(ReportAction::Normalized {
        destination,
        reason,
        policy: PolicyId::new(policy.into())?,
        evidence: None,
    })
}

#[cfg(test)]
mod tests;
