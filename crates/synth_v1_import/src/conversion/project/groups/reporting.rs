//! Check final owner/layout/group values before resolving snapshot coordinates.
use super::*;
use crate::conversion::report::{
    CapabilityId, PolicyId, ReportAction, ReportBuilder, ReportDestination, ReportError,
    ReportOwner, SnapshotFieldPath,
};
impl ConvertedInstrumentGroups {
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.fields.source)
            || !report.binds_catalogue(&self.fields.revision)
        {
            return Err(ReportError::Source);
        }
        let native = report.target().project()?.data();
        let owner = native
            .instruments
            .iter()
            .find(|instrument| instrument.id == self.owner.instrument())
            .ok_or(ReportError::Destination)?;
        if owner.patch.id != self.owner.patch()
            || owner.channel.id != self.owner.channel()
            || owner.patch.graph.id != self.owner.graphs().voice()
            || owner.channel.inserts.id != self.owner.graphs().effects()
        {
            return Err(ReportError::Destination);
        }
        self.fields.emit_checked(report, owner)
    }
}
impl ConvertedStandaloneGroups {
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let result = self.emit_checked(report);
        result.map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let instrument = report.target().standalone_instrument()?;
        self.fields.emit_checked(report, instrument)
    }
}
impl BoundGroups {
    fn emit_checked(
        &self,
        report: &mut ReportBuilder<'_>,
        owner: &synth_project_v2::document::InstrumentInstance,
    ) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) || !report.binds_catalogue(&self.revision) {
            return Err(ReportError::Source);
        }
        if owner.id != self.instrument
            || owner.patch.graph.id != self.targets.voice()
            || owner.channel.inserts.id != self.targets.effects()
        {
            return Err(ReportError::Destination);
        }
        for (actual, expected) in [&owner.patch.graph, &owner.channel.inserts]
            .into_iter()
            .zip(&self.graphs)
        {
            let mut actual = actual.clone();
            actual.output = None;
            actual.canonicalize();
            if &actual != expected {
                return Err(ReportError::Destination);
            }
        }
        let (layout, prefix) = report
            .target()
            .layout_locations()
            .into_iter()
            .find(|(layout, _)| layout.id == self.layout.id)
            .ok_or(ReportError::Destination)?;
        let mut expected_nodes = self.layout.nodes.clone();
        expected_nodes.sort_by_key(|node| node.node);
        let mut actual_nodes = layout.nodes.clone();
        actual_nodes.sort_by_key(|node| node.node);
        let expected_groups: BTreeMap<_, _> = self
            .layout
            .groups
            .iter()
            .map(|group| (group.id, group))
            .collect();
        let actual_groups: BTreeMap<_, _> = layout
            .groups
            .iter()
            .map(|group| (group.id, group))
            .collect();
        if layout.scope != self.layout.scope
            || layout.version != self.layout.version
            || layout.viewport != self.layout.viewport
            || expected_nodes != actual_nodes
            || expected_groups != actual_groups
            || layout.groups.len() != self.layout.groups.len()
        {
            return Err(ReportError::Destination);
        }
        emit_group_rows(
            &self.rows,
            layout,
            prefix.as_str(),
            "v1_instrument_groups_leaf_repairs_v1",
            report,
        )
    }
}
pub(super) fn emit_group_rows(
    rows: &[Row],
    layout: &GraphLayout,
    prefix: &str,
    policy: &str,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    let groups: BTreeMap<_, _> = layout
        .groups
        .iter()
        .enumerate()
        .map(|(index, group)| (group.id, index))
        .collect();
    for row in rows {
        if row.captured_only && report.captured_pair().is_none() && !report.is_complete_project() {
            continue;
        }
        let action = match row.disposition {
            Disposition::Omitted(reason) => {
                report.omit_interpreted_value(row.source.clone(), reason)?;
                continue;
            }
            Disposition::Unqualified(group, capability) => ReportAction::Unqualified {
                owner: ReportOwner::entity(group),
                capability: CapabilityId::new(capability.into())?,
            },
            _ => {
                let destination = match row.target.as_ref().ok_or(ReportError::Destination)? {
                    Target::LayoutEntity => ReportDestination::entity(layout.id),
                    Target::GroupEntity(group) => ReportDestination::entity(*group),
                    target => {
                        let path = match target {
                            Target::Layout(field) => format!("{prefix}{field}"),
                            Target::Group(id, field) => format!(
                                "{prefix}/groups/{}{field}",
                                groups.get(id).ok_or(ReportError::Destination)?
                            ),
                            _ => return Err(ReportError::Destination),
                        };
                        ReportDestination::SnapshotField {
                            field: SnapshotFieldPath::parse(path)?,
                        }
                    }
                };
                match row.disposition {
                    Disposition::Exact => ReportAction::Exact { destination },
                    Disposition::Normalized(reason) => ReportAction::Normalized {
                        destination,
                        reason,
                        policy: PolicyId::new(policy.into())?,
                        evidence: None,
                    },
                    Disposition::Omitted(_) | Disposition::Unqualified(_, _) => {
                        return Err(ReportError::Destination);
                    }
                }
            }
        };
        report.record_interpreted(row.source.clone(), action)?;
    }
    Ok(())
}
