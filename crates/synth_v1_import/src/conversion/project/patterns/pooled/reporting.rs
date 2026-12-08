use super::*;
impl ProjectNoteGraphsTrace {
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
        if native
            .editor
            .layouts
            .iter()
            .any(|layout| self.reserved.contains(&layout.id.ordinal()))
        {
            return Err(ReportError::Destination);
        }
        let expected: BTreeSet<_> = self.graphs.iter().map(|g| g.graph.id).collect();
        for graph in &native.note_graphs {
            if (self.reserved.contains(&graph.id.ordinal()) && !expected.contains(&graph.id))
                || graph
                    .nodes
                    .iter()
                    .any(|n| self.reserved.contains(&n.id.ordinal()))
                || graph
                    .edges
                    .iter()
                    .any(|e| self.reserved.contains(&e.id.ordinal()))
            {
                return Err(ReportError::Destination);
            }
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::NoteGraphs)?;
        } else {
            report.record(
                self.pool,
                projection(
                    "/note_graphs".into(),
                    "v1_pooled_note_graphs_and_derived_graphs_v1",
                )?,
            )?;
        }
        emit_rows(self.omitted, "", report)?;
        for graph in self.graphs {
            graph.emit(report)?;
        }
        Ok(())
    }
}
fn projection(path: String, policy: &str) -> Result<ReportAction, ReportError> {
    Ok(ReportAction::Normalized {
        destination: ReportDestination::SnapshotField {
            field: SnapshotFieldPath::parse(path)?,
        },
        reason: Normalization::SourceType,
        policy: PolicyId::new(policy.into())?,
        evidence: None,
    })
}
fn emit_rows(
    rows: Vec<Row>,
    prefix: &str,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    for row in rows {
        if matches!(row, Row::Unqualified(..) | Row::Capability(..)) {
            return Err(ReportError::Destination);
        }
        row.emit(prefix, report)?;
    }
    Ok(())
}
impl GraphProjection {
    fn emit(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let native = report.candidate()?.data();
        let index = native
            .note_graphs
            .iter()
            .position(|g| g.id == self.graph.id)
            .ok_or(ReportError::Destination)?;
        if native.note_graphs[index] != self.graph {
            return Err(ReportError::Destination);
        }
        let layout = native
            .editor
            .layouts
            .iter()
            .position(|l| l.id == self.layout.id)
            .ok_or(ReportError::Destination)?;
        if native.editor.layouts[layout] != self.layout {
            return Err(ReportError::Destination);
        }
        let missing_seed = native.seed.is_none();
        report.record(
            self.source.clone(),
            projection(
                format!("/note_graphs/{index}"),
                "v1_pooled_note_graph_structure_v1",
            )?,
        )?;
        report.record(
            self.source.clone(),
            projection(
                format!("/editor/layouts/{layout}"),
                "v1_pooled_note_graph_owned_layout_v1",
            )?,
        )?;
        use synth_project_v2::note_grid::{ArpMode, NoteGridConfig};
        let seeded=self.graph.nodes.iter().any(|node|matches!(&node.config,NoteGridConfig::Humanize {..}|NoteGridConfig::ProbabilityGate {..})||matches!(&node.config,NoteGridConfig::Arpeggiator(arp) if arp.mode==ArpMode::Random));
        for (affected, capability) in [
            (true, "v1_pooled_note_graph_execution_not_qualified"),
            (
                missing_seed && seeded,
                "native_seeded_note_graph_without_project_seed_not_executable",
            ),
            (
                self.graph
                    .nodes
                    .iter()
                    .any(|n| matches!(n.config, NoteGridConfig::Script { .. })),
                "v1_note_script_compilation_and_execution_not_qualified",
            ),
            (
                self.graph.nodes.iter().any(
                    |n| matches!(&n.config,NoteGridConfig::StepLfo {steps,..} if steps.len()>64),
                ),
                "v1_note_step_runtime_cap_not_applied",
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
        emit_rows(self.rows, &format!("/note_graphs/{index}"), report)?;
        emit_rows(
            self.layout_rows,
            &format!("/editor/layouts/{layout}"),
            report,
        )
    }
}
