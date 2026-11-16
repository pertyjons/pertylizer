//! Candidate-bound Script diagnostics; local values use logical destinations.
use super::*;
use crate::conversion::project::{ProjectRecordKind, graph_field_path};
use crate::conversion::{
    report::{
        CapabilityId, NativeFieldPath, Normalization, Omission, PolicyId, ReportAction,
        ReportBuilder, ReportDestination, ReportError, ReportOwner,
    },
    scripts::{ScriptCensusIssue, ScriptValueDisposition},
};
use std::collections::BTreeSet;

impl ScriptNodeTrace {
    pub(crate) fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self.emit_checked(report);
        result.map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(self.prepared.census().source())
            || !report.binds_catalogue(self.provenance.revision())
        {
            return Err(ReportError::Source);
        }
        let bound = match self.parent {
            None => report.binds_node(self.target.graph, self.target.node, &self.expected),
            Some((parent, position)) => report.binds_script_child(
                self.target.graph,
                parent,
                position,
                self.target.node,
                &self.expected,
            ),
        };
        if !bound {
            return Err(ReportError::Destination);
        }
        let module = self.prepared.census().module();
        let source_path = self.prepared.census().selected_source_path().cloned();
        if self.parent.is_some() {
            report.record_interpreted(
                source_path.clone().ok_or(ReportError::Source)?,
                ReportAction::Exact {
                    destination: ReportDestination::entity(self.target.node),
                },
            )?;
        }
        let has_text = source_path.is_some();
        let destination = |field: &str| -> Result<_, ReportError> {
            Ok(ReportDestination::NodeField {
                graph: self.target.graph,
                node: self.parent.map_or(self.target.node, |(parent, _)| parent),
                field: NativeFieldPath::parse(match self.parent {
                    None => format!("/script/{field}"),
                    Some((_, position)) => format!(
                        "/mod_matrix/slots/{}/script/definition/{field}",
                        position.as_u8()
                    ),
                })?,
            })
        };
        report.record_interpreted(
            if has_text {
                source_path.clone().ok_or(ReportError::Source)?
            } else {
                module.clone()
            },
            if has_text {
                ReportAction::Exact {
                    destination: destination("source")?,
                }
            } else {
                normalized(
                    destination("source")?,
                    Normalization::SourceDefault,
                    "v1_script_missing_or_invalid_source_v1",
                )?
            },
        )?;
        report.record_interpreted(
            graph_field_path(
                self.prepared.census().source(),
                module,
                ProjectRecordKind::Module,
                "type",
            ),
            normalized(
                destination("domain")?,
                Normalization::SourceType,
                "v1_script_structural_domain_v1",
            )?,
        )?;
        if source_path.as_ref().is_some_and(|path| {
            *path
                != graph_field_path(
                    self.prepared.census().source(),
                    module,
                    ProjectRecordKind::Module,
                    "scripts",
                )
                .member(
                    &self
                        .parent
                        .map_or(1, |(_, position)| position.as_u8() + 1)
                        .to_string(),
                )
        }) {
            report.record_interpreted(
                source_path.clone().ok_or(ReportError::Source)?,
                normalized(
                    destination("source")?,
                    Normalization::SourceType,
                    "v1_script_numeric_slot_alias_v1",
                )?,
            )?;
        }
        report.record_interpreted(
            module.clone(),
            normalized(
                destination("state")?,
                Normalization::SourceDefault,
                "v1_script_fresh_state_identity_v1",
            )?,
        )?;
        report.record_interpreted(
            module.clone(),
            normalized(
                destination("bindings")?,
                Normalization::SourceType,
                "v1_script_explicit_graph_bindings_v1",
            )?,
        )?;
        for diagnostic in self.prepared.census().diagnostics() {
            match diagnostic.issue {
                ScriptCensusIssue::MissingScripts | ScriptCensusIssue::MissingActiveSource => {
                    report.record_interpreted(
                        diagnostic.path.clone(),
                        normalized(
                            destination("source")?,
                            Normalization::SourceDefault,
                            "v1_script_absent_source_v1",
                        )?,
                    )?;
                }
                ScriptCensusIssue::ParseDiagnostic | ScriptCensusIssue::InvalidSelector => {
                    self.unqualified(report, &diagnostic.path, "v1_script_source_diagnostics")?;
                }
                ScriptCensusIssue::NonfiniteDefault => {
                    self.unqualified(report, module, "v1_script_nonfinite_source_default")?;
                }
                issue => report.record_interpreted(
                    diagnostic.path.clone(),
                    ReportAction::Omitted {
                        reason: match issue {
                            ScriptCensusIssue::IgnoredSlot => Omission::SourceIgnored,
                            ScriptCensusIssue::ShadowedSource => Omission::SourceShadowed,
                            ScriptCensusIssue::InvalidParameterName => Omission::InvalidIdentity,
                            _ => Omission::InvalidValue,
                        },
                    },
                )?,
            }
        }
        if report.is_complete_project()
            && let Some(path) = self.prepared.census().empty_parameters()
        {
            let entries = self.prepared.census().history().entries();
            if entries.is_empty() {
                // No logical knobs exist: this empty request container adds no
                // native values. Never fabricate a parameter identity or expose
                // the protected structural parameter-state subtree.
                report.record_interpreted(
                    path.clone(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored,
                    },
                )?;
            } else {
                for entry in entries {
                    let reason = if self.prepared.parameter_state().value(entry.id).is_some() {
                        Normalization::SourceDefault
                    } else {
                        Normalization::NativeAbsence
                    };
                    report.record_interpreted(
                        path.clone(),
                        normalized(
                            ReportDestination::ScriptParameter {
                                node: self.target.node,
                                parameter: entry.id,
                            },
                            reason,
                            "v1_script_empty_saved_parameter_map_defaults_v1",
                        )?,
                    )?;
                }
            }
        }
        let mut touched = BTreeSet::new();
        for event in self.prepared.events() {
            if event.shadowed {
                // Carried defaults refer to source code; discard only request values here.
                if report.is_complete_project()
                    && event.disposition != ScriptValueDisposition::AliasDefaultCarryover
                {
                    report.omit_interpreted_value(event.path.clone(), Omission::SourceShadowed)?;
                } else {
                    report.record_interpreted(
                        event.path.clone(),
                        ReportAction::Omitted {
                            reason: Omission::SourceShadowed,
                        },
                    )?;
                }
                continue;
            }
            if matches!(
                event.disposition,
                ScriptValueDisposition::ForeignSampleIdentity
                    | ScriptValueDisposition::UnrepresentableName
            ) {
                let reason = if event.disposition == ScriptValueDisposition::ForeignSampleIdentity {
                    Omission::SourceIgnored
                } else {
                    Omission::InvalidIdentity
                };
                if report.is_complete_project() {
                    report.omit_interpreted_value(event.path.clone(), reason)?;
                } else {
                    report
                        .record_interpreted(event.path.clone(), ReportAction::Omitted { reason })?;
                }
                continue;
            }
            if report.is_complete_project()
                && event.disposition == ScriptValueDisposition::InvalidValue
            {
                report.omit_interpreted_value(event.path.clone(), Omission::InvalidValue)?;
            }
            let parameter = event.parameter.ok_or(ReportError::Destination)?;
            let target = ReportDestination::ScriptParameter {
                node: self.target.node,
                parameter,
            };
            touched.insert(parameter);
            let absent = self.prepared.parameter_state().value(parameter).is_none();
            let reason = if absent {
                Normalization::NativeAbsence
            } else if event.disposition == ScriptValueDisposition::AliasDefaultCarryover {
                Normalization::SourceSetter
            } else if event.numeric_changed {
                Normalization::SourceNumeric
            } else {
                Normalization::SourceType
            };
            let policy = match event.disposition {
                ScriptValueDisposition::AliasDefaultCarryover => "v1_script_alias_default_remap_v1",
                ScriptValueDisposition::UnknownChoiceZero => "v1_script_unknown_choice_zero_v1",
                ScriptValueDisposition::NonfiniteValue => "v1_script_nonfinite_sparse_default_v1",
                ScriptValueDisposition::InvalidValue => "v1_script_invalid_sparse_default_v1",
                _ => "v1_script_authored_knob_request_v1",
            };
            report.record_interpreted(event.path.clone(), normalized(target, reason, policy)?)?;
            if !event.source_active {
                report.record_interpreted(
                    event.path.clone(),
                    ReportAction::Omitted {
                        reason: Omission::SourceIgnored,
                    },
                )?;
            }
            if event.disposition == ScriptValueDisposition::NonfiniteValue {
                self.unqualified(report, module, "v1_script_nonfinite_source_state")?;
            }
        }
        for reservation in self.prepared.census().history().entries() {
            if !touched.contains(&reservation.id) {
                report.record_interpreted(
                    module.clone(),
                    normalized(
                        ReportDestination::ScriptParameter {
                            node: self.target.node,
                            parameter: reservation.id,
                        },
                        Normalization::NativeAbsence,
                        "v1_script_sparse_declaration_default_v1",
                    )?,
                )?;
            }
        }
        for issue in &self.issues {
            self.unqualified(report, module, issue.code())?;
        }
        if !self.prepared.compiler_diagnostics().is_empty() {
            self.unqualified(report, module, "v1_script_compilation_diagnostics")?;
        }
        self.unqualified(report, module, "v1_script_execution")?;
        Ok(())
    }
    fn unqualified(
        &self,
        report: &mut ReportBuilder<'_>,
        path: &JsonPointer,
        code: &str,
    ) -> Result<(), ReportError> {
        report.record_interpreted(
            path.clone(),
            ReportAction::Unqualified {
                owner: ReportOwner::entity(self.target.node),
                capability: CapabilityId::new(code.to_owned())?,
            },
        )
    }
}
fn normalized(
    destination: ReportDestination,
    reason: Normalization,
    policy: &str,
) -> Result<ReportAction, ReportError> {
    Ok(ReportAction::Normalized {
        destination,
        reason,
        policy: PolicyId::new(policy.to_owned())?,
        evidence: None,
    })
}
