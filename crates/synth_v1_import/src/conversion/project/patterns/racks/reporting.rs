use super::*;
impl Rack {
    pub(in crate::conversion::project::patterns) fn emit_report(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<(), ReportError> {
        let native = report.candidate()?.data();
        let index = native
            .note_graphs
            .iter()
            .position(|graph| graph.id == self.graph.id)
            .ok_or(ReportError::Destination)?;
        if native.note_graphs.get(index) != Some(&self.graph) {
            return Err(ReportError::Destination);
        }
        let layout = native
            .editor
            .layouts
            .iter()
            .position(|layout| layout.id == self.layout.id)
            .ok_or(ReportError::Destination)?;
        if native.editor.layouts.get(layout) != Some(&self.layout) {
            return Err(ReportError::Destination);
        }
        let projection = |path: String, policy: &str| -> Result<ReportAction, ReportError> {
            Ok(ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(path)?,
                },
                reason: Normalization::SourceType,
                policy: PolicyId::new(policy.into())?,
                evidence: None,
            })
        };
        report.record(
            self.source.clone(),
            projection(
                format!("/note_graphs/{index}"),
                "v1_retired_rack_structural_graph_projection_v1",
            )?,
        )?;
        report.record(
            self.source.clone(),
            projection(
                format!("/editor/layouts/{layout}"),
                "v1_retired_rack_generated_layout_v1",
            )?,
        )?;
        let humanize = self.graph.nodes.iter().any(|node| {
            matches!(
                node.config,
                synth_project_v2::note_grid::NoteGridConfig::Humanize { .. }
            )
        });
        let random_arp=self.graph.nodes.iter().any(|node|matches!(&node.config,synth_project_v2::note_grid::NoteGridConfig::Arpeggiator(arp) if arp.mode==synth_project_v2::note_grid::ArpMode::Random));
        let missing_seed = report.candidate()?.data().seed.is_none();
        for (affected, capability) in [
            (true, "v1_retired_rack_execution_not_qualified"),
            (humanize, "v1_rack_humanize_host_salt_not_applied"),
            (random_arp, "v1_rack_random_arp_reseed_law_not_applied"),
            (
                missing_seed && (humanize || random_arp),
                "native_seeded_rack_without_project_seed_not_executable",
            ),
        ] {
            if affected {
                report.record(
                    self.source.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(self.graph.id),
                        capability: CapabilityId::new(capability.into())?,
                    },
                )?;
            }
        }
        for row in self.rows {
            if matches!(row, Row::Unqualified(..) | Row::Capability(..)) {
                return Err(ReportError::Destination);
            }
            row.emit(&format!("/note_graphs/{index}"), report)?;
        }
        Ok(())
    }
}
