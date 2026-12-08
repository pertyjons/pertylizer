//! Assemble private instrument owners before whole-project reference binding.
use super::*;
use crate::{
    authoring::{
        copy::legacy_modules::effects::LegacyEffectOrderCount,
        saved_metadata::SavedMetadataTagCount,
    },
    conversion::{
        catalogue::Catalogue,
        graph_parts::{
            GraphBindings, GraphConversion, GraphConversionError, GraphConversionOutcome,
            GraphSourceLimits, GraphTrace, convert_graph_parts,
            convert_graph_parts_with_sampler_resources,
        },
        report::{
            Normalization, Omission, PolicyId, ReportAction, ReportBuilder, ReportDestination,
            ReportError, SnapshotFieldPath,
        },
        sampler::SamplerMapBindings,
        source::{JsonPointer, SourceDocument},
    },
};
use std::sync::Arc;
use synth_core::InstrumentId as LegacyInstrumentId;
use synth_project_v2::{
    authoring::{AllocationAuthority, AllocationBatch},
    document::{ChannelStrip, InstrumentInstance, PatchDefinition, PerformanceSettings},
    editor::GraphLayout,
    identity_table::EntityIdentity,
    tuning::TuningSelection,
    values::{LinearGain, ValueError},
};
#[derive(Debug, Clone, Copy)]
pub struct InstrumentPreparationLimits {
    pub fields: SourceRecordFieldCount,
    pub tags: SavedMetadataTagCount,
    pub graph: GraphSourceLimits,
    pub effect_order: LegacyEffectOrderCount,
    pub groups: ProjectGroupLimits,
}
#[derive(Debug)]
pub struct InstrumentPreparationContext<'a> {
    pub owners: &'a ReservedProjectOwners,
    pub authority: &'a AllocationAuthority,
    pub catalogue: &'a Catalogue,
    pub source_id: LegacyInstrumentId,
    pub resources: Option<Arc<SamplerMapBindings>>,
    pub limits: InstrumentPreparationLimits,
}
#[derive(Debug, thiserror::Error)]
pub enum InstrumentPreparationError {
    #[error(transparent)]
    Reservation(#[from] ProjectReservationError),
    #[error(transparent)]
    Record(#[from] SourceRecordError),
    #[error(transparent)]
    Graph(#[from] GraphConversionError),
    #[error(transparent)]
    Controls(#[from] InstrumentControlsError),
    #[error(transparent)]
    Metadata(#[from] PatchMetadataError),
    #[error(transparent)]
    Settings(#[from] PatchSettingsError),
    #[error(transparent)]
    Output(#[from] OutputBindingError),
    #[error(transparent)]
    OutputSource(#[from] output_source::SourceOutputError),
    #[error(transparent)]
    Groups(#[from] ProjectGroupError),
    #[error(transparent)]
    Value(#[from] ValueError),
    #[error("instrument source, reservation or Sampler resource context differs")]
    Context,
    #[error("retained Sampler requires prepared resources from this source capture")]
    MissingSamplerResources,
}
/// Sidechain references are deliberately unbound until every retained owner is
/// constructed. The project constructor must run the project sidechain pass.
#[derive(Debug)]
#[must_use]
pub struct PreparedProjectInstrument {
    pub instrument: InstrumentInstance,
    pub layout: GraphLayout,
    pub bindings: GraphBindings,
}
#[derive(Debug)]
#[must_use]
pub enum InstrumentPreparationOutcome {
    Retained {
        prepared: Box<PreparedProjectInstrument>,
        trace: Box<InstrumentPreparationTrace>,
    },
    Omitted {
        trace: Box<OmittedInstrumentTrace>,
    },
}
#[derive(Debug)]
#[must_use]
pub struct InstrumentPreparation {
    pub outcome: InstrumentPreparationOutcome,
    pub allocation: AllocationBatch,
}
#[derive(Debug)]
#[must_use]
pub struct OmittedInstrumentTrace {
    source: Arc<SourceDocument>,
    path: JsonPointer,
    owner: ReservedInstrumentOwner,
    graph: Option<GraphTrace>,
}
impl OmittedInstrumentTrace {
    pub fn emit_report(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(self, report: &mut ReportBuilder<'_>) -> Result<(), ReportError> {
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let table = report
            .candidate()?
            .identity_table()
            .map_err(|_| ReportError::Destination)?;
        let reserved = [
            EntityIdentity::of(self.owner.instrument()),
            EntityIdentity::of(self.owner.patch()),
            EntityIdentity::of(self.owner.channel()),
            EntityIdentity::of(self.owner.graphs().voice()),
            EntityIdentity::of(self.owner.graphs().effects()),
        ];
        if table.identities().any(|entity| reserved.contains(&entity)) {
            return Err(ReportError::Destination);
        }
        report.omit_interpreted_value(self.path, Omission::InvalidTopology)?;
        if let Some(graph) = self.graph {
            graph.emit_report(report)?;
        }
        Ok(())
    }
}
#[derive(Debug)]
#[must_use]
pub struct InstrumentPreparationTrace {
    source: Arc<SourceDocument>,
    path: JsonPointer,
    owner: ReservedInstrumentOwner,
    controls: ConvertedInstrumentControls,
    metadata: ConvertedPatchMetadata,
    settings: ConvertedPatchSettings,
    graph: GraphTrace,
    groups: ConvertedInstrumentGroups,
    outputs: ConvertedInstrumentOutputs,
    unknown: Vec<JsonPointer>,
}
impl InstrumentPreparationTrace {
    /// Return the data-only selector receipt for the final project result.
    /// Completion of this component never substitutes for the sidechain pass.
    pub fn emit_report(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<ConvertedInstrumentOutputs, ReportError> {
        self.emit_checked(report)
            .map_err(|error| report.reject(error))
    }
    fn emit_checked(
        self,
        report: &mut ReportBuilder<'_>,
    ) -> Result<ConvertedInstrumentOutputs, ReportError> {
        if report.version() < 4 {
            return Err(ReportError::Version);
        }
        if !report.binds_source(&self.source) {
            return Err(ReportError::Source);
        }
        let (index, instrument) = report
            .candidate()?
            .data()
            .instruments
            .iter()
            .enumerate()
            .find(|(_, instrument)| instrument.id == self.owner.instrument())
            .ok_or(ReportError::Destination)?;
        let unity = LinearGain::try_from(synth_core_v2::Gain::UNITY)
            .map_err(|_| ReportError::Destination)?;
        if instrument.trim != unity
            || instrument.patch.output_trim != unity
            || instrument.performance.tuning != (TuningSelection::ProjectDefault {})
            || instrument.performance.glide_override.is_some()
        {
            return Err(ReportError::Destination);
        }
        for field in [
            "/trim",
            "/patch/output_trim",
            "/performance/tuning",
            "/performance/glide_override",
        ] {
            report.record(
                self.path.clone(),
                ReportAction::Normalized {
                    destination: ReportDestination::SnapshotField {
                        field: SnapshotFieldPath::parse(format!("/instruments/{index}{field}"))?,
                    },
                    reason: if field == "/performance/glide_override" {
                        Normalization::NativeAbsence
                    } else {
                        Normalization::NativeDefault
                    },
                    policy: PolicyId::new("v1_instrument_native_owner_defaults_v1".into())?,
                    evidence: None,
                },
            )?;
        }
        report.record_interpreted(
            graph_field_path(
                &self.source,
                &self.path,
                ProjectRecordKind::Instrument,
                "id",
            ),
            ReportAction::Exact {
                destination: ReportDestination::entity(self.owner.instrument()),
            },
        )?;
        for path in self.unknown {
            report.omit_interpreted_value(path, Omission::UnknownField)?;
        }
        self.controls.emit_report(report)?;
        self.metadata.emit_report(report)?;
        self.settings.emit_report(report)?;
        self.graph.emit_report(report)?;
        self.groups.emit_report(report)?;
        self.outputs.emit_report(report)?;
        Ok(self.outputs)
    }
}
/// Required topology failure omits this owner and returns the original batch.
/// All other failures abort preparation without committing the authority floor.
pub fn prepare_project_instrument(
    context: InstrumentPreparationContext<'_>,
    allocation: AllocationBatch,
) -> Result<InstrumentPreparation, InstrumentPreparationError> {
    let source = context.owners.census().source();
    let key = ProjectOwnerKey::Instrument(context.source_id);
    let ReservedOwnerResolution::Reserved(ReservedProjectOwner::Instrument(owner)) = context
        .owners
        .resolve(source, &allocation, context.authority, key)?
    else {
        return Err(InstrumentPreparationError::Context);
    };
    let owner = *owner;
    let ProjectOwnerResolution::Unique(path) = context
        .owners
        .census()
        .resolve(source, key)
        .map_err(ProjectReservationError::from)?
    else {
        return Err(InstrumentPreparationError::Context);
    };
    let record = ProjectSourceRecord::capture(
        source.clone(),
        path.clone(),
        ProjectRecordKind::Instrument,
        context.limits.fields,
    )?;
    let patch_path = graph_field_path(source, path, ProjectRecordKind::Instrument, "patch");
    if context.resources.as_ref().is_some_and(|resources| {
        !Arc::ptr_eq(resources.capture().primary(), source)
            || !resources.binds_allocation(&allocation)
    }) {
        return Err(InstrumentPreparationError::Context);
    }
    let GraphConversion {
        outcome,
        allocation,
    } = match context.resources {
        Some(resources) => convert_graph_parts_with_sampler_resources(
            patch_path.clone(),
            owner.graphs(),
            context.catalogue,
            allocation,
            context.limits.graph,
            resources,
        )?,
        None => convert_graph_parts(
            source.clone(),
            patch_path.clone(),
            owner.graphs(),
            context.catalogue,
            allocation,
            context.limits.graph,
        )
        .map_err(|error| match error {
            GraphConversionError::PendingKind(synth_core::ModuleType::Sampler) => {
                InstrumentPreparationError::MissingSamplerResources
            }
            other => InstrumentPreparationError::Graph(other),
        })?,
    };
    let (parts, graph) = match outcome {
        GraphConversionOutcome::Retained { parts, trace } => (parts, trace),
        GraphConversionOutcome::Omitted { trace } => {
            return Ok(InstrumentPreparation {
                outcome: InstrumentPreparationOutcome::Omitted {
                    trace: Box::new(OmittedInstrumentTrace {
                        source: source.clone(),
                        path: path.clone(),
                        owner,
                        graph: Some(trace),
                    }),
                },
                allocation,
            });
        }
        GraphConversionOutcome::MissingOwner { .. } => {
            return Ok(InstrumentPreparation {
                outcome: InstrumentPreparationOutcome::Omitted {
                    trace: Box::new(OmittedInstrumentTrace {
                        source: source.clone(),
                        path: path.clone(),
                        owner,
                        graph: None,
                    }),
                },
                allocation,
            });
        }
    };
    let controls = convert_instrument_controls(
        context.owners,
        &allocation,
        context.authority,
        context.source_id,
        context.limits.fields,
    )?;
    let metadata = convert_instrument_patch_metadata(
        context.owners,
        &allocation,
        context.authority,
        context.source_id,
        PatchMetadataLimits {
            fields: context.limits.fields,
            tags: context.limits.tags,
        },
    )?;
    let settings = prepare_instrument_patch_settings(
        context.owners,
        &allocation,
        context.authority,
        context.source_id,
        PatchSettingsLimits {
            fields: context.limits.fields,
            order: context.limits.effect_order,
        },
    )?
    .bind_graph(&parts)?;
    let outputs = bind_instrument_outputs(
        output_source::analyze_source_voice_outputs(
            source.clone(),
            patch_path.clone(),
            context.limits.graph,
        )?,
        OutputBindingContext {
            owners: context.owners,
            allocation: &allocation,
            authority: context.authority,
            source_id: context.source_id,
            catalogue: context.catalogue,
            fields: context.limits.fields,
        },
        &parts,
    )?;
    let InstrumentGroupConversion {
        converted: groups,
        allocation,
    } = convert_instrument_groups(
        ProjectGroupContext {
            owners: context.owners,
            authority: context.authority,
            source_id: context.source_id,
            catalogue: context.catalogue,
            limits: context.limits.groups,
        },
        &parts,
        allocation,
    )?;
    let patch_record = ProjectSourceRecord::capture(
        source.clone(),
        patch_path,
        ProjectRecordKind::Patch,
        context.limits.fields,
    )?;
    let unknown = record
        .unknown_fields()
        .chain(patch_record.unknown_fields())
        .cloned()
        .collect();
    let values = controls.values();
    let unity = LinearGain::try_from(synth_core_v2::Gain::UNITY)?;
    let mut instrument = InstrumentInstance {
        id: owner.instrument(),
        name: values.name.clone(),
        description: values.description.clone(),
        category: values.category,
        color: values.color,
        performance: PerformanceSettings {
            midi_channel: values.midi_channel,
            key_range: values.key_range,
            transpose: values.transpose,
            max_voices: values.max_voices,
            allocation_mode: values.allocation_mode,
            stealing_strategy: values.stealing_strategy,
            oversampling: values.oversampling,
            unison_detune: values.unison_detune,
            unison_spread: values.unison_spread,
            velocity_amp_sensitivity: values.velocity_amp_sensitivity,
            velocity_filter_sensitivity: values.velocity_filter_sensitivity,
            tuning: TuningSelection::ProjectDefault {},
            preview_octave: settings.preview_octave(),
            glide_override: None,
            sidechain: None,
        },
        trim: unity,
        patch: PatchDefinition {
            id: owner.patch(),
            metadata: metadata.metadata().clone(),
            graph: parts.voice,
            output_trim: unity,
        },
        channel: ChannelStrip {
            id: owner.channel(),
            mix: values.mix.clone(),
            inserts: parts.effects,
            insert_order: settings.insert_order().to_vec(),
        },
    };
    outputs.apply_to(&mut instrument)?;
    let prepared = PreparedProjectInstrument {
        instrument,
        layout: groups.layout().clone(),
        bindings: parts.bindings,
    };
    let trace = InstrumentPreparationTrace {
        source: source.clone(),
        path: path.clone(),
        owner,
        controls,
        metadata,
        settings,
        graph,
        groups,
        outputs,
        unknown,
    };
    Ok(InstrumentPreparation {
        outcome: InstrumentPreparationOutcome::Retained {
            prepared: Box::new(prepared),
            trace: Box::new(trace),
        },
        allocation,
    })
}
