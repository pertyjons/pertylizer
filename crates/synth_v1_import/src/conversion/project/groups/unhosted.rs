//! Exposed template ports use the same checked field/address/descriptor kernel.
use super::*;
use crate::conversion::{
    graph_parts::UnhostedGraphParts,
    report::{ReportBuilder, ReportError},
};
use synth_project_v2::{
    editor::ExposedPort,
    identity::{GraphId, GroupId},
};
#[derive(Debug)]
pub(crate) struct UnhostedInterfaces {
    source: Arc<SourceDocument>,
    revision: String,
    graph: GraphId,
    group: GroupId,
    pub(crate) inputs: Vec<ExposedPort>,
    pub(crate) outputs: Vec<ExposedPort>,
    rows: Vec<Row>,
}
impl UnhostedInterfaces {
    pub(crate) fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(&self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) || !report.binds_catalogue(&self.revision) {
            return Err(ReportError::Source);
        }
        let native = report.target().unhosted_template()?;
        let [group] = native.layout.groups.as_slice() else {
            return Err(ReportError::Destination);
        };
        if native.graph.id != self.graph
            || group.id != self.group
            || group.inputs != self.inputs
            || group.outputs != self.outputs
        {
            return Err(ReportError::Destination);
        }
        super::reporting::emit_group_rows(
            &self.rows,
            &native.layout,
            "/layout",
            "v1_unhosted_template_interfaces_leaf_repairs_v1",
            report,
        )
    }
}
pub(crate) fn convert_unhosted_interfaces(
    source: Arc<SourceDocument>,
    catalogue: &Catalogue,
    parts: &UnhostedGraphParts,
    group: GroupId,
    fields: SourceRecordFieldCount,
    ports: ProjectExposedPortCount,
) -> Result<UnhostedInterfaces, ProjectGroupError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::GroupTemplate)
        || !parts.bindings.binds_source(&source, &JsonPointer::root())
        || parts.bindings.unhosted_target() != Some(parts.graph.id)
    {
        return Err(ProjectGroupError::Context);
    }
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::GroupTemplate,
        fields,
    )?;
    let inputs = list(&record, "exposed_inputs", ports.get())?;
    let outputs = list(&record, "exposed_outputs", ports.get())?;
    let kept: Vec<_> = parts.graph.nodes.iter().map(|node| node.id).collect();
    let members = kept.iter().copied().collect();
    let context = PortContext {
        source: &source,
        catalogue,
        fields,
    };
    let mut rows = Vec::new();
    let inputs = references::ports(
        &context,
        parts,
        &inputs,
        references::PortTarget {
            group,
            kept: &kept,
            source_members: &members,
            direction: PortDirection::Input,
        },
        &mut rows,
    )?;
    let outputs = references::ports(
        &context,
        parts,
        &outputs,
        references::PortTarget {
            group,
            kept: &kept,
            source_members: &members,
            direction: PortDirection::Output,
        },
        &mut rows,
    )?;
    Ok(UnhostedInterfaces {
        source,
        revision: catalogue.source_revision().into(),
        graph: parts.graph.id,
        group,
        inputs,
        outputs,
        rows,
    })
}
