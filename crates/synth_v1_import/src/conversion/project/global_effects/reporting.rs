//! Stable final owner coordinates and complete-set trace emission.
use super::*;
use crate::conversion::report::{
    PolicyId, ReportAction, ReportBuilder, ReportDestination, ReportError, SnapshotFieldPath,
};
impl ConvertedGlobalEffects {
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let data = report.candidate()?.data();
        if !self.matches_owners(&data.master, &data.returns) {
            return Err(ReportError::Destination);
        }
        let mut paths = BTreeMap::new();
        paths.insert(data.master.id, "/master/effect_order".to_owned());
        for (index, bus) in data.returns.iter().enumerate() {
            paths.insert(bus.id, format!("/returns/{index}/effect_order"));
        }
        for chain in self.chains.values() {
            let layouts: Vec<_> = data
                .editor
                .layouts
                .iter()
                .filter(|layout| layout.scope.graph() == Some(chain.graph.id))
                .collect();
            match (&chain.layout, layouts.as_slice()) {
                (None, []) => (),
                (Some(expected), [actual]) if *actual == expected => (),
                _ => return Err(ReportError::Destination),
            }
        }
        for row in self.rows {
            let action = match row.action {
                Action::OmittedValue(reason) => {
                    report.omit_interpreted_value(row.source, reason)?;
                    continue;
                }
                Action::Bus(bus) => ReportAction::Exact {
                    destination: ReportDestination::entity(bus),
                },
                Action::Order {
                    bus,
                    normalization,
                    policy,
                } => {
                    let path = match bus {
                        Some(bus) => paths.get(&bus).ok_or(ReportError::Destination)?.clone(),
                        None => "/returns".into(),
                    };
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(path)?,
                    };
                    match normalization {
                        None => ReportAction::Exact { destination },
                        Some(reason) => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new(
                                match policy {
                                    OrderPolicy::Field => "v1_global_effect_carrier_append_v1",
                                    OrderPolicy::Contribution => {
                                        "v1_global_effect_carrier_contribution_append_v1"
                                    }
                                    OrderPolicy::RepairedEmptyContribution => {
                                        "v1_global_effect_carrier_native_empty_then_append_v1"
                                    }
                                }
                                .into(),
                            )?,
                            evidence: None,
                        },
                    }
                }
            };
            match row.origin {
                RowOrigin::Source => report.record_interpreted(row.source, action)?,
                RowOrigin::DefaultAnchor => report.record(row.source, action)?,
            }
        }
        for chain in self.chains.into_values() {
            chain.trace.emit_report(report)?;
        }
        Ok(())
    }
}
