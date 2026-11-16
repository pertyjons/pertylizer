use super::*;
use crate::conversion::report::{
    CapabilityId, PolicyId, ReportAction, ReportBuilder, ReportDestination, ReportError,
    ReportOwner, SnapshotFieldPath,
};
impl ProjectArrangementTrace {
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
        let native = report.candidate()?.data();
        if native.allocation.namespace() != self.namespace {
            return Err(ReportError::Destination);
        }
        if Endpoints::capture(&native.patterns, &native.tracks)
            .map_err(|_| ReportError::Destination)?
            != self.endpoints
        {
            return Err(ReportError::Destination);
        }
        let mut pattern = Vec::new();
        let mut positions = BTreeMap::new();
        for (index, placement) in native.placements.iter().enumerate() {
            if positions.insert(placement.id(), index).is_some() {
                return Err(ReportError::Destination);
            }
            match placement {
                Placement::Pattern(placement) => pattern.push(placement.clone()),
                Placement::Automation(placement)
                    if self.protected.contains(&placement.id.ordinal()) =>
                {
                    return Err(ReportError::Destination);
                }
                Placement::Automation(_) => {}
            }
        }
        if pattern != self.expected {
            return Err(ReportError::Destination);
        }
        let (reason, policy) = match self.empty {
            None => (
                Some(Normalization::SourceType),
                "v1_arrangement_collection_projection_v1",
            ),
            Some(reason) if native.placements.is_empty() => {
                (reason, "native_arrangement_empty_projection_v1")
            }
            Some(None) => (
                Some(Normalization::SourceType),
                "v1_empty_arrangement_then_derived_placements_v1",
            ),
            Some(Some(_)) => (
                Some(Normalization::SourceRepair),
                "native_empty_arrangement_then_derived_placements_v1",
            ),
        };
        let aggregate = action("/placements".into(), reason, policy.into())?;
        match self.origin {
            PoolOrigin::Absent => report.record(self.anchor, aggregate)?,
            PoolOrigin::Array => report.record_interpreted(self.anchor, aggregate)?,
            PoolOrigin::RejectedValue => {
                report.record_interpreted(self.anchor.clone(), aggregate)?;
                if report.is_complete_project() {
                    report.omit_interpreted_value(self.anchor, Omission::InvalidValue)?;
                }
            }
        }
        for row in self.rows {
            let (path, value, origin) = match row {
                Row::Identity(path, id) => (
                    path,
                    ReportAction::Exact {
                        destination: ReportDestination::entity(id),
                    },
                    FieldOrigin::DefaultAnchor,
                ),
                Row::OmittedValue(path, reason) => {
                    report.omit_interpreted_value(path, reason)?;
                    continue;
                }
                Row::RejectedValue(path) => {
                    if report.is_complete_project() {
                        report.omit_interpreted_value(path, Omission::InvalidValue)?;
                    }
                    continue;
                }
                Row::Unqualified(path, id) => (
                    path,
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(id),
                        capability: CapabilityId::new(
                            "v1_arrangement_execution_not_qualified".into(),
                        )?,
                    },
                    FieldOrigin::DefaultAnchor,
                ),
                Row::Field {
                    origin,
                    source,
                    id,
                    field,
                    reason,
                    policy,
                } => {
                    let index = positions.get(&id).ok_or(ReportError::Destination)?;
                    (
                        source,
                        action(
                            format!("/placements/{index}/pattern/{field}"),
                            reason,
                            policy,
                        )?,
                        origin,
                    )
                }
            };
            match origin {
                FieldOrigin::ProjectProjection if !report.is_complete_project() => {}
                FieldOrigin::Source | FieldOrigin::ProjectProjection => {
                    report.record_interpreted(path, value)?;
                }
                FieldOrigin::DefaultAnchor => report.record(path, value)?,
            }
        }
        Ok(())
    }
}
fn action(
    path: String,
    reason: Option<Normalization>,
    policy: String,
) -> Result<ReportAction, ReportError> {
    let destination = ReportDestination::SnapshotField {
        field: SnapshotFieldPath::parse(path)?,
    };
    Ok(match reason {
        None => ReportAction::Exact { destination },
        Some(reason) => ReportAction::Normalized {
            destination,
            reason,
            policy: PolicyId::new(policy)?,
            evidence: None,
        },
    })
}
