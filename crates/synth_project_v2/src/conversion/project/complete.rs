//! One cold conversion job. Neither preparation nor validation opens a document.
mod root_fields;
#[cfg(test)]
mod tests;
use super::*;
use crate::{
    assets::CanonicalAssets,
    authoring::{AllocationAuthority, AllocationBatch},
    conversion::{
        catalogue::Catalogue,
        report::{ConversionReport, ReportBuilder, ReportLimits},
        sample_library::{LibraryLimits, LibraryTrace, convert_sample_library},
        sampler::{SamplerResourceLimits, prepare_sampler_resources},
        source::SourceCapture,
    },
    document::{ProjectCandidate, ProjectDocument},
    identity::ProjectNamespace,
};
use std::{collections::BTreeMap, sync::Arc};

#[derive(Debug, Clone, Copy)]
pub struct ProjectConversionLimits {
    pub fields: SourceRecordFieldCount,
    pub census: ProjectCensusLimits,
    pub note_owners: ProjectNoteOwnerLimits,
    pub library: LibraryLimits,
    pub sampler: SamplerResourceLimits,
    pub instruments: InstrumentPreparationLimits,
    pub patterns: ProjectPatternLimits,
    pub arrangement: ProjectArrangementLimits,
    pub transport: ProjectTransportLimits,
    pub effects: GlobalEffectLimits,
    pub sends: ProjectSendLimits,
    pub mod_grids: ProjectModGridLimits,
    pub automation: ProjectAutomationJoinLimits,
    pub report: ReportLimits,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProjectConversionStage {
    Root,
    Owners,
    Notes,
    Library,
    Resources,
    Instruments,
    Returns,
    Tracks,
    Sections,
    Patterns,
    Arrangement,
    Metadata,
    Transport,
    Globals,
    Effects,
    Sends,
    ModGrids,
    RootFields,
    Automation,
    Validation,
    Report,
    Allocation,
}
#[derive(Debug, thiserror::Error)]
#[error("project conversion failed during {stage:?}: {source}")]
pub struct ProjectConversionError {
    stage: ProjectConversionStage,
    #[source]
    source: Box<dyn std::error::Error + Send + Sync>,
}
impl ProjectConversionError {
    pub const fn stage(&self) -> ProjectConversionStage {
        self.stage
    }
}
fn at<T, E: std::error::Error + Send + Sync + 'static>(
    stage: ProjectConversionStage,
    result: Result<T, E>,
) -> Result<T, ProjectConversionError> {
    result.map_err(|source| ProjectConversionError {
        stage,
        source: Box::new(source),
    })
}
#[must_use]
pub struct PreparedProjectConversion {
    candidate: ProjectCandidate,
    assets: CanonicalAssets,
    authority: AllocationAuthority,
    allocation: AllocationBatch,
    capture: Arc<SourceCapture>,
    catalogue: Arc<Catalogue>,
    report_limits: ReportLimits,
    traces: Traces,
}
#[must_use]
pub struct ValidatedProjectConversion {
    document: ProjectDocument,
    assets: CanonicalAssets,
    report: ConversionReport,
    instrument_outputs: BTreeMap<ProjectOwnerKey, ConvertedInstrumentOutputs>,
}
impl ValidatedProjectConversion {
    pub const fn document(&self) -> &ProjectDocument {
        &self.document
    }
    pub const fn assets(&self) -> &CanonicalAssets {
        &self.assets
    }
    pub const fn report(&self) -> &ConversionReport {
        &self.report
    }
    pub fn instrument_outputs(&self) -> &BTreeMap<ProjectOwnerKey, ConvertedInstrumentOutputs> {
        &self.instrument_outputs
    }
    pub fn into_parts(self) -> (ProjectDocument, CanonicalAssets, ConversionReport) {
        (self.document, self.assets, self.report)
    }
}
struct Traces {
    library: LibraryTrace,
    instruments: InstrumentSetTrace,
    returns: ReturnSetTrace,
    tracks: TrackSetTrace,
    sections: ProjectSectionsTrace,
    patterns: ProjectPatternsTrace,
    arrangement: ProjectArrangementTrace,
    metadata: ConvertedProjectMetadata,
    transport: ConvertedProjectTransport,
    globals: ConvertedProjectGlobalControls,
    effects: ConvertedGlobalEffects,
    sends: ConvertedProjectSends,
    mods: ProjectModGridsTrace,
    root: root_fields::RootFields,
}
impl PreparedProjectConversion {
    /// No product escapes if a domain, asset, mandatory trace or late report
    /// check fails. Committing this isolated authority never replaces an incumbent.
    pub fn validate(mut self) -> Result<ValidatedProjectConversion, ProjectConversionError> {
        use ProjectConversionStage as S;
        self.candidate.allocation = at(
            S::Allocation,
            self.allocation.candidate_snapshot(&self.authority),
        )?;
        let document = at(S::Validation, self.candidate.validate(&self.assets))?;
        let mut report = at(
            S::Report,
            ReportBuilder::new_complete_project(
                self.capture,
                &document,
                &self.catalogue,
                self.report_limits,
            ),
        )?;
        let traces = self.traces;
        at(S::Report, traces.library.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Library),
        )?;
        let instrument_outputs = at(S::Report, traces.instruments.emit_report(&mut report))?;
        at(
            S::Report,
            report
                .complete_project_stage(crate::conversion::report::ProjectReportStage::Instruments),
        )?;
        at(S::Report, traces.returns.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Returns),
        )?;
        at(S::Report, traces.tracks.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Tracks),
        )?;
        at(S::Report, traces.sections.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Sections),
        )?;
        at(S::Report, traces.patterns.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Patterns),
        )?;
        at(S::Report, traces.arrangement.emit_report(&mut report))?;
        at(
            S::Report,
            report
                .complete_project_stage(crate::conversion::report::ProjectReportStage::Arrangement),
        )?;
        at(S::Report, traces.metadata.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Metadata),
        )?;
        at(S::Report, traces.transport.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Transport),
        )?;
        at(S::Report, traces.globals.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Globals),
        )?;
        at(S::Report, traces.effects.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Effects),
        )?;
        at(S::Report, traces.sends.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Sends),
        )?;
        at(S::Report, traces.mods.emit_report(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::ModGrids),
        )?;
        at(S::Report, traces.root.emit(&mut report))?;
        at(
            S::Report,
            report.complete_project_stage(crate::conversion::report::ProjectReportStage::Root),
        )?;
        let report = at(S::Report, report.finish())?;
        at(S::Report, report.verify_candidate(&document))?;
        at(S::Allocation, self.allocation.commit(&mut self.authority))?;
        Ok(ValidatedProjectConversion {
            document,
            assets: self.assets,
            report,
            instrument_outputs,
        })
    }
}

