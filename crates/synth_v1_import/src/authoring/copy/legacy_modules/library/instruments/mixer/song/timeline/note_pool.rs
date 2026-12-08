//! One original-owner candidate for captured pools, retired racks and timeline.
mod stage;
use super::*;
use crate::authoring::{
    saved_note_config::{LegacyNoteConfigLimits, LegacyNoteConfigReceipt},
    saved_note_pool::{
        LegacyNoteGraphKey, LegacyNotePoolSourceIndex, LegacyScopedNoteNodeKey, SavedLegacyNotePool,
    },
};
use synth_project_v2::{
    identity::{EdgeId, EditorLayoutId, NodeId},
    note_grid::NoteGridAnalysisLimits,
    note_script::NoteScriptDiagnostic,
    note_transforms::{NoteTransformWork, ScriptedNoteTransformError},
};
quantity!(LegacyRetiredStageCount);
quantity!(LegacyRetiredStageIndex);
#[derive(Debug, Clone, Copy)]
pub struct LegacyRetiredRackLimits {
    pub stages: LegacyRetiredStageCount,
    pub stages_per_pattern: LegacyRetiredStageCount,
    pub configuration: LegacyNoteConfigLimits,
}
#[derive(Debug, Clone, Copy)]
pub struct LegacyNotePoolJoinLimits {
    pub mixer: LegacyMixerImportLimits,
    pub graph: NoteGridAnalysisLimits,
    /// Existing Script-cache source-byte-plus-entry work law, not execution work.
    pub script_source_work: NoteTransformWork,
    pub racks: LegacyRetiredRackLimits,
}
#[derive(Debug, Error)]
pub enum LegacyNotePoolJoinError {
    #[error("legacy Note Grid join {field}: {reason}")]
    Field { field: String, reason: String },
    #[error(transparent)]
    Timeline(#[from] LegacyTimelineError),
    #[error(transparent)]
    Mixer(#[from] LegacyMixerError),
    #[error(transparent)]
    Song(#[from] LegacySongError),
    #[error(transparent)]
    Allocation(#[from] AllocationError),
    #[error("native Note Grid source checking failed: {0}")]
    Preparation(#[from] ScriptedNoteTransformError),
}
type JoinResult<T> = std::result::Result<T, LegacyNotePoolJoinError>;
fn invalid(field: impl Into<String>, reason: impl Into<String>) -> LegacyNotePoolJoinError {
    LegacyNotePoolJoinError::Field {
        field: field.into(),
        reason: reason.into(),
    }
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyPooledGraphBinding {
    pub source: LegacyNoteGraphKey,
    pub graph: GraphId,
    pub layout: EditorLayoutId,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyPooledNodeBinding {
    pub source: LegacyScopedNoteNodeKey,
    pub node: NodeId,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct LegacyPooledEdgeBinding {
    pub source_graph: LegacyNoteGraphKey,
    pub source_index: LegacyNotePoolSourceIndex,
    pub edge: EdgeId,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LegacyRetiredRackDisposition {
    Active,
    ShadowedByPool { graph: GraphId },
}
#[derive(Debug)]
#[must_use]
pub struct LegacyRetiredStageBinding {
    pub source_index: LegacyRetiredStageIndex,
    pub node: NodeId,
    receipt: LegacyNoteConfigReceipt,
}
impl LegacyRetiredStageBinding {
    pub fn receipt(&self) -> &LegacyNoteConfigReceipt {
        &self.receipt
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyRetiredRackBinding {
    pub source: LegacyPatternKey,
    pub graph: GraphId,
    pub disposition: LegacyRetiredRackDisposition,
    stages: Vec<LegacyRetiredStageBinding>,
}
impl LegacyRetiredRackBinding {
    pub fn stages(&self) -> &[LegacyRetiredStageBinding] {
        &self.stages
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyNotePoolJoinReport {
    source: SavedLegacyNotePool,
    graphs: Vec<LegacyPooledGraphBinding>,
    nodes: Vec<LegacyPooledNodeBinding>,
    edges: Vec<LegacyPooledEdgeBinding>,
    racks: Vec<LegacyRetiredRackBinding>,
}
impl LegacyNotePoolJoinReport {
    pub fn source(&self) -> &SavedLegacyNotePool {
        &self.source
    }
    pub fn graphs(&self) -> &[LegacyPooledGraphBinding] {
        &self.graphs
    }
    pub fn nodes(&self) -> &[LegacyPooledNodeBinding] {
        &self.nodes
    }
    pub fn edges(&self) -> &[LegacyPooledEdgeBinding] {
        &self.edges
    }
    pub fn racks(&self) -> &[LegacyRetiredRackBinding] {
        &self.racks
    }
    fn native_graphs(&self) -> impl Iterator<Item = GraphId> + '_ {
        self.graphs
            .iter()
            .map(|g| g.graph)
            .chain(self.racks.iter().map(|r| r.graph))
    }
}
#[derive(Default)]
pub(super) struct TimelineGraphBindings {
    pub pool: BTreeMap<LegacyNoteGraphKey, GraphId>,
    pub racks: BTreeMap<LegacyPatternKey, GraphId>,
}
#[derive(Debug)]
#[must_use]
pub struct LegacyNotePoolImportRequest {
    pub timeline: LegacyTimelineImportRequest,
    pub pool: SavedLegacyNotePool,
}
#[derive(Debug)]
#[must_use]
/// Every returned snapshot has passed the additional native source checks.
/// Lower-level reports cannot expose the unadmitted private candidate.
/// ```compile_fail,E0599
/// use synth_project_v2::authoring::revision::DocumentRevisionOwner;
/// use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyNotePoolImportPlan;
/// fn bypass(plan: &LegacyNotePoolImportPlan, owner: &DocumentRevisionOwner) {
///     let _ = plan.timeline().prepare(owner, Vec::new());
/// }
/// ```
pub struct LegacyNotePoolImportPlan {
    timeline: LegacyTimelineImportPlan,
    report: Arc<LegacyNotePoolJoinReport>,
    limits: LegacyNotePoolJoinLimits,
}
pub trait LegacyNotePoolPlanExt {
    fn plan_legacy_note_pool_import(
        &self,
        request: LegacyNotePoolImportRequest,
        limits: LegacyNotePoolJoinLimits,
    ) -> JoinResult<LegacyNotePoolImportPlan>;
}
impl LegacyNotePoolPlanExt for DocumentRevisionOwner {
    fn plan_legacy_note_pool_import(
        &self,
        request: LegacyNotePoolImportRequest,
        limits: LegacyNotePoolJoinLimits,
    ) -> JoinResult<LegacyNotePoolImportPlan> {
        plan_legacy_note_pool_staged(self, request, limits, |_| Ok(())).map(|(plan, ())| plan)
    }
}
pub(crate) fn plan_legacy_note_pool_staged<T>(
    owner: &DocumentRevisionOwner,
    request: LegacyNotePoolImportRequest,
    limits: LegacyNotePoolJoinLimits,
    stage: impl FnOnce(&mut synth_project_v2::document::ProjectCandidate) -> JoinResult<T>,
) -> JoinResult<(LegacyNotePoolImportPlan, T)> {
    let mut staged = stage_mixer(owner.snapshot(), request.timeline.song.mixer, limits.mixer)?;
    let song = super::super::stage::append(
        &mut staged.candidate,
        request.timeline.song.song,
        request.timeline.song.tempo,
    )?;
    let (report, bindings) = stage::append(
        &mut staged.candidate,
        request.pool,
        &request.timeline.timeline,
        limits.racks,
    )?;
    let timeline = super::stage::append_bound(
        &mut staged.candidate,
        request.timeline.timeline,
        staged.mixer.tracks(),
        &bindings,
    )?;
    let extra = stage(&mut staged.candidate)?;
    let mixer = finish_mixer(staged)?;
    Ok((
        LegacyNotePoolImportPlan {
            timeline: LegacyTimelineImportPlan {
                song: LegacySongImportPlan {
                    mixer,
                    song: Arc::new(song),
                },
                timeline: Arc::new(timeline),
            },
            report: Arc::new(report),
            limits,
        },
        extra,
    ))
}
impl LegacyNotePoolImportPlan {
    pub(crate) fn sampler_bindings(&self) -> &[LegacySamplerMapBinding] {
        self.timeline.song.mixer.instruments.graphs.bindings()
    }

    /// Reports deliberately expose no lower-level preparation capability.
    pub fn timeline(&self) -> &LegacyTimelineReport {
        self.timeline.report()
    }
    pub fn song(&self) -> &LegacySongImportReport {
        self.timeline.song().report()
    }
    pub fn mixer(&self) -> &LegacyMixerImportReport {
        self.timeline.song().mixer().report()
    }
    pub fn instruments(&self) -> &LegacyInstrumentImportReport {
        self.timeline.song().mixer().instruments()
    }
    pub fn graphs(&self) -> impl ExactSizeIterator<Item = &LegacyModuleIdentityPlan> {
        self.timeline.graphs()
    }
    pub fn report(&self) -> &LegacyNotePoolJoinReport {
        &self.report
    }
    pub fn prepare(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
    ) -> JoinResult<PreparedLegacyNotePoolImport> {
        let timeline = self.timeline.prepare(owner, contexts)?;
        let checked = timeline
            .snapshot()
            .candidate()
            .check_imported_note_graph_sources(
                || self.report.native_graphs(),
                self.limits.graph,
                self.limits.script_source_work,
            )?;
        Ok(PreparedLegacyNotePoolImport {
            timeline,
            report: Arc::clone(&self.report),
            diagnostics: checked.diagnostics,
            inactive_scripts: checked.inactive_scripts,
        })
    }
    pub(crate) fn check_destination(&self, owner: &DocumentRevisionOwner) -> JoinResult<()> {
        self.timeline
            .song
            .mixer
            .instruments
            .graphs
            .check_destination(owner)
            .map_err(LegacyMixerError::from)
            .map_err(LegacyNotePoolJoinError::from)
    }
    pub(crate) fn prepare_finalized<E>(
        &self,
        owner: &DocumentRevisionOwner,
        contexts: Vec<LegacyInstrumentGraphContext>,
        finalize: impl FnOnce(
            &mut synth_project_v2::document::ProjectCandidate,
        ) -> std::result::Result<(), E>,
    ) -> std::result::Result<PreparedLegacyNotePoolImport, E>
    where
        E: From<LegacyMixerError> + From<LegacyGraphSetError> + From<LegacyNotePoolJoinError>,
    {
        let timeline = self.timeline.prepare_finalized(owner, contexts, finalize)?;
        let checked = timeline
            .snapshot()
            .candidate()
            .check_imported_note_graph_sources(
                || self.report.native_graphs(),
                self.limits.graph,
                self.limits.script_source_work,
            )
            .map_err(LegacyNotePoolJoinError::from)
            .map_err(E::from)?;
        Ok(PreparedLegacyNotePoolImport {
            timeline,
            report: Arc::clone(&self.report),
            diagnostics: checked.diagnostics,
            inactive_scripts: checked.inactive_scripts,
        })
    }
}
pub use synth_project_v2::note_script::InactiveNoteScript as LegacyInactiveNoteScript;
#[derive(Debug)]
#[must_use]
pub struct PreparedLegacyNotePoolImport {
    timeline: PreparedLegacyTimelineImport,
    report: Arc<LegacyNotePoolJoinReport>,
    diagnostics: Vec<NoteScriptDiagnostic>,
    inactive_scripts: Vec<LegacyInactiveNoteScript>,
}
impl PreparedLegacyNotePoolImport {
    pub fn snapshot(&self) -> &PreparedDocumentSnapshot {
        self.timeline.snapshot()
    }
    pub fn report(&self) -> &LegacyNotePoolJoinReport {
        &self.report
    }
    pub fn diagnostics(&self) -> &[NoteScriptDiagnostic] {
        &self.diagnostics
    }
    pub fn inactive_scripts(&self) -> &[LegacyInactiveNoteScript] {
        &self.inactive_scripts
    }
    #[must_use = "publish one checked snapshot and retain every source/diagnostic receipt"]
    pub fn into_parts(self) -> (PreparedDocumentSnapshot, LegacyNotePoolImportReceipts) {
        let (snapshot, timeline) = self.timeline.into_parts();
        (
            snapshot,
            LegacyNotePoolImportReceipts {
                timeline,
                pool: self.report,
                diagnostics: self.diagnostics,
                inactive_scripts: self.inactive_scripts,
            },
        )
    }
}
#[derive(Debug)]
#[must_use]
pub struct LegacyNotePoolImportReceipts {
    timeline: LegacyTimelineImportReceipts,
    pool: Arc<LegacyNotePoolJoinReport>,
    diagnostics: Vec<NoteScriptDiagnostic>,
    inactive_scripts: Vec<LegacyInactiveNoteScript>,
}
impl LegacyNotePoolImportReceipts {
    pub fn timeline(&self) -> &LegacyTimelineImportReceipts {
        &self.timeline
    }
    pub fn pool(&self) -> &LegacyNotePoolJoinReport {
        &self.pool
    }
    pub fn diagnostics(&self) -> &[NoteScriptDiagnostic] {
        &self.diagnostics
    }
    pub fn inactive_scripts(&self) -> &[LegacyInactiveNoteScript] {
        &self.inactive_scripts
    }
}

impl LegacyNotePoolImportReceipts {
    pub(crate) fn into_open_receipts(self) -> LegacyNotePoolOpenReceipts {
        LegacyNotePoolOpenReceipts {
            timeline: self.timeline.into_open_receipts(),
            pool: self.pool,
            diagnostics: self.diagnostics,
            inactive_scripts: self.inactive_scripts,
        }
    }
}

/// Conversion evidence without any temporary snapshot or owner-bound check.
#[derive(Debug)]
#[must_use]
pub struct LegacyNotePoolOpenReceipts {
    timeline: LegacyTimelineOpenReceipts,
    pool: Arc<LegacyNotePoolJoinReport>,
    diagnostics: Vec<NoteScriptDiagnostic>,
    inactive_scripts: Vec<LegacyInactiveNoteScript>,
}
impl LegacyNotePoolOpenReceipts {
    pub fn timeline(&self) -> &LegacyTimelineOpenReceipts {
        &self.timeline
    }
    pub fn pool(&self) -> &LegacyNotePoolJoinReport {
        &self.pool
    }
    pub fn diagnostics(&self) -> &[NoteScriptDiagnostic] {
        &self.diagnostics
    }
    pub fn inactive_scripts(&self) -> &[LegacyInactiveNoteScript] {
        &self.inactive_scripts
    }
}
