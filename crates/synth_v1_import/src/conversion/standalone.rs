//! Native-first standalone V1 package construction without a synthetic project.
mod captured;
mod template;
use crate::{
    authoring::{
        copy::legacy_modules::effects::LegacyEffectOrderCount,
        saved_metadata::SavedMetadataTagCount,
    },
    conversion::{
        catalogue::Catalogue,
        graph_parts::{
            GraphConversionError, GraphConversionOutcome, GraphSourceLimits,
            InstrumentGraphTargets, convert_graph_parts,
        },
        project::{
            OutputBindingError, PatchMetadataError, PatchMetadataLimits, PatchSettingsError,
            PatchSettingsLimits, ProjectGroupError, ProjectGroupLimits, ProjectRecordKind,
            ProjectSourceRecord, SourceRecordError, SourceRecordFieldCount,
            bind_standalone_outputs, convert_standalone_groups, convert_standalone_patch_metadata,
            output_source::{SourceOutputError, analyze_source_voice_outputs},
            prepare_standalone_patch_settings,
        },
        report::{
            ConversionReport, Normalization, Omission, PolicyId, ReportAction, ReportBuilder,
            ReportDestination, ReportError, ReportLimits, SnapshotFieldPath,
        },
        source::{ConversionSourceKind, JsonPointer, SourceDocument, StandaloneSourceKind},
    },
};
pub use captured::{
    CapturedPresetLimits, CapturedTemplateLimits, convert_captured_standalone_preset,
    convert_captured_standalone_template,
};
use std::sync::Arc;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::AllocationAuthority,
    document::{
        ChannelMix, ChannelStrip, InstrumentCategory, InstrumentInstance, PatchDefinition,
        PerformanceSettings,
    },
    format::package::ValidatedPackage,
    identity::{AllocationError, AllocationState, ProjectNamespace},
    sampling::{SamplingData, SamplingError},
    standalone::{PackageResources, PackageValidationError, PresetCandidate, PresetContent},
    tuning::TuningSelection,
    values::{LinearGain, ProjectColor},
};
pub use template::*;

