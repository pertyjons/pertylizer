//! Complete captured standalone producers; no successful result without its report.
use super::*;
use crate::{
    conversion::{
        graph_parts::{convert_standalone_patch_graphs, convert_standalone_template_graph},
        project::{convert_unhosted_interfaces, convert_unhosted_template_metadata},
        report::{CapabilityId, CapturedOrigin, CapturedStage, ReportOwner},
        sample_library::{LibraryLimits, convert_sample_library},
        sampler::{SamplerResourceLimits, prepare_sampler_resources},
        source::StandaloneSamplerCapture,
    },
    editor::{EditorLayoutScope, EditorLayoutVersion, GraphLayout, ModuleGroup},
    standalone::{TemplateCandidate, TemplateOrigin},
};
#[derive(Debug, Clone, Copy)]
pub struct CapturedPresetLimits {
    pub owner: StandalonePresetLimits,
    pub library: LibraryLimits,
    pub sampler: SamplerResourceLimits,
}
#[derive(Debug, Clone, Copy)]
pub struct CapturedTemplateLimits {
    pub owner: StandaloneTemplateLimits,
    pub library: LibraryLimits,
    pub sampler: SamplerResourceLimits,
}
fn source_stage<'a>(
    report: &mut ReportBuilder<'a>,
    origin: CapturedOrigin,
    stage: CapturedStage,
    emit: impl FnOnce(&mut ReportBuilder<'a>) -> Result<(), ReportError>,
) -> Result<(), ReportError> {
    report.with_captured_origin(origin, emit)?;
    report.complete_captured_stage(stage)
}
fn emit_unknown_root(
    source: &Arc<SourceDocument>,
    kind: ProjectRecordKind,
    fields: SourceRecordFieldCount,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    let record =
        ProjectSourceRecord::capture(Arc::clone(source), JsonPointer::root(), kind, fields)
            .map_err(|_| ReportError::Source)?;
    report.with_captured_origin(CapturedOrigin::Metadata, |report| {
        for path in record.unknown_fields() {
            report.record_interpreted(
                path.clone(),
                ReportAction::Omitted {
                    reason: Omission::UnknownField,
                },
            )?;
        }
        Ok(())
    })
}
/// Convert the real Patch and its deliberately selected export into one package
/// plus a mandatory version 2 captured report. Namespace freshness belongs to
/// the caller; neither output grants file, runtime or publication authority.
pub fn convert_captured_standalone_preset(
    capture: Arc<StandaloneSamplerCapture>,
    namespace: ProjectNamespace,
    creation: StandalonePresetCreation,
    catalogue: &Catalogue,
    resource_limits: CapturedPresetLimits,
) -> Result<ConvertedStandalonePreset, StandalonePresetError> {
    let limits = resource_limits.owner;
    let source = Arc::clone(capture.source().primary());
    if source.kind() != ConversionSourceKind::Standalone(StandaloneSourceKind::Patch) {
        return Err(StandalonePresetError::Source);
    }
    if !matches!(
        creation.performance.tuning,
        TuningSelection::ProjectDefault {}
    ) || creation.performance.sidechain.is_some()
    {
        return Err(StandalonePresetError::CreationReferences);
    }
    let authority = AllocationAuthority::open(AllocationState::new(namespace));
    let mut library = prepare_sampler_resources(
        convert_sample_library(
            Arc::clone(capture.library_export()),
            authority.begin(),
            namespace,
            catalogue,
            resource_limits.library,
        )?,
        resource_limits.sampler,
    )?;
    let mut allocation = library.allocation;
    let instrument_id = allocation.allocate()?;
    let patch_id = allocation.allocate()?;
    let channel_id = allocation.allocate()?;
    let metadata = convert_standalone_patch_metadata(
        source.clone(),
        PatchMetadataLimits {
            fields: limits.fields,
            tags: limits.tags,
        },
    )?;
    let conversion = convert_standalone_patch_graphs(
        Arc::clone(&capture),
        Arc::clone(&library.bindings),
        catalogue,
        allocation,
        &authority,
        limits.graph,
    )?;
    let GraphConversionOutcome::Retained { parts, trace } = conversion.outcome else {
        return Err(StandalonePresetError::Topology);
    };
    let settings = prepare_standalone_patch_settings(
        source.clone(),
        PatchSettingsLimits {
            fields: limits.fields,
            order: limits.effect_order,
        },
    )?
    .bind_graph(&parts)?;
    let outputs = bind_standalone_outputs(
        analyze_source_voice_outputs(source.clone(), JsonPointer::root(), limits.graph)?,
        catalogue,
        &parts,
    )?;
    let groups = convert_standalone_groups(
        source.clone(),
        instrument_id,
        catalogue,
        limits.groups,
        &parts,
        conversion.allocation,
    )?;
    let layout = groups.converted.layout().clone();
    library.allocation = groups.allocation;
    let (sampling, assets) = conversion
        .samplers
        .project_resources(&library, trace.standalone_sampler_nodes(), &authority)?
        .into_parts();
    let mut performance = creation.performance;
    performance.preview_octave = settings.preview_octave();
    let mut instrument = InstrumentInstance {
        id: instrument_id,
        name: metadata.metadata().name.clone(),
        description: creation.description,
        category: creation.category,
        color: creation.color,
        performance,
        trim: creation.trim,
        patch: PatchDefinition {
            id: patch_id,
            metadata: metadata.metadata().clone(),
            graph: parts.voice,
            output_trim: creation.output_trim,
        },
        channel: ChannelStrip {
            id: channel_id,
            mix: creation.mix,
            inserts: parts.effects,
            insert_order: settings.insert_order().to_vec(),
        },
    };
    outputs.apply_to(&mut instrument)?;
    let package = ValidatedPackage::Preset(Box::new(
        PresetCandidate {
            resources: PackageResources {
                allocation: library.allocation.candidate_snapshot(&authority)?,
                sampling,
                tunings: vec![],
            },
            source_context: None,
            content: PresetContent::Instrument(Box::new(instrument)),
            layouts: vec![layout],
        }
        .validate(assets)?,
    ));
    let mut report = ReportBuilder::new_captured_standalone(
        Arc::clone(&capture),
        &package,
        catalogue,
        limits.report,
    )?;
    library.library_trace.emit_captured_report(&mut report)?;
    source_stage(
        &mut report,
        CapturedOrigin::Metadata,
        CapturedStage::Metadata,
        |report| metadata.emit_report(report),
    )?;
    source_stage(
        &mut report,
        CapturedOrigin::Settings,
        CapturedStage::Settings,
        |report| settings.emit_report(report),
    )?;
    trace.emit_captured_report(&mut report)?;
    source_stage(
        &mut report,
        CapturedOrigin::Groups,
        CapturedStage::Groups,
        |report| groups.converted.emit_report(report),
    )?;
    source_stage(
        &mut report,
        CapturedOrigin::Outputs,
        CapturedStage::Outputs,
        |report| outputs.emit_report(report),
    )?;
    source_stage(
        &mut report,
        CapturedOrigin::Creation,
        CapturedStage::Creation,
        |report| {
            emit_creation_inputs(&source, report)?;
            report.with_captured_origin(CapturedOrigin::Graph, |report| {
                emit_empty_graph_pools(&source, report)
            })?;
            emit_unknown_root(&source, ProjectRecordKind::Patch, limits.fields, report)
        },
    )?;
    let report = report.finish()?;
    Ok(ConvertedStandalonePreset { package, report })
}

