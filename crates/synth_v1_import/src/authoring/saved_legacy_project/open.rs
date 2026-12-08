//! Fresh opening reuses checked source joins without exporting staging ownership.
mod receipts;
use super::*;
use crate::authoring::copy::legacy_modules::LegacyModuleBinding;
pub use receipts::*;
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{
        AllocationAuthority, NamespaceGenerationError, NamespaceGenerator,
        revision::{OpenInstanceCount, OpenInstanceRegistry, RevisionError},
    },
    document::{MasterBus, ProjectCandidate, ProjectMetadata},
    editor::{EditorMetadata, EditorRowCount, EditorRowGrid, EditorTicksPerRow},
    graph::GraphDefinition,
    identity::{AllocationError, BusId, GraphId, KeyboardMappingId, ProjectNamespace, TuningId},
    sampling::{SamplingData, SamplingError},
    transport::{BeatDenominator, BeatsPerBar, Meter, TempoBpm, Transport, TransportError},
    tuning::{
        KeyboardMapping, ReferenceFrequency, ScaleCents, ScaleDefinition, ScaleDegree,
        ScaleInterval, TuningDefinition, TuningError,
    },
    values::{GlideTime, LinearGain, ProjectSeed, ValueError},
};

/// V1 has no authored tuning or seed. Opening supplies authored A4=440 12-TET;
/// the host explicitly chooses seed absence or an authored native seed.
#[derive(Debug, Clone, Copy)]
#[must_use]
pub struct LegacyProjectOpenOptions<'a> {
    pub seed: Option<ProjectSeed>,
    /// All namespaces admitted by this Application lifetime. The host must add
    /// the successful result's namespace before opening another project.
    pub excluded_namespaces: &'a [ProjectNamespace],
}

/// Source-to-node data for context construction, without the staging snapshot.
/// ```compile_fail
/// use synth_v1_import::authoring::saved_legacy_project::LegacyProjectOpenGraphReport;
/// fn leak(graph: &LegacyProjectOpenGraphReport) { let _ = graph.destination(); }
/// ```
/// ```compile_fail
/// use synth_v1_import::authoring::saved_legacy_project::LegacyProjectOpenGraphReport;
/// fn bypass(graph: &LegacyProjectOpenGraphReport) { let _ = graph.qualify(); }
/// ```
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectOpenGraphReport {
    graph: GraphId,
    bindings: Vec<LegacyModuleBinding>,
}
impl LegacyProjectOpenGraphReport {
    pub const fn graph(&self) -> GraphId {
        self.graph
    }
    pub fn bindings(&self) -> &[LegacyModuleBinding] {
        &self.bindings
    }
}

/// Only source records and typed ID mappings reach the host's context loader.
/// These borrowed reports contain no owner, snapshot or preparation capability.
/// ```compile_fail
/// use synth_v1_import::authoring::saved_legacy_project::LegacyProjectOpenContextReport;
/// fn bypass(report: &LegacyProjectOpenContextReport<'_>) { let _ = report.prepare(); }
/// ```
#[derive(Debug)]
#[must_use]
pub struct LegacyProjectOpenContextReport<'a> {
    mods: &'a LegacyModImportReport,
    mod_source: &'a SavedLegacyModPool,
    graphs: Vec<LegacyProjectOpenGraphReport>,
    mixer: &'a LegacyMixerImportReport,
    instruments: &'a LegacyInstrumentImportReport,
}
impl LegacyProjectOpenContextReport<'_> {
    pub const fn mod_grids(&self) -> &LegacyModImportReport {
        self.mods
    }
    pub const fn mod_grid_source(&self) -> &SavedLegacyModPool {
        self.mod_source
    }
    pub fn graphs(&self) -> &[LegacyProjectOpenGraphReport] {
        &self.graphs
    }
    pub const fn mixer(&self) -> &LegacyMixerImportReport {
        self.mixer
    }
    pub const fn instruments(&self) -> &LegacyInstrumentImportReport {
        self.instruments
    }
}