/// Caller-owned native creation values. The source controls name, patch metadata,
/// preview octave, graphs, insert order and layout. This is not source-project
/// state. This constructor currently requires inherited tuning and no sidechain;
/// definitions and external references need an explicit resource-binding stage.
#[derive(Debug, Clone)]
pub struct StandalonePresetCreation {
    pub description: String,
    pub category: InstrumentCategory,
    pub color: Option<ProjectColor>,
    pub performance: PerformanceSettings,
    pub mix: ChannelMix,
    pub trim: LinearGain,
    pub output_trim: LinearGain,
}
#[derive(Debug, Clone, Copy)]
pub struct StandalonePresetLimits {
    pub fields: SourceRecordFieldCount,
    pub tags: SavedMetadataTagCount,
    pub graph: GraphSourceLimits,
    pub effect_order: LegacyEffectOrderCount,
    pub groups: ProjectGroupLimits,
    pub report: ReportLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum StandalonePresetError {
    #[error(transparent)]
    Library(#[from] super::sample_library::LibraryConversionError),
    #[error(transparent)]
    Sampler(#[from] super::sampler::SamplerError),
    #[error("conversion requires an explicitly admitted standalone V1 Patch root")]
    Source,
    #[error(
        "standalone preset creation needs an explicit resource stage for tuning definitions or sidechains"
    )]
    CreationReferences,
    #[error("source sampler requires explicit sample-resource preparation")]
    MissingSamplerResources,
    #[error("source patch has no retainable native graph topology")]
    Topology,
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error(transparent)]
    Metadata(#[from] PatchMetadataError),
    #[error(transparent)]
    Settings(#[from] PatchSettingsError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Outputs(#[from] OutputBindingError),
    #[error(transparent)]
    OutputSource(#[from] SourceOutputError),
    #[error(transparent)]
    Groups(#[from] ProjectGroupError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Sampling(#[from] SamplingError),
    #[error(transparent)]
    Validation(#[from] PackageValidationError),
    #[error(transparent)]
    Report(#[from] ReportError),
}
/// An actual validated package and a source-qualified conversion report. Neither
/// grants publication, file, runtime, project-owner or source-context authority.
#[must_use]
pub struct ConvertedStandalonePreset {
    pub package: ValidatedPackage,
    pub report: ConversionReport,
}
/// One unpublished batch mints every destination ID. The caller supplies the
/// namespace; source bytes never substitute for a namespace reservation. A named
/// refusal returns no fabricated empty package. Sampler resources remain explicit.
pub fn convert_standalone_preset(
    source: Arc<SourceDocument>,
    namespace: ProjectNamespace,
    creation: StandalonePresetCreation,
    catalogue: &Catalogue,
    limits: StandalonePresetLimits,
) -> Result<ConvertedStandalonePreset, StandalonePresetError> {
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
    let mut allocation = authority.begin();
    let instrument_id = allocation.allocate()?;
    let patch_id = allocation.allocate()?;
    let channel_id = allocation.allocate()?;
    let targets = InstrumentGraphTargets::new(allocation.allocate()?, allocation.allocate()?)?;
    let metadata = convert_standalone_patch_metadata(
        source.clone(),
        PatchMetadataLimits {
            fields: limits.fields,
            tags: limits.tags,
        },
    )?;
    let conversion = convert_graph_parts(
        source.clone(),
        JsonPointer::root(),
        targets,
        catalogue,
        allocation,
        limits.graph,
    )
    .map_err(|error| match error {
        GraphConversionError::PendingKind(synth_core::ModuleType::Sampler) => {
            StandalonePresetError::MissingSamplerResources
        }
        other => StandalonePresetError::Graph(other),
    })?;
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
                allocation: groups.allocation.candidate_snapshot(&authority)?,
                sampling: SamplingData::new(vec![], vec![])?,
                tunings: vec![],
            },
            source_context: None,
            content: PresetContent::Instrument(Box::new(instrument)),
            layouts: vec![layout],
        }
        .validate(CanonicalAssets::default())?,
    ));
    let mut report =
        ReportBuilder::new_standalone(source.clone(), &package, catalogue, limits.report)?;
    metadata.emit_report(&mut report)?;
    settings.emit_report(&mut report)?;
    trace.emit_report(&mut report)?;
    groups.converted.emit_report(&mut report)?;
    outputs.emit_report(&mut report)?;
    emit_creation_inputs(&source, &mut report)?;
    emit_empty_graph_pools(&source, &mut report)?;
    let record = ProjectSourceRecord::capture(
        source.clone(),
        JsonPointer::root(),
        ProjectRecordKind::Patch,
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
    let report = report.finish()?;
    Ok(ConvertedStandalonePreset { package, report })
}
fn emit_creation_inputs(
    source: &Arc<SourceDocument>,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    let source_name = JsonPointer::root().member("name");
    let valid_name = source
        .value(&source_name)
        .is_some_and(|raw| serde_json::from_str::<String>(raw).is_ok());
    let destination = ReportDestination::SnapshotField {
        field: SnapshotFieldPath::parse("/content/instrument/name".into())?,
    };
    report.record(
        source_name,
        if valid_name {
            ReportAction::Exact { destination }
        } else {
            ReportAction::Normalized {
                destination,
                reason: Normalization::NativeDefault,
                policy: PolicyId::new("v1_standalone_patch_name_v1".into())?,
                evidence: None,
            }
        },
    )?;
    for field in [
        "/description",
        "/category",
        "/color",
        "/trim",
        "/patch/output_trim",
        "/channel/mix/volume",
        "/channel/mix/pan",
        "/channel/mix/mute",
        "/performance/midi_channel",
        "/performance/key_range",
        "/performance/transpose",
        "/performance/max_voices",
        "/performance/allocation_mode",
        "/performance/stealing_strategy",
        "/performance/oversampling",
        "/performance/unison_detune",
        "/performance/unison_spread",
        "/performance/velocity_amp_sensitivity",
        "/performance/velocity_filter_sensitivity",
        "/performance/tuning",
        "/performance/glide_override",
        "/performance/sidechain",
    ] {
        report.record(
            JsonPointer::root(),
            ReportAction::Normalized {
                destination: ReportDestination::SnapshotField {
                    field: SnapshotFieldPath::parse(format!("/content/instrument{field}"))?,
                },
                reason: Normalization::NativeDefault,
                policy: PolicyId::new(
                    "v1_standalone_explicit_instrument_creation_inputs_v1".into(),
                )?,
                evidence: None,
            },
        )?;
    }
    Ok(())
}

/// Empty pools are source leaves too. Record both actual graph projections;
/// the graph trace has already checked their full contents against this source.
fn emit_empty_graph_pools(
    source: &SourceDocument,
    report: &mut ReportBuilder<'_>,
) -> Result<(), ReportError> {
    for (pool, field) in [("modules", "nodes"), ("connections", "edges")] {
        let path = JsonPointer::root().member(pool);
        let empty = source.value(&path).is_some_and(empty_source_array);
        if empty {
            for graph in ["patch/graph", "channel/inserts"] {
                report.record(
                    path.clone(),
                    ReportAction::Exact {
                        destination: ReportDestination::SnapshotField {
                            field: SnapshotFieldPath::parse(format!(
                                "/content/instrument/{graph}/{field}"
                            ))?,
                        },
                    },
                )?;
            }
        }
    }
    Ok(())
}

fn empty_source_array(raw: &str) -> bool {
    raw.strip_prefix('[')
        .and_then(|raw| raw.strip_suffix(']'))
        .is_some_and(|inner| inner.trim().is_empty())
}