/// Convert a real GroupTemplate with the same checked resource/report pipeline.
pub fn convert_captured_standalone_template(
    capture: Arc<StandaloneSamplerCapture>,
    namespace: ProjectNamespace,
    creation: StandaloneTemplateCreation,
    catalogue: &Catalogue,
    resource_limits: CapturedTemplateLimits,
) -> Result<ConvertedStandaloneTemplate, StandaloneTemplateError> {
    let limits = resource_limits.owner;
    let source = Arc::clone(capture.source().primary());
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
    let mut library = prepare_sampler_resources(
        convert_sample_library(
            Arc::clone(capture.library_export()),
            authority.begin(),
            namespace,
            catalogue,
            resource_limits.library,
        )?,
        resource_limits.sampler,
    )?;
    let mut allocation = library.allocation;
    let group_id = allocation.allocate()?;
    let layout_id = allocation.allocate()?;
    let converted = convert_standalone_template_graph(
        Arc::clone(&capture),
        Arc::clone(&library.bindings),
        catalogue,
        allocation,
        &authority,
        limits.graph,
    )?;
    let graph_id = converted.samplers.graph();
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
    library.allocation = converted.allocation;
    let (sampling, assets) = converted
        .samplers
        .project_resources(&library, trace.standalone_sampler_nodes(), &authority)?
        .into_parts();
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
                allocation: library.allocation.candidate_snapshot(&authority)?,
                sampling,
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
        .validate(assets)?,
    ));
    let mut report = ReportBuilder::new_captured_standalone(
        Arc::clone(&capture),
        &package,
        catalogue,
        limits.report,
    )?;
    library.library_trace.emit_captured_report(&mut report)?;
    source_stage(
        &mut report,
        CapturedOrigin::Metadata,
        CapturedStage::Metadata,
        |report| metadata.emit_report(report),
    )?;
    trace.emit_captured_report(&mut report)?;
    source_stage(
        &mut report,
        CapturedOrigin::Interfaces,
        CapturedStage::Interfaces,
        |report| interfaces.emit_report(report),
    )?;
    source_stage(
        &mut report,
        CapturedOrigin::Creation,
        CapturedStage::Creation,
        |report| {
            template::emit_layout_creation(&source, report)?;
            emit_unknown_root(
                &source,
                ProjectRecordKind::GroupTemplate,
                limits.fields,
                report,
            )?;
            if source
                .value(&JsonPointer::root().member("connections"))
                .is_some_and(empty_source_array)
            {
                report.with_captured_origin(CapturedOrigin::Graph, |report| {
                    report.record_interpreted(
                        JsonPointer::root().member("connections"),
                        ReportAction::Exact {
                            destination: ReportDestination::SnapshotField {
                                field: SnapshotFieldPath::parse("/graph/edges".into())?,
                            },
                        },
                    )
                })?;
            }
            report.record_interpreted(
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
            report.record_interpreted(
                JsonPointer::root(),
                ReportAction::Unqualified {
                    owner: ReportOwner::Document,
                    capability: CapabilityId::new(
                        "v1_unhosted_native_first_patch_load_law_not_gui_insertion".into(),
                    )?,
                },
            )
        },
    )?;
    let report = report.finish()?;
    Ok(ConvertedStandaloneTemplate { package, report })
}
