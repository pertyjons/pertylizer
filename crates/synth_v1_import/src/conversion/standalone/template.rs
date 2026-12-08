//! A real unhosted template, with no instrument or source-project wrapper.
use crate::{
    authoring::saved_metadata::SavedMetadataTagCount,
    conversion::{
        catalogue::Catalogue,
        graph_parts::{
            GraphConversionError, GraphConversionOutcome, GraphSourceLimits, convert_unhosted_graph,
        },
        project::{
            ProjectExposedPortCount, ProjectGroupError, ProjectRecordKind, ProjectSourceRecord,
            SourceRecordError, SourceRecordFieldCount, TemplateMetadataError,
            convert_unhosted_interfaces, convert_unhosted_template_metadata,
        },
        report::{
            CapabilityId, ConversionReport, Normalization, Omission, PolicyId, ReportAction,
            ReportBuilder, ReportDestination, ReportError, ReportLimits, ReportOwner,
            SnapshotFieldPath,
        },
        source::{ConversionSourceKind, JsonPointer, SourceDocument, StandaloneSourceKind},
    },
};
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::AllocationAuthority,
    editor::{CanvasPosition, EditorLayoutScope, EditorLayoutVersion, GraphLayout, ModuleGroup},
    format::package::ValidatedPackage,
    identity::{AllocationError, AllocationState, ProjectNamespace},
    sampling::{SamplingData, SamplingError},
    standalone::{PackageResources, PackageValidationError, TemplateCandidate, TemplateOrigin},
};
#[derive(Debug, Clone, Copy)]
pub struct StandaloneTemplateCreation {
    pub position: CanvasPosition,
    pub collapsed: bool,
}
#[derive(Debug, Clone, Copy)]
pub struct StandaloneTemplateLimits {
    pub fields: SourceRecordFieldCount,
    pub tags: SavedMetadataTagCount,
    pub graph: GraphSourceLimits,
    pub ports: ProjectExposedPortCount,
    pub report: ReportLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum StandaloneTemplateError {
    #[error(transparent)]
    Library(#[from] crate::conversion::sample_library::LibraryConversionError),
    #[error(transparent)]
    Sampler(#[from] crate::conversion::sampler::SamplerError),
    #[error("template conversion requires an actual standalone GroupTemplate root")]
    Source,
    #[error("an empty source template has no native group to construct")]
    EmptySource,
    #[error("no supported source module remains for a native template")]
    NoRetainedModules,
    #[error("source template graph topology is unavailable")]
    Topology,
    #[error("source template sampler requires explicit sample-resource preparation")]
    MissingSamplerResources,
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Metadata(#[from] TemplateMetadataError),
    #[error(transparent)]
    Interfaces(#[from] ProjectGroupError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Sampling(#[from] SamplingError),
    #[error(transparent)]
    Validation(#[from] PackageValidationError),
    #[error(transparent)]
    Report(#[from] ReportError),
}
#[must_use]
pub struct ConvertedStandaloneTemplate {
    pub package: ValidatedPackage,
    pub report: ConversionReport,
}
/// Native-first patch-load module/address/parameter/topology law, explicitly
/// qualified against GUI insertion. The caller owns namespace freshness and the
/// two layout creation inputs. No graph role, output or effect order is inferred.
pub fn convert_standalone_template(
    source: Arc<SourceDocument>,
    namespace: ProjectNamespace,
    creation: StandaloneTemplateCreation,
    catalogue: &Catalogue,
    limits: StandaloneTemplateLimits,
) -> Result<ConvertedStandaloneTemplate, StandaloneTemplateError> {
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::GroupTemplate) {
        return Err(StandaloneTemplateError::Source);
    }
    if source
        .value(&JsonPointer::root().member("modules"))
        .is_some_and(super::empty_source_array)
    {
        return Err(StandaloneTemplateError::EmptySource);
    }
    let metadata = convert_unhosted_template_metadata(source.clone(), limits.fields, limits.tags)?;
    let authority = AllocationAuthority::open(AllocationState::new(namespace));
    let mut allocation = authority.begin();
    let graph_id = allocation.allocate()?;
    let group_id = allocation.allocate()?;
    let layout_id = allocation.allocate()?;
    let converted = convert_unhosted_graph(
        source.clone(),
        graph_id,
        catalogue,
        allocation,
        limits.graph,
    )
    .map_err(|error| match error {
        GraphConversionError::PendingKind(synth_core::ModuleType::Sampler) => {
            StandaloneTemplateError::MissingSamplerResources
        }
        other => StandaloneTemplateError::Graph(other),
    })?;
    let GraphConversionOutcome::Retained { parts, trace } = converted.outcome else {
        return Err(StandaloneTemplateError::Topology);
    };
    if parts.graph.nodes.is_empty() {
        return Err(StandaloneTemplateError::NoRetainedModules);
    }
    let interfaces = convert_unhosted_interfaces(
        source.clone(),
        catalogue,
        &parts,
        group_id,
        limits.fields,
        limits.ports,
    )?;
    let members = parts.graph.nodes.iter().map(|node| node.id).collect();
    let group = ModuleGroup {
        id: group_id,
        name: metadata.metadata().name.clone(),
        color: metadata.metadata().color,
        position: creation.position,
        collapsed: creation.collapsed,
        members,
        inputs: interfaces.inputs.clone(),
        outputs: interfaces.outputs.clone(),
    };
    let package = ValidatedPackage::Template(Box::new(
        TemplateCandidate {
            resources: PackageResources {
                allocation: converted.allocation.candidate_snapshot(&authority)?,
                sampling: SamplingData::new(Vec::new(), Vec::new())?,
                tunings: Vec::new(),
            },
            source_context: None,
            metadata: metadata.metadata().clone(),
            origin: TemplateOrigin::Unhosted {},
            graph: parts.graph,
            layout: GraphLayout {
                version: EditorLayoutVersion,
                id: layout_id,
                scope: EditorLayoutScope::Graph { graph: graph_id },
                nodes: parts.positions,
                groups: vec![group],
                viewport: None,
            },
        }
        .validate(CanonicalAssets::default())?,
    ));
    let mut report =
        ReportBuilder::new_standalone(source.clone(), &package, catalogue, limits.report)?;
    metadata.emit_report(&mut report)?;
    trace.emit_report(&mut report)?;
    interfaces.emit_report(&mut report)?;
    emit_layout_creation(&source, &mut report)?;
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::GroupTemplate,
        limits.fields,
    )?;
    for path in record.unknown_fields() {
        report.record(
            path.clone(),
            ReportAction::Omitted {
                reason: Omission::UnknownField,
            },
        )?;
    }
    if source
        .value(&JsonPointer::root().member("connections"))
        .is_some_and(super::empty_source_array)
    {
        report.record(
            JsonPointer::root().member("connections"),
            ReportAction::Exact {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse("/graph/edges".into())?,
                },
            },
        )?;
    }
    report.record(
        JsonPointer::root().member("modules"),
        ReportAction::Normalized {
            destination: ReportDestination::SnapshotField {
                field: SnapshotFieldPath::parse("/layout/groups/0/members".into())?,
            },
            reason: Normalization::SourceSetter,
            policy: PolicyId::new("v1_unhosted_retained_module_group_v1".into())?,
            evidence: None,
        },
    )?;
    report.record(
        JsonPointer::root(),
        ReportAction::Unqualified {
            owner: ReportOwner::Document,
            capability: CapabilityId::new(
                "v1_unhosted_native_first_patch_load_law_not_gui_insertion".into(),
            )?,
        },
    )?;
    let report = report.finish()?;
    Ok(ConvertedStandaloneTemplate { package, report })
}
pub(super) fn emit_layout_creation(
    source: &Arc<SourceDocument>,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    if !report.binds_source(source) {
        return Err(ReportError::Source);
    }
    for (field, reason) in [
        ("/origin", Normalization::NativeDefault),
        ("/graph/output", Normalization::NativeAbsence),
        ("/layout/viewport", Normalization::NativeAbsence),
        ("/layout/groups/0/position/x", Normalization::NativeDefault),
        ("/layout/groups/0/position/y", Normalization::NativeDefault),
        ("/layout/groups/0/collapsed", Normalization::NativeDefault),
    ] {
        report.record(
            JsonPointer::root(),
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(field.into())?,
                },
                reason,
                policy: PolicyId::new("v1_unhosted_explicit_layout_creation_inputs_v1".into())?,
                evidence: None,
            },
        )?;
    }
    Ok(())
}
