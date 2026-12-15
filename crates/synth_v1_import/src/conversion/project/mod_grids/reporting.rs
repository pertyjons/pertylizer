use super::*;
impl ProjectModGridsTrace {
    #[cfg(test)]
    pub(in crate::conversion::project) fn remove_empty_projection_for_test(
        &mut self,
        path: &JsonPointer,
    ) {
        for graph in &mut self.graphs {
            graph.rows.retain(|row| {
                !matches!(row,
                Row::Field { origin: FieldOrigin::ProjectProjection, source, .. } if source == path)
            });
        }
    }
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) || !report.binds_catalogue(&self.revision) {
            return Err(ReportError::Source);
        }
        let native = report.candidate()?.data();
        let tracks: Vec<_> = native
            .tracks
            .iter()
            .filter(|t| matches!(t, Track::Instrument(_)))
            .cloned()
            .collect();
        if native.allocation.namespace() != self.namespace
            || native.master.id != self.master
            || native.instruments != self.instruments
            || tracks != self.tracks
            || native
                .mod_grids
                .iter()
                .map(|g| g.data().id)
                .ne(self.graphs.iter().map(|g| g.graph.data().id))
        {
            return Err(ReportError::Destination);
        }
        let expected: BTreeSet<_> = self
            .graphs
            .iter()
            .map(|g| synth_project_v2::identity_table::EntityIdentity::of(g.graph.data().id))
            .collect();
        for identity in report.candidate()?.identity_table()?.identities() {
            if self.source_graphs.contains(&identity.ordinal()) && !expected.contains(&identity) {
                return Err(ReportError::Destination);
            }
        }
        if native
            .editor
            .layouts
            .iter()
            .any(|l| self.reserved.contains(&l.id.ordinal()))
            || native.mod_grids.iter().any(|g| {
                g.data()
                    .nodes
                    .iter()
                    .any(|n| self.reserved.contains(&n.id.ordinal()))
                    || g.data()
                        .edges
                        .iter()
                        .any(|e| self.reserved.contains(&e.id.ordinal()))
            })
        {
            return Err(ReportError::Destination);
        }
        if let Some(empty) = self.empty {
            empty.emit(report, pool_defaults::PoolTarget::ModGrids)?;
        } else if self.graphs.is_empty() {
            report.record(
                self.pool,
                ReportAction::Normalized {
                    destination: ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse("/mod_grids".into())?,
                    },
                    reason: Normalization::SourceType,
                    policy: PolicyId::new("v1_mod_grid_pool_projection_v1".into())?,
                    evidence: None,
                },
            )?;
        } else {
            for graph in &self.graphs {
                report.record(
                    self.pool.clone(),
                    ReportAction::Exact {
                        destination: ReportDestination::entity(graph.graph.data().id),
                    },
                )?;
            }
        }
        emit_rows(self.omitted, "", "", report)?;
        for projection in self.graphs {
            projection.emit(report)?;
        }
        Ok(())
    }
}
fn emit_rows(
    rows: Vec<Row>,
    graph: &str,
    layout: &str,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    for row in rows {
        let (source, action, origin) = match row {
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
            Row::SourceIdentity(path, id) => (
                path,
                ReportAction::Exact {
                    destination: ReportDestination::Entity(id),
                },
                FieldOrigin::Source,
            ),
            Row::CreatedIdentity(path, id) => (
                path,
                ReportAction::Exact {
                    destination: ReportDestination::Entity(id),
                },
                FieldOrigin::DefaultAnchor,
            ),
            Row::Capability(path, id, capability, origin) => (
                path,
                ReportAction::Unqualified {
                    owner: ReportOwner::Entity(id),
                    capability: CapabilityId::new(capability.into())?,
                },
                origin,
            ),
            Row::Field {
                origin,
                source,
                destination,
                reason,
                policy,
            } => {
                let destination = ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(
                        if let Some(suffix) = destination.strip_prefix("@layout") {
                            format!("{layout}{suffix}")
                        } else {
                            format!("{graph}{destination}")
                        },
                    )?,
                };
                (
                    source,
                    match reason {
                        None => ReportAction::Exact { destination },
                        Some(reason) => ReportAction::Normalized {
                            destination,
                            reason,
                            policy: PolicyId::new(policy.into())?,
                            evidence: None,
                        },
                    },
                    origin,
                )
            }
        };
        match origin {
            FieldOrigin::ProjectProjection if !report.is_complete_project() => (),
            FieldOrigin::Source | FieldOrigin::ProjectProjection => {
                report.record_interpreted(source, action)?
            }
            FieldOrigin::DefaultAnchor => report.record(source, action)?,
        }
    }
    Ok(())
}
impl Projection {
    fn emit(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        let native = report.candidate()?.data();
        let graph = native
            .mod_grids
            .iter()
            .position(|g| g.data().id == self.graph.data().id)
            .ok_or(ReportError::Destination)?;
        let layout = native
            .editor
            .layouts
            .iter()
            .position(|l| l.id == self.layout.id)
            .ok_or(ReportError::Destination)?;
        if native.mod_grids[graph] != self.graph || native.editor.layouts[layout] != self.layout {
            return Err(ReportError::Destination);
        }
        let graph = format!("/mod_grids/{graph}");
        let layout = format!("/editor/layouts/{layout}");
        report.record(
            self.source.clone(),
            ReportAction::Exact {
                destination: ReportDestination::entity(self.graph.data().id),
            },
        )?;
        report.record(
            self.source.clone(),
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(layout.clone())?,
                },
                reason: Normalization::SourceType,
                policy: PolicyId::new("v1_mod_grid_owned_layout_v1".into())?,
                evidence: None,
            },
        )?;
        emit_rows(self.rows, &graph, &layout, report)?;
        let retrigger_inputs: std::collections::BTreeSet<_> = self
            .graph
            .data()
            .edges
            .iter()
            .filter(|edge| edge.to.port.as_str() == "retrigger")
            .map(|edge| edge.to.node)
            .collect();
        for (node_id, definition) in self.graph.module_definitions() {
            if matches!(
                definition,
                synth_project_v2::graph::NodeDefinition::Lfo(lfo)
                    if lfo.tempo_sync && lfo.retrigger
            ) && retrigger_inputs.contains(&node_id)
            {
                report.record_interpreted(
                    self.source.clone(),
                    ReportAction::Unqualified {
                        owner: ReportOwner::entity(node_id),
                        capability: CapabilityId::new(
                            crate::authoring::saved_parameters::dsp_differences::DspPlaybackDifference::LfoTempoSyncExternalRetrigger
                                .capability_id()
                                .to_owned(),
                        )?,
                    },
                )?;
            }
        }
        for parameters in self.parameters {
            match parameters {
                ModuleTrace::Scalar(parameters) => parameters.emit_report(report)?,
                ModuleTrace::Sampler(parameters) => parameters.emit_report(report)?,
                ModuleTrace::Matrix(parameters) => parameters.emit_report(report)?,
                ModuleTrace::Script(parameters) => {
                    let index = self
                        .graph
                        .data()
                        .nodes
                        .iter()
                        .position(|node| node.id == parameters.node())
                        .ok_or(ReportError::Destination)?;
                    parameters.emit(
                        report,
                        self.graph.data().id,
                        &format!("{graph}/nodes/{index}/config/module/definition"),
                    )?;
                }
            }
        }
        Ok(())
    }
}
