//! Recheck the complete destination relation before resolving snapshot paths.
use super::*;
use crate::conversion::report::{
    CapabilityId, PolicyId, ReportAction, ReportBuilder, ReportDestination, ReportError,
    SnapshotFieldPath,
};
use std::collections::BTreeSet;
impl ConvertedProjectSends {
    #[cfg(test)]
    pub(in crate::conversion::project) fn replace_target_with_default_anchors_for_test(
        &mut self,
        path: &JsonPointer,
    ) -> usize {
        self.rows.retain(|row| row.source != *path);
        let mut moved = 0;
        for row in &mut self.rows {
            if ["/0/level", "/0/enabled", "/0/pre_fader"].contains(&row.field.as_str()) {
                row.source = path.clone();
                moved += 1;
            }
        }
        moved
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let native = report.candidate()?.data();
        if !self.matches(&native.tracks, &native.returns, true) {
            return Err(ReportError::Destination);
        }
        let mut prefixes = BTreeMap::new();
        for (index, track) in native.tracks.iter().enumerate() {
            let Track::Instrument(track) = track else {
                continue;
            };
            let _previous = prefixes.insert(
                Owner::Track(track.id),
                format!("/tracks/{index}/instrument/sends"),
            );
        }
        for (index, bus) in native.returns.iter().enumerate() {
            let _previous =
                prefixes.insert(Owner::Return(bus.id), format!("/returns/{index}/sends"));
        }
        for row in &self.rows {
            match row.action {
                Action::Omitted(reason) => {
                    report.omit_interpreted_value(row.source.clone(), reason)?;
                    continue;
                }
                Action::RejectedValue => {
                    if report.is_complete_project() {
                        report
                            .omit_interpreted_value(row.source.clone(), Omission::InvalidValue)?;
                    }
                    continue;
                }
                Action::Exact | Action::Normalized { .. } => {}
            }
            let action = match row.action {
                Action::Omitted(reason) => ReportAction::Omitted { reason },
                _ => {
                    let prefix = prefixes.get(&row.owner).ok_or(ReportError::Destination)?;
                    let destination = ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(format!("{prefix}{}", row.field))?,
                    };
                    match row.action {
                        Action::Exact => ReportAction::Exact { destination },
                        Action::Normalized {
                            reason,
                            native_zero,
                        } => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new(
                                if native_zero {
                                    "native_zero_canonicalization_v1"
                                } else {
                                    "v1_project_send_binding_v1"
                                }
                                .into(),
                            )?,
                            evidence: None,
                        },
                        Action::Omitted(_) | Action::RejectedValue => {
                            return Err(ReportError::Destination);
                        }
                    }
                }
            };
            match row.origin {
                RowOrigin::Source => report.record_interpreted(row.source.clone(), action)?,
                RowOrigin::DefaultAnchor => report.record(row.source.clone(), action)?,
            }
        }
        for (owner, source) in &self.owners {
            let capability = match owner {
                Owner::Track(_) => "v1_track_send_channel_resolution_unqualified",
                Owner::Return(id) if self.cyclic(*id) => {
                    "v1_return_send_cycle_execution_unqualified"
                }
                Owner::Return(_) => "v1_return_send_execution_unqualified",
            };
            report.record(
                source.path.clone(),
                ReportAction::Unqualified {
                    owner: owner.report_owner(),
                    capability: CapabilityId::new(capability.into())?,
                },
            )?;
        }
        Ok(())
    }
    // Cold reachability observes authored enabled routes, without rejecting or
    // altering them. Inactive cycles do not establish an active routing cycle.
    fn cyclic(&self, source: BusId) -> bool {
        let Some(Sends::Return { routes, .. }) = self.sends.get(&Owner::Return(source)) else {
            return false;
        };
        let mut pending: Vec<_> = routes
            .iter()
            .filter_map(|route| route.enabled.then_some(route.target))
            .collect();
        let mut visited = BTreeSet::new();
        while let Some(target) = pending.pop() {
            if target == source {
                return true;
            }
            if !visited.insert(target) {
                continue;
            }
            if let Some(Sends::Return { routes, .. }) = self.sends.get(&Owner::Return(target)) {
                for route in routes {
                    if route.enabled {
                        pending.push(route.target);
                    }
                }
            }
        }
        false
    }
}