/// The caller reserves a fresh namespace. This constructor owns no incumbent,
/// file path, runtime or saved authority; protected product opening is separate.
pub fn prepare_project_conversion(
    capture: Arc<SourceCapture>,
    namespace: ProjectNamespace,
    catalogue: Arc<Catalogue>,
    limits: ProjectConversionLimits,
) -> Result<PreparedProjectConversion, ProjectConversionError> {
    use ProjectConversionStage as S;
    let PreparedProjectRoot {
        mut candidate,
        authority,
        allocation,
    } = at(S::Root, prepare_fresh_project_root(namespace))?;
    let census = at(
        S::Owners,
        ProjectOwnerCensus::capture(capture.primary().clone(), limits.census),
    )?;
    let (owners, allocation) = at(
        S::Owners,
        reserve_project_owners(census, allocation, &authority),
    )?
    .into_parts();
    let (owners, allocation) = at(
        S::Notes,
        reserve_project_note_owners(owners, allocation, &authority, limits.note_owners),
    )?;
    let library = at(
        S::Library,
        convert_sample_library(
            capture.clone(),
            allocation,
            namespace,
            &catalogue,
            limits.library,
        ),
    )?;
    let resources = at(
        S::Resources,
        prepare_sampler_resources(library, limits.sampler),
    )?;
    candidate.sampling = resources.sampling;
    let assets = resources.assets;
    let resource_bindings = resources.bindings;
    let library_trace = resources.library_trace;
    let instruments = at(
        S::Instruments,
        prepare_project_instruments(
            InstrumentSetContext {
                owners: &owners,
                authority: &authority,
                catalogue: &catalogue,
                resources: Some(resource_bindings.clone()),
                limits: limits.instruments,
            },
            resources.allocation,
        ),
    )?;
    candidate.instruments = instruments.instruments;
    candidate.editor.layouts = instruments.layouts;
    let mut allocation = instruments.allocation;
    let bindings = instruments.bindings;
    let returns = at(
        S::Returns,
        prepare_project_returns(&owners, &allocation, &authority, limits.fields),
    )?;
    candidate.returns = returns.returns;
    let tracks = at(
        S::Tracks,
        prepare_project_tracks(
            &owners,
            &allocation,
            &authority,
            &candidate.instruments,
            limits.fields,
        ),
    )?;
    candidate.tracks = tracks.tracks;
    let sections = at(
        S::Sections,
        prepare_project_sections(&owners, &allocation, &authority, limits.fields),
    )?;
    candidate.transport.sections = sections.sections;
    let patterns = at(
        S::Patterns,
        prepare_project_patterns(&owners, &mut allocation, &authority, limits.patterns),
    )?;
    candidate.patterns = patterns.patterns;
    candidate.editor.note_lanes = patterns.note_lanes;
    candidate.note_graphs.extend(patterns.note_graphs);
    candidate.editor.layouts.extend(patterns.graph_layouts);
    let arrangement = at(
        S::Arrangement,
        prepare_project_arrangement(
            ProjectArrangementContext {
                owners: &owners,
                authority: &authority,
                patterns: &candidate.patterns,
                tracks: &candidate.tracks,
                limits: limits.arrangement,
            },
            allocation,
        ),
    )?;
    allocation = arrangement.allocation;
    candidate.placements = arrangement.placements;
    let metadata = at(
        S::Metadata,
        convert_project_metadata(capture.primary().clone(), limits.fields),
    )?;
    candidate.metadata = metadata.metadata().clone();
    let transport = at(
        S::Transport,
        convert_project_transport(capture.primary().clone(), limits.transport),
    )?;
    transport.apply_to(&mut candidate);
    let globals = at(
        S::Globals,
        convert_project_global_controls(
            capture.primary().clone(),
            candidate.master.id,
            limits.fields,
        ),
    )?;
    at(S::Globals, globals.apply_to(&mut candidate))?;
    let effects = at(
        S::Effects,
        prepare_global_effects(
            GlobalEffectContext {
                owners: &owners,
                authority: &authority,
                master: &candidate.master,
                returns: &candidate.returns,
                catalogue: &catalogue,
                limits: limits.effects,
            },
            &mut allocation,
        ),
    )?;
    at(
        S::Effects,
        effects.apply_to(
            &mut candidate.master,
            &mut candidate.returns,
            &mut candidate.editor,
        ),
    )?;
    let sends = at(
        S::Sends,
        prepare_project_sends(ProjectSendContext {
            owners: &owners,
            allocation: &allocation,
            authority: &authority,
            tracks: &candidate.tracks,
            returns: &candidate.returns,
            limits: limits.sends,
        }),
    )?;
    at(
        S::Sends,
        sends.apply_to(&mut candidate.tracks, &mut candidate.returns),
    )?;
    let mods = at(
        S::ModGrids,
        prepare_project_mod_grids(
            ProjectModGridContext {
                owners: &owners,
                authority: &authority,
                catalogue: &catalogue,
                candidate: &candidate,
                bindings: &bindings,
                resources: Some(resource_bindings),
                limits: limits.mod_grids,
            },
            &mut allocation,
        ),
    )?;
    candidate.mod_grids = mods.graphs;
    candidate.editor.layouts.extend(mods.layouts);
    let root = root_fields::prepare(
        &owners,
        &allocation,
        &authority,
        &mut candidate,
        limits.fields,
    )?;
    let automation = at(
        S::Automation,
        prepare_project_automation(
            ProjectAutomationJoinContext {
                targets: ProjectAutomationTargetContext {
                    owners: &owners,
                    authority: &authority,
                    candidate: &candidate,
                    bindings: &bindings,
                },
                limits: limits.automation,
                assets: &assets,
            },
            patterns.automation,
            &mut allocation,
        ),
    )?;
    candidate.automation_clips.extend(automation.clips);
    candidate.tracks.extend(automation.tracks);
    candidate.placements.extend(automation.placements);
    let pattern_trace = at(
        S::Automation,
        patterns.trace.with_automation(automation.trace),
    )?;
    Ok(PreparedProjectConversion {
        candidate,
        assets,
        authority,
        allocation,
        capture,
        catalogue,
        report_limits: limits.report,
        traces: Traces {
            library: library_trace,
            instruments: instruments.trace,
            returns: returns.trace,
            tracks: tracks.trace,
            sections: sections.trace,
            patterns: pattern_trace,
            arrangement: arrangement.trace,
            metadata,
            transport,
            globals,
            effects,
            sends,
            mods: mods.trace,
            root,
        },
    })
}