#[derive(Debug, Error)]
#[non_exhaustive]
pub enum LegacyProjectOpenError<E> {
    #[error("legacy opening namespace generation failed: {0}")]
    Namespace(#[from] NamespaceGenerationError),
    #[error("legacy opening foundation allocation failed: {0}")]
    Allocation(#[from] AllocationError),
    #[error("legacy opening authored tuning failed: {0}")]
    Tuning(#[from] TuningError),
    #[error("legacy opening sampling foundation failed: {0}")]
    Sampling(#[from] SamplingError),
    #[error("legacy opening foundation value failed: {0}")]
    Value(#[from] ValueError),
    #[error("legacy opening transport foundation failed: {0}")]
    Transport(#[from] TransportError),
    #[error("legacy opening source conversion failed: {0}")]
    Source(#[source] Box<LegacyProjectSourceError>),
    #[error("legacy opening host context construction failed: {0}")]
    Context(#[source] E),
    #[error("legacy opening preparation failed: {0}")]
    Preparation(#[from] RevisionError),
    #[error("legacy opening final instance admission failed: {0}")]
    Open(#[source] RevisionError),
}

pub trait LegacyProjectOpenExt {
    /// Open the supported ProjectFile 1.1 closure in a new namespace and at
    /// revision zero. Unsupported source content still receives the existing
    /// whole-import refusals. This does not activate, save or render a project.
    /// All source/context/asset checks precede this registry's instance mint.
    fn open_legacy_project<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<Vec<LegacyInstrumentGraphContext>, E>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>>;

    /// Trusted entropy injection; production hosts must use OS randomness.
    /// A failed operation leaves this registry unchanged. Host callback and
    /// entropy-provider side effects are outside that guarantee.
    fn open_legacy_project_with<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<Vec<LegacyInstrumentGraphContext>, E>,
        namespace_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
        instance_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>>;

    fn open_legacy_project_contexts<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<LegacyProjectImportContexts, E>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>>;

    fn open_legacy_project_contexts_with<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<LegacyProjectImportContexts, E>,
        namespace_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
        instance_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>>;
}

impl LegacyProjectOpenExt for OpenInstanceRegistry {
    fn open_legacy_project<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<Vec<LegacyInstrumentGraphContext>, E>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>> {
        self.open_legacy_project_with(
            request,
            options,
            limits,
            contexts,
            getrandom::fill,
            getrandom::fill,
        )
    }

    fn open_legacy_project_with<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<Vec<LegacyInstrumentGraphContext>, E>,
        namespace_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
        instance_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>> {
        self.open_legacy_project_contexts_with(
            request,
            options,
            limits,
            |report| {
                contexts(report).map(|instruments| LegacyProjectImportContexts {
                    instruments,
                    mod_modules: Vec::new(),
                })
            },
            namespace_fill,
            instance_fill,
        )
    }
    fn open_legacy_project_contexts<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<LegacyProjectImportContexts, E>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>> {
        self.open_legacy_project_contexts_with(
            request,
            options,
            limits,
            contexts,
            getrandom::fill,
            getrandom::fill,
        )
    }
    fn open_legacy_project_contexts_with<E>(
        &mut self,
        request: LegacyProjectImportRequest,
        options: LegacyProjectOpenOptions<'_>,
        limits: LegacyNotePoolJoinLimits,
        contexts: impl FnOnce(
            &LegacyProjectOpenContextReport<'_>,
        ) -> Result<LegacyProjectImportContexts, E>,
        namespace_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
        instance_fill: impl FnMut(&mut [u8]) -> Result<(), getrandom::Error>,
    ) -> Result<(DocumentRevisionOwner, LegacyProjectOpenReceipts), LegacyProjectOpenError<E>> {
        let namespace =
            NamespaceGenerator::generate_with(options.excluded_namespaces, namespace_fill)?;
        let foundation = foundation(namespace, options.seed)?;
        // This owner exists only to reuse the existing original-owner checks.
        // Its deterministic private token and snapshot never reach host callbacks.
        let staging = OpenInstanceRegistry::new(OpenInstanceCount::new(1)).open_with(
            foundation,
            CanonicalAssets::default(),
            |bytes| {
                bytes.fill(0);
                Ok(())
            },
        )?;
        let plan = staging
            .plan_legacy_project_import(request, limits)
            .map_err(|e| LegacyProjectOpenError::Source(Box::new(e)))?;
        let report = LegacyProjectOpenContextReport {
            mods: plan.mod_grids(),
            mod_source: plan.mod_grid_source(),
            graphs: plan
                .graphs()
                .map(|graph| LegacyProjectOpenGraphReport {
                    graph: graph.graph(),
                    bindings: graph.bindings().cloned().collect(),
                })
                .collect(),
            mixer: plan.mixer(),
            instruments: plan.instruments(),
        };
        let contexts = contexts(&report).map_err(LegacyProjectOpenError::Context)?;
        let prepared = plan
            .prepare_with_mod_grids(&staging, contexts)
            .map_err(|e| LegacyProjectOpenError::Source(Box::new(e)))?;
        let (snapshot, receipts) = prepared.into_parts();
        let receipts = receipts.into_open_receipts();
        // Discard every staging revision/precondition. Only validated plain data
        // and admitted assets pass into the actual registry's initial opening.
        let owner = self
            .open_with(
                snapshot.candidate().candidate(),
                snapshot.assets().clone(),
                instance_fill,
            )
            .map_err(|error| match error {
                RevisionError::Mint(_) => LegacyProjectOpenError::Open(error),
                other => LegacyProjectOpenError::Preparation(other),
            })?;
        Ok((owner, receipts))
    }
}

fn foundation<E>(
    namespace: ProjectNamespace,
    seed: Option<ProjectSeed>,
) -> Result<ProjectCandidate, LegacyProjectOpenError<E>> {
    let authority = AllocationAuthority::open(AllocationState::new(namespace));
    let mut batch = authority.begin();
    let bus = batch.allocate::<BusId>()?;
    let graph = batch.allocate::<GraphId>()?;
    let tuning = batch.allocate::<TuningId>()?;
    let mapping = batch.allocate::<KeyboardMappingId>()?;
    let degrees = (0_i16..12)
        .map(|degree| {
            let cents = synth_core_v2::Cents::new(f32::from(degree) * 100.0)
                .map_err(|_| TuningError::NonFiniteCents)?;
            Ok(ScaleInterval::Cents {
                value: ScaleCents::try_from(cents)?,
            })
        })
        .collect::<Result<Vec<_>, TuningError>>()?;
    let scale = ScaleDefinition::new(
        ScaleInterval::Cents {
            value: ScaleCents::try_from(synth_core_v2::Cents::OCTAVE)?,
        },
        degrees,
    )?;
    let mut keys = [ScaleDegree::new(0); 128];
    for (key, degree) in keys.iter_mut().zip(0_i32..128) {
        *key = ScaleDegree::new(degree - i32::from(synth_core_v2::MidiNote::A4.as_u8()));
    }
    let tuning_definition = TuningDefinition::new(
        tuning,
        "12-TET (V1 default)".into(),
        scale,
        KeyboardMapping::new(mapping, keys),
        synth_core_v2::MidiNote::A4,
        ReferenceFrequency::try_from(synth_core_v2::Hertz::A4)?,
        None,
    )?;
    // Source import replaces metadata, glide, mixer, transport and row-grid
    // values. Only native seed choice and the authored V1 tuning survive here.
    let candidate = ProjectCandidate {
        allocation: batch.candidate_snapshot(&authority)?,
        seed,
        metadata: ProjectMetadata {
            name: String::new(),
            description: String::new(),
            song_author: String::new(),
            author: None,
        },
        default_glide: GlideTime::try_from(synth_core_v2::Seconds::ZERO)?,
        default_tuning: tuning,
        tunings: vec![tuning_definition],
        sampling: SamplingData::new(vec![], vec![])?,
        patterns: vec![],
        note_graphs: vec![],
        mod_grids: vec![],
        automation_clips: vec![],
        placements: vec![],
        transport: Transport {
            default_tempo: TempoBpm::try_from(120.0)?,
            tempo_changes: vec![],
            default_meter: Meter {
                numerator: BeatsPerBar::try_from(4)?,
                denominator: BeatDenominator::try_from(4)?,
            },
            meter_changes: vec![],
            loop_region: None,
            sections: vec![],
        },
        instruments: vec![],
        tracks: vec![],
        master: MasterBus {
            id: bus,
            volume: LinearGain::try_from(synth_core_v2::Gain::UNITY)?,
            effects: GraphDefinition {
                id: graph,
                nodes: vec![],
                edges: vec![],
                output: None,
            },
            effect_order: vec![],
        },
        returns: vec![],
        automation: vec![],
        editor: EditorMetadata {
            focused_instrument: None,
            layouts: vec![],
            row_grid: EditorRowGrid {
                rows: EditorRowCount::try_from(64)?,
                ticks_per_row: EditorTicksPerRow::try_from(240)?,
            },
            note_lanes: vec![],
        },
    };
    Ok(candidate)
}
