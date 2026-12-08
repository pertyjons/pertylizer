//! Complete-parent witnessed Matrix dispositions and owned child Script reports.
use super::*;
use crate::conversion::project::{ProjectRecordKind, graph_field_anchor};
use crate::conversion::{
    matrix::{MatrixObjectDisposition, MatrixValueDisposition},
    report::{
        CapabilityId, NativeFieldPath, Normalization, Omission, PolicyId, ReportAction,
        ReportBuilder, ReportDestination, ReportError, ReportOwner,
    },
};
use std::collections::BTreeSet;

impl MatrixNodeTrace {
    pub(crate) fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self.emit_checked(report);
        result.map_err(|error| report.reject(error))
    }
    fn field(parameter: Param) -> Result<String, ReportError> {
        Ok(match parameter {
            Param::ModMatrix(ModMatrixParam::GridSize(_)) => "/mod_matrix/grid_size".to_owned(),
            Param::ModMatrix(parameter) => {
                let (position, name) = match parameter {
                    ModMatrixParam::SlotSource(position, _) => (position, "source"),
                    ModMatrixParam::SlotDestination(position, _) => (position, "destination"),
                    ModMatrixParam::SlotAmount(position, _) => (position, "amount"),
                    ModMatrixParam::SlotEnabled(position, _) => (position, "enabled"),
                    ModMatrixParam::GridSize(_) => return Err(ReportError::Destination),
                };
                let position =
                    ModMatrixPosition::try_from(position).map_err(|_| ReportError::Destination)?;
                format!("/mod_matrix/slots/{}/{name}", position.as_u8())
            }
            _ => return Err(ReportError::Destination),
        })
    }
    fn destination_field(&self, field: String) -> Result<ReportDestination, ReportError> {
        Ok(ReportDestination::NodeField {
            graph: self.target.graph,
            node: self.target.node,
            field: NativeFieldPath::parse(field)?,
        })
    }
    fn absent(&self, parameter: Param) -> Result<bool, ReportError> {
        let NodeDefinition::ModMatrix(matrix) = &self.expected else {
            return Err(ReportError::Destination);
        };
        let (position, source) = match parameter {
            Param::ModMatrix(ModMatrixParam::SlotSource(position, _)) => (position, true),
            Param::ModMatrix(ModMatrixParam::SlotDestination(position, _)) => (position, false),
            _ => return Ok(false),
        };
        let position =
            ModMatrixPosition::try_from(position).map_err(|_| ReportError::Destination)?;
        let slot = matrix
            .slots()
            .iter()
            .find(|slot| slot.position == position)
            .ok_or(ReportError::Destination)?;
        Ok(if source {
            slot.source.is_none()
        } else {
            slot.destination.is_none()
        })
    }
    fn normalized(
        &self,
        report: &mut ReportBuilder<'_>,
        path: JsonPointer,
        parameter: Param,
        reason: Normalization,
        policy: &str,
    ) -> Result<(), ReportError> {
        report.record_interpreted(
            path,
            ReportAction::Normalized {
                destination: self.destination_field(Self::field(parameter)?)?,
                reason: if self.absent(parameter)? {
                    Normalization::NativeAbsence
                } else {
                    reason
                },
                policy: PolicyId::new(policy.to_owned())?,
                evidence: None,
            },
        )
    }
    fn unqualified(&self, report: &mut ReportBuilder<'_>, code: &str) -> Result<(), ReportError> {
        report.record_interpreted(
            self.values.module().clone(),
            ReportAction::Unqualified {
                owner: ReportOwner::entity(self.target.node),
                capability: CapabilityId::new(code.to_owned())?,
            },
        )
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(self.values.source())
            || !report.binds_catalogue(self.values.provenance().revision())
        {
            return Err(ReportError::Source);
        }
        let bound = if self.values.is_mod_grid() {
            report.binds_mod_grid_node(self.target.graph, self.target.node, &self.expected)
        } else {
            report.binds_node(self.target.graph, self.target.node, &self.expected)
        };
        if !bound {
            return Err(ReportError::Destination);
        }
        if report.is_complete_project()
            && let Some(path) = self.values.empty_parameters()
        {
            let NodeDefinition::ModMatrix(matrix) = &self.expected else {
                return Err(ReportError::Destination);
            };
            self.normalized(
                report,
                path.clone(),
                Param::ModMatrix(ModMatrixParam::GridSize(
                    synth_core::params::ModMatrixGridSize::from_index(matrix.grid_size().index()),
                )),
                Normalization::SourceDefault,
                "v1_matrix_empty_parameters_constructor_default_v1",
            )?;
        }
        let mut touched = BTreeSet::new();
        for event in self.values.events() {
            if event.shadowed() {
                if report.is_complete_project() {
                    report
                        .omit_interpreted_value(event.path().clone(), Omission::SourceShadowed)?;
                } else {
                    report.record_interpreted(
                        event.path().clone(),
                        ReportAction::Omitted {
                            reason: Omission::SourceShadowed,
                        },
                    )?;
                }
                continue;
            }
            match event.disposition() {
                MatrixValueDisposition::UnknownField => {
                    if report.is_complete_project() {
                        report
                            .omit_interpreted_value(event.path().clone(), Omission::UnknownField)?;
                    } else {
                        report.record_interpreted(
                            event.path().clone(),
                            ReportAction::Omitted {
                                reason: Omission::UnknownField,
                            },
                        )?;
                    }
                    continue;
                }
                MatrixValueDisposition::ForeignSampleIdentity => {
                    if report.is_complete_project() {
                        report.omit_interpreted_value(
                            event.path().clone(),
                            Omission::SourceIgnored,
                        )?;
                    } else {
                        report.record_interpreted(
                            event.path().clone(),
                            ReportAction::Omitted {
                                reason: Omission::SourceIgnored,
                            },
                        )?;
                    }
                    continue;
                }
                MatrixValueDisposition::DeclaredDefault => {
                    if report.is_complete_project() {
                        report
                            .omit_interpreted_value(event.path().clone(), Omission::InvalidValue)?;
                    } else {
                        report.record_interpreted(
                            event.path().clone(),
                            ReportAction::Omitted {
                                reason: Omission::InvalidValue,
                            },
                        )?;
                    }
                }
                MatrixValueDisposition::Applied => {}
            }
            let parameter = *event.effective().ok_or(ReportError::Destination)?;
            touched.insert(Self::field(parameter)?);
            let common = event.common_interpretation();
            let reason = if event.disposition() == MatrixValueDisposition::DeclaredDefault {
                Normalization::NativeDefault
            } else if common.is_some_and(|input| input.source_numeric_changed_value()) {
                Normalization::SourceNumeric
            } else {
                Normalization::SourceType
            };
            self.normalized(
                report,
                event.path().clone(),
                parameter,
                reason,
                if self.values.is_mod_grid() {
                    "v1_mod_grid_matrix_numeric_role_projection_v1"
                } else {
                    "v1_matrix_source_role_projection_v1"
                },
            )?;
            if event
                .reference_interpretation()
                .is_some_and(|input| input.upgraded_address().is_some())
            {
                self.normalized(
                    report,
                    event.path().clone(),
                    parameter,
                    Normalization::SourceType,
                    "v1_matrix_raw_positional_upgrade_v1",
                )?;
            }
            if common.is_some_and(|input| input.unknown_choice_fell_back_to_zero()) {
                self.normalized(
                    report,
                    event.path().clone(),
                    parameter,
                    Normalization::SourceType,
                    "v1_matrix_unknown_choice_zero_v1",
                )?;
            }
        }
        for parameter in self.values.values() {
            if !touched.contains(&Self::field(*parameter)?) {
                self.normalized(
                    report,
                    self.values.module().clone(),
                    *parameter,
                    if self.values.object_disposition() == MatrixObjectDisposition::Invalid {
                        Normalization::NativeDefault
                    } else {
                        Normalization::SourceDefault
                    },
                    if self.values.is_mod_grid() {
                        "v1_mod_grid_matrix_frozen_constructor_default_v1"
                    } else {
                        "v1_matrix_frozen_constructor_default_v1"
                    },
                )?;
            }
        }
        if self.values.object_disposition() == MatrixObjectDisposition::Invalid {
            report.record_interpreted(
                graph_field_anchor(
                    self.values.source(),
                    self.values.module(),
                    if self.values.is_mod_grid() {
                        ProjectRecordKind::ModModule
                    } else {
                        ProjectRecordKind::Module
                    },
                    if self.values.is_mod_grid() {
                        "params"
                    } else {
                        "parameters"
                    },
                ),
                ReportAction::Omitted {
                    reason: Omission::InvalidValue,
                },
            )?;
        }
        for diagnostic in &self.references {
            let template = Param::ModMatrix(if diagnostic.source {
                ModMatrixParam::SlotSource(diagnostic.position.as_u8(), None)
            } else {
                ModMatrixParam::SlotDestination(diagnostic.position.as_u8(), None)
            });
            use synth_core::ModuleParam;
            let path = self
                .values
                .events()
                .iter()
                .rev()
                .find(|event| {
                    event
                        .effective()
                        .is_some_and(|parameter| parameter.same_kind(&template))
                })
                .map_or_else(
                    || self.values.module().clone(),
                    |event| event.path().clone(),
                );
            let reason = match diagnostic.issue {
                ReferenceIssue::OmittedOwner => Some(Omission::DependentOmission),
                ReferenceIssue::UndeclaredOwner
                | ReferenceIssue::InvalidAddress
                | ReferenceIssue::MissingMember => Some(Omission::InvalidIdentity),
                ReferenceIssue::OtherGraph => Some(Omission::InvalidTopology),
                ReferenceIssue::UnsupportedKineticOutput => Some(Omission::UnsupportedKind),
                // Supported scalar/structural owners are retained. The earlier
                // NativeAbsence row and named capability describe this missing
                // projection without relabelling their kind as unsupported.
                ReferenceIssue::NormalizedParameterSource
                | ReferenceIssue::NonScalarDestination => None,
            };
            if let Some(reason) = reason {
                report.record_interpreted(path, ReportAction::Omitted { reason })?;
            }
            self.unqualified(report, diagnostic.issue.code())?;
        }
        for diagnostic in &self.program_diagnostics {
            report.record_interpreted(
                diagnostic.path.clone(),
                ReportAction::Omitted {
                    reason: Omission::InvalidValue,
                },
            )?;
        }
        let NodeDefinition::ModMatrix(matrix) = &self.expected else {
            return Err(ReportError::Destination);
        };
        for slot in matrix.slots() {
            if slot.script.is_none() {
                let field = format!("/mod_matrix/slots/{}/script", slot.position.as_u8());
                report.record_interpreted(
                    self.values.module().clone(),
                    ReportAction::Normalized {
                        destination: self.destination_field(field)?,
                        reason: Normalization::NativeAbsence,
                        policy: PolicyId::new(
                            if self.values.is_mod_grid() {
                                "v1_mod_grid_matrix_program_absence_v1"
                            } else if self.program_object == MatrixObjectDisposition::Invalid {
                                "v1_matrix_invalid_program_absence_v1"
                            } else {
                                "v1_matrix_program_absence_v1"
                            }
                            .to_owned(),
                        )?,
                        evidence: None,
                    },
                )?;
            }
        }
        self.unqualified(report, "v1_matrix_execution")?;
        self.unqualified(report, "v1_matrix_previous_block_signal_timing")?;
        for child in self.children.into_values() {
            child.emit_report(report)?;
        }
        Ok(())
    }
}
