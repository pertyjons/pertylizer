//! Windowless V2 service operations: bounded cursor pagination, canonical symbolic &
//! Note Grid analysis, revision-pinned atomic edits, offline audio analysis, and
//! deterministic 2D SVG visualization (`ADR-0109`, `MCP-INV-002..003`).

use super::{
    DocumentHandle, PageSize, RenderFrameLimit, ServiceError, bounded_error_text,
    grants::ServiceGrants,
};
use crate::{
    analysis::{
        FftSize, LevelMeterAnalyzer, LevelMeterConfig, LevelReading, SpectrumAnalyzer,
        SpectrumConfig, StereoMetrics, TunerAnalyzer, TunerConfig, VectorscopeAnalyzer,
        VectorscopeConfig, WaveformMipmap, WindowFunction,
    },
    owned_patch::jobs::{
        offline_export,
        pattern_loop::{PatternLoopPlayback, PatternLoopWindow, PatternPlaybackDiagnostic},
    },
    viz::{
        LevelMeterViewSpec, SpectrumViewSpec, VectorscopeViewSpec, VizScene, WaveformBucketCount,
        WaveformChannel, WaveformFrame, WaveformViewSpec, build_level_meter_scene,
        build_spectrum_scene, build_tuner_scene, build_vectorscope_scene,
        build_waveform_overview_scene,
    },
};
use sha2::{Digest, Sha256};
use std::fmt::Write as _;
use synth_core_v2::{DeviceSampleRate, Hertz};
use synth_engine_v2::time::FrameCount;
use synth_project_v2::{
    authoring::{
        application::{ApplicationOperationResult, ApplicationReservation, ApplicationService},
        jobs::OutputDigest,
        operations::{
            AtomicEdit, DiagnosticCode, HistoryDirection, OperationAdmissionError, OperationEffect,
            OperationOrigin, ProjectOperation,
        },
        revision::{ExpectedRevision, ProjectRevision, ProjectSnapshot},
        symbolic::{
            AuthoredNoteCount, ChordCandidate, PatternSymbolicAnalysis, ScaleCandidate,
            SymbolicLimits, analyze_pattern,
        },
    },
    automation::SongTick,
    identity::{GraphId, InstrumentId, PatternId, PlacementId},
    note_grid::PitchClass,
    occurrence::TransportPass,
    pattern_source::PatternSourceRequest,
    timeline::Placement,
    transport::TempoBpm,
};

/// Maximum project edits permitted in one atomic batch (`MCP-INV-002`).
pub const MAX_BATCH_OPERATIONS: usize = 32;

/// Maximum authored notes inspected per symbolic pattern analysis call (`MCP-06` parity).
pub const MAX_SYMBOLIC_NOTES: usize = 4_096;

/// Typed non-negative entity / item count returned by discovery and analysis summaries.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
#[must_use]
pub struct EntityCount(usize);

impl EntityCount {
    pub const ZERO: Self = Self(0);

    pub const fn new(value: usize) -> Self {
        Self(value)
    }

    pub const fn get(self) -> usize {
        self.0
    }
}

/// Stateless revision-pinned pagination cursor carrying only `(revision, entity_id)`
/// (`MCP-INV-003`: never retains an old snapshot across pages).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PageCursor<Id> {
    revision: ProjectRevision,
    after: Id,
}

impl<Id: Copy> PageCursor<Id> {
    pub const fn new(revision: ProjectRevision, after: Id) -> Self {
        Self { revision, after }
    }

    pub const fn revision(self) -> ProjectRevision {
        self.revision
    }

    pub const fn after(self) -> Id {
        self.after
    }
}

/// Bounded page of entity IDs with an optional stateless cursor for the next page.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct IdPage<Id> {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub total: EntityCount,
    pub items: Vec<Id>,
    pub next: Option<PageCursor<Id>>,
}

/// Read-only overview of the currently open V2 document.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct ProjectOverview {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub default_tempo: TempoBpm,
    pub tracks: EntityCount,
    pub instruments: EntityCount,
    pub patterns: EntityCount,
    pub placements: EntityCount,
    pub note_graphs: EntityCount,
    pub mod_grids: EntityCount,
}

/// Combined canonical symbolic + Note Grid / ornament / expression analysis for one pattern.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternAnalysisReport {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub symbolic: PatternSymbolicAnalysis,
    pub realized_interval_count: EntityCount,
    pub suppressed_count: EntityCount,
    pub stream_rejection_count: EntityCount,
    pub script_rejection_count: EntityCount,
    pub script_diagnostic_count: EntityCount,
}

/// Summary of revision-pinned offline pattern audio rendering and multi-analyzer measurements.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternAudioMeasurement {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub sample_rate: DeviceSampleRate,
    pub rendered_frames: FrameCount,
    pub pcm_digest: OutputDigest,
    pub level: LevelReading,
    pub stereo: StereoMetrics,
    pub dominant_frequency: Option<Hertz>,
    pub estimated_pitch: Option<Hertz>,
    pub playback_diagnostics: Vec<PatternPlaybackDiagnostic>,
}

/// Built-in deterministic 2D visualization view selectable for headless SVG rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PatternVizView {
    WaveformOverview,
    Spectrum,
    LevelMeter,
    Vectorscope,
    Tuner,
}

/// Deterministic SVG artifact produced from revision-pinned offline pattern audio.
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub struct PatternSvgArtifact {
    pub document: DocumentHandle,
    pub revision: ProjectRevision,
    pub pattern: PatternId,
    pub instrument: InstrumentId,
    pub view: PatternVizView,
    pub rendered_frames: FrameCount,
    pub pcm_digest: OutputDigest,
    pub svg: String,
}

/// Outcome of a revision-pinned direct, batch, or history mutation.
#[derive(Debug, Clone, PartialEq, Eq)]
#[must_use]
pub struct EditReceipt {
    pub document: DocumentHandle,
    pub before: ProjectRevision,
    pub after: ProjectRevision,
    pub operations_applied: EntityCount,
    pub created_count: EntityCount,
    /// Surfaced non-fatal runtime compilation scheduling failure, if any (`GEMINI.md`).
    pub runtime_scheduling_warning: Option<String>,
}

/// Closed inventory of windowless V2 service requests (`MCP-INV-002..003`).
/// UI-only actions are absent by construction on a music-only host.
#[derive(Debug, Clone, PartialEq)]
pub enum ServiceRequest {
    ProjectOverview,
    ListPatterns {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<PatternId>>,
        page_size: PageSize,
    },
    ListInstruments {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<InstrumentId>>,
        page_size: PageSize,
    },
    ListNoteGrids {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<GraphId>>,
        page_size: PageSize,
    },
    ListPlacements {
        expected: ExpectedRevision,
        cursor: Option<PageCursor<PlacementId>>,
        page_size: PageSize,
    },
    AnalyzePattern {
        expected: ExpectedRevision,
        pattern: PatternId,
    },
    InspectArrangement {
        expected: ExpectedRevision,
        sample_rate: DeviceSampleRate,
    },
    AnalyzePatternAudio {
        expected: ExpectedRevision,
        pattern: PatternId,
        instrument: InstrumentId,
        sample_rate: DeviceSampleRate,
        frames: RenderFrameLimit,
    },
    RenderPatternSvg {
        expected: ExpectedRevision,
        pattern: PatternId,
        instrument: InstrumentId,
        sample_rate: DeviceSampleRate,
        frames: RenderFrameLimit,
        view: PatternVizView,
    },
    ExecuteEdit {
        expected: ExpectedRevision,
        operation: ProjectOperation,
    },
    ExecuteBatch {
        expected: ExpectedRevision,
        operations: Vec<ProjectOperation>,
    },
    Undo {
        expected: ExpectedRevision,
    },
    Redo {
        expected: ExpectedRevision,
    },
}

/// Closed inventory of bounded replies produced by [`ServiceRequest`].
#[derive(Debug, Clone, PartialEq)]
#[must_use]
pub enum ServiceResponse {
    ProjectOverview(ProjectOverview),
    Patterns(IdPage<PatternId>),
    Instruments(IdPage<InstrumentId>),
    NoteGrids(IdPage<GraphId>),
    Placements(IdPage<PlacementId>),
    PatternAnalysis(PatternAnalysisReport),
    ArrangementInspected {
        document: DocumentHandle,
        revision: ProjectRevision,
        sample_rate: DeviceSampleRate,
    },
    PatternAudioMeasurement(PatternAudioMeasurement),
    PatternSvg(PatternSvgArtifact),
    Edited(EditReceipt),
}

/// Zero-allocation writer that counts bytes up to `limit` and short-circuits immediately
/// on overflow so arbitrarily large nested `String`/`Vec` payloads are rejected in O(limit)
/// time without retaining or allocating them (`MCP-INV-003`).
struct BoundedByteCounter {
    count: usize,
    limit: usize,
}

impl std::fmt::Write for BoundedByteCounter {
    fn write_str(&mut self, s: &str) -> std::fmt::Result {
        self.count = self.count.saturating_add(s.len());
        if self.count > self.limit {
            Err(std::fmt::Error)
        } else {
            Ok(())
        }
    }
}

impl ServiceRequest {
    /// Whether this request mutates the owner's document or history.
    pub const fn is_mutating(&self) -> bool {
        matches!(
            self,
            Self::ExecuteEdit { .. }
                | Self::ExecuteBatch { .. }
                | Self::Undo { .. }
                | Self::Redo { .. }
        )
    }

    /// Enforce `limit` across inline storage AND all nested owned heap allocations in
    /// O(`limit`) time with zero heap allocation (`MCP-INV-003`).
    pub fn check_within_bytes(&self, limit: usize) -> Result<usize, ServiceError> {
        let base = size_of::<Self>();
        if base > limit {
            return Err(ServiceError::RequestTooLarge { bytes: base, limit });
        }
        let mut counter = BoundedByteCounter { count: base, limit };
        if write!(&mut counter, "{self:?}").is_err() {
            return Err(ServiceError::RequestTooLarge {
                bytes: counter.count,
                limit,
            });
        }
        Ok(counter.count)
    }

    /// Verify both route AND effect grants for this request (`MCP-INV-002`).
    /// For batches, verifies `direct_edit`, `batch_edit`, `1..=MAX_BATCH_OPERATIONS`
    /// cardinality, and EVERY member's effect before any execution.
    pub(crate) fn authorize(&self, grants: ServiceGrants) -> Result<(), ServiceError> {
        match self {
            Self::ProjectOverview => {
                if !grants.routes.discover {
                    return Err(ServiceError::Denied("discover route grant required"));
                }
            }
            Self::ListPatterns { .. }
            | Self::ListInstruments { .. }
            | Self::ListNoteGrids { .. }
            | Self::ListPlacements { .. } => {
                if !grants.routes.discover || !grants.routes.read {
                    return Err(ServiceError::Denied(
                        "discover and read route grants required",
                    ));
                }
            }
            Self::AnalyzePattern { .. } => {
                if !grants.routes.analyze {
                    return Err(ServiceError::Denied("analyze route grant required"));
                }
            }
            Self::InspectArrangement { .. } => {
                if !grants.routes.read || !grants.routes.render_offline {
                    return Err(ServiceError::Denied(
                        "read and render_offline route grants required",
                    ));
                }
            }
            Self::AnalyzePatternAudio { .. } => {
                if !grants.routes.render_offline || !grants.effects.measure_audio {
                    return Err(ServiceError::Denied(
                        "render_offline route and measure_audio effect grants required",
                    ));
                }
            }
            Self::RenderPatternSvg { .. } => {
                if !grants.routes.render_offline
                    || !grants.routes.visualize
                    || !grants.effects.render_svg
                {
                    return Err(ServiceError::Denied(
                        "render_offline, visualize routes and render_svg effect grants required",
                    ));
                }
            }
            Self::ExecuteEdit { operation, .. } => {
                if !grants.routes.direct_edit {
                    return Err(ServiceError::Denied("direct_edit route grant required"));
                }
                grants.check_operation(operation)?;
            }
            Self::ExecuteBatch { operations, .. } => {
                if !grants.routes.direct_edit || !grants.routes.batch_edit {
                    return Err(ServiceError::Denied(
                        "direct_edit and batch_edit route grants required",
                    ));
                }
                if operations.is_empty() || operations.len() > MAX_BATCH_OPERATIONS {
                    return Err(ServiceError::InvalidRequest(
                        "atomic batch must contain 1..=32 operations",
                    ));
                }
                for op in operations {
                    grants.check_operation(op)?;
                }
            }
            Self::Undo { .. } | Self::Redo { .. } => {
                if !grants.routes.direct_edit || !grants.effects.undo_redo {
                    return Err(ServiceError::Denied(
                        "direct_edit route and undo_redo effect grants required",
                    ));
                }
            }
        }
        Ok(())
    }
}

impl ServiceResponse {
    /// Estimate the retained reply footprint (inline + owned heap allocations) for
    /// `MCP-INV-003` reply custody checks.
    pub fn estimated_bytes(&self) -> usize {
        let base = size_of::<Self>();
        match self {
            Self::ProjectOverview(_) | Self::ArrangementInspected { .. } => base,
            Self::Edited(receipt) => base.saturating_add(
                receipt
                    .runtime_scheduling_warning
                    .as_ref()
                    .map_or(0, String::len),
            ),
            Self::Patterns(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<PatternId>()))
            }
            Self::Instruments(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<InstrumentId>()))
            }
            Self::NoteGrids(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<GraphId>()))
            }
            Self::Placements(page) => {
                base.saturating_add(page.items.len().saturating_mul(size_of::<PlacementId>()))
            }
            Self::PatternAnalysis(report) => base
                .saturating_add(
                    report
                        .symbolic
                        .pitch_classes()
                        .len()
                        .saturating_mul(size_of::<PitchClass>()),
                )
                .saturating_add(
                    report
                        .symbolic
                        .chord_candidates()
                        .len()
                        .saturating_mul(size_of::<ChordCandidate>()),
                )
                .saturating_add(
                    report
                        .symbolic
                        .scale_candidates()
                        .len()
                        .saturating_mul(size_of::<ScaleCandidate>()),
                ),
            Self::PatternAudioMeasurement(m) => base.saturating_add(
                m.playback_diagnostics
                    .len()
                    .saturating_mul(size_of::<PatternPlaybackDiagnostic>()),
            ),
            Self::PatternSvg(artifact) => base.saturating_add(artifact.svg.len()),
        }
    }
}

fn check_revision(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
) -> Result<ProjectRevision, ServiceError> {
    let actual = snapshot.revision();
    if actual.expected() != expected {
        return Err(ServiceError::StaleRevision { expected, actual });
    }
    Ok(actual)
}

fn paginate_ids<Id: Copy + PartialEq>(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    cursor: Option<PageCursor<Id>>,
    page_size: PageSize,
    all_ids: &[Id],
) -> Result<IdPage<Id>, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let start_index = if let Some(c) = cursor {
        if c.revision() != revision {
            return Err(ServiceError::StaleRevision {
                expected: c.revision().expected(),
                actual: revision,
            });
        }
        let Some(pos) = all_ids.iter().position(|id| *id == c.after()) else {
            return Err(ServiceError::InvalidCursor);
        };
        pos + 1
    } else {
        0
    };
    let limit = page_size.get();
    let remaining = all_ids.get(start_index..).unwrap_or(&[]);
    let take = remaining.len().min(limit);
    let items = remaining[..take].to_vec();
    let next = if remaining.len() > take {
        items
            .last()
            .copied()
            .map(|last| PageCursor::new(revision, last))
    } else {
        None
    };
    Ok(IdPage {
        document: DocumentHandle::from_revision(revision),
        revision,
        total: EntityCount::new(all_ids.len()),
        items,
        next,
    })
}

fn render_pattern_pcm(
    snapshot: &ProjectSnapshot,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    max_frames: RenderFrameLimit,
) -> Result<
    (
        Vec<f32>,
        usize,
        OutputDigest,
        Vec<PatternPlaybackDiagnostic>,
    ),
    ServiceError,
> {
    let mut player =
        PatternLoopPlayback::prepare_pattern(snapshot, pattern, instrument, sample_rate)
            .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
    let diagnostics = player.diagnostics().to_vec();
    let loop_frames = usize::try_from(player.clock().loop_frames().as_u64()).map_err(|_| {
        ServiceError::Execution(bounded_error_text("pattern loop frame count exceeds usize"))
    })?;
    let frames = loop_frames.min(max_frames.get());
    let mut pcm = vec![0.0f32; frames * 2];
    let mut offset = 0usize;
    let block_frames = 512usize;
    while offset < frames {
        let chunk = (frames - offset).min(block_frames);
        let slice = &mut pcm[offset * 2..(offset + chunk) * 2];
        let _progress = player
            .render(slice)
            .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
        offset += chunk;
    }
    player
        .interrupt()
        .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
    let mut hasher = Sha256::new();
    for sample in &pcm {
        hasher.update(sample.to_le_bytes());
    }
    let digest = OutputDigest::from_sha256(hasher.finalize().into());
    Ok((pcm, frames, digest, diagnostics))
}

fn execute_analyze_pattern(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    pattern: PatternId,
) -> Result<PatternAnalysisReport, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let symbolic = analyze_pattern(
        snapshot,
        pattern,
        SymbolicLimits {
            notes: AuthoredNoteCount::new(MAX_SYMBOLIC_NOTES),
        },
    )
    .map_err(|err| ServiceError::Execution(bounded_error_text(err.to_string())))?;
    let doc = snapshot.document().data();
    let pat = doc
        .patterns
        .iter()
        .find(|p| p.id == pattern)
        .ok_or_else(|| ServiceError::Execution(bounded_error_text("unknown pattern")))?;
    let window = PatternLoopWindow::full_pattern(pat.length);
    let (source_limits, clock_limits) = offline_export::pattern_source_limits()
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let req = PatternSourceRequest::new(
        pattern,
        SongTick::new(0),
        TransportPass::new(0),
        window.start(),
        window.end(),
        window.end(),
    )
    .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let prepared = snapshot
        .prepare_pattern_source(req, source_limits, clock_limits)
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    let mut realized_interval_count = 0usize;
    let mut suppressed_count = 0usize;
    for disp in prepared.dispositions() {
        match disp {
            synth_project_v2::note_intervals::NoteIntervalDisposition::Interval(_) => {
                realized_interval_count += 1;
            }
            synth_project_v2::note_intervals::NoteIntervalDisposition::Suppressed(_) => {
                suppressed_count += 1;
            }
        }
    }
    Ok(PatternAnalysisReport {
        document: DocumentHandle::from_revision(revision),
        revision,
        pattern,
        symbolic,
        realized_interval_count: EntityCount::new(realized_interval_count),
        suppressed_count: EntityCount::new(suppressed_count),
        stream_rejection_count: EntityCount::new(prepared.stream_rejections().len()),
        script_rejection_count: EntityCount::new(prepared.script_rejections().get()),
        script_diagnostic_count: EntityCount::new(prepared.diagnostics().len()),
    })
}

fn execute_analyze_pattern_audio(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    frames: RenderFrameLimit,
) -> Result<PatternAudioMeasurement, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let (pcm, rendered_frames, pcm_digest, playback_diagnostics) =
        render_pattern_pcm(snapshot, pattern, instrument, sample_rate, frames)?;

    let mut level_meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sample_rate))
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    level_meter.push_interleaved_stereo(&pcm);
    let level = level_meter.reading();

    let mut vectorscope = VectorscopeAnalyzer::new(VectorscopeConfig::default())
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    vectorscope.push_interleaved_stereo(&pcm);
    let stereo = vectorscope.metrics();

    let mut spectrum = SpectrumAnalyzer::new(SpectrumConfig {
        fft_size: FftSize::N2048,
        window: WindowFunction::Hann,
        ..SpectrumConfig::default_for(sample_rate)
    })
    .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    spectrum.push_interleaved_stereo(&pcm);
    spectrum.flush();
    let freqs = spectrum.frequencies_hz();
    let mags = spectrum.magnitudes_db();
    let dominant_frequency = mags
        .iter()
        .enumerate()
        .skip(1)
        .max_by(|(_, a), (_, b)| a.total_cmp(b))
        .and_then(|(bin, &db)| {
            (db > -90.0)
                .then(|| freqs.get(bin).copied())
                .flatten()
                .and_then(|hz| Hertz::new(hz).ok())
        });

    let mut tuner = TunerAnalyzer::new(TunerConfig::default_for(sample_rate))
        .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
    tuner.push_interleaved_stereo(&pcm);
    tuner.flush();
    let estimated_pitch = tuner.estimate().map(|est| est.frequency);
    let rendered_frames = FrameCount::new(u64::try_from(rendered_frames).map_err(|_| {
        ServiceError::Execution(bounded_error_text("rendered frame count overflow"))
    })?);

    Ok(PatternAudioMeasurement {
        document: DocumentHandle::from_revision(revision),
        revision,
        pattern,
        instrument,
        sample_rate,
        rendered_frames,
        pcm_digest,
        level,
        stereo,
        dominant_frequency,
        estimated_pitch,
        playback_diagnostics,
    })
}

fn execute_render_pattern_svg(
    snapshot: &ProjectSnapshot,
    expected: ExpectedRevision,
    pattern: PatternId,
    instrument: InstrumentId,
    sample_rate: DeviceSampleRate,
    frames: RenderFrameLimit,
    view: PatternVizView,
) -> Result<PatternSvgArtifact, ServiceError> {
    let revision = check_revision(snapshot, expected)?;
    let (pcm, rendered_frames, pcm_digest, _) =
        render_pattern_pcm(snapshot, pattern, instrument, sample_rate, frames)?;
    let mut scene = VizScene::new("Pattern Visualization");
    // Bound visualization density so every built-in view fits comfortably inside the
    // `MCP-INV-003` 16 KiB reply custody ceiling.
    match view {
        PatternVizView::WaveformOverview => {
            let mipmap = WaveformMipmap::build(&pcm, 2)
                .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
            let target_buckets = WaveformBucketCount::new(48)
                .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
            let spec = WaveformViewSpec {
                channel: WaveformChannel::new(0),
                start_frame: WaveformFrame::new(0),
                end_frame: WaveformFrame::new(rendered_frames),
                target_buckets,
                playhead_frame: None,
                loop_range: None,
            };
            build_waveform_overview_scene(&mipmap, &spec, &mut scene);
        }
        PatternVizView::Spectrum => {
            let mut analyzer = SpectrumAnalyzer::new(SpectrumConfig {
                fft_size: FftSize::N512,
                window: WindowFunction::Hann,
                ..SpectrumConfig::default_for(sample_rate)
            })
            .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
            analyzer.push_interleaved_stereo(&pcm);
            analyzer.flush();
            build_spectrum_scene(&analyzer, None, &SpectrumViewSpec::default(), &mut scene);
        }
        PatternVizView::LevelMeter => {
            let mut meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sample_rate))
                .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
            meter.push_interleaved_stereo(&pcm);
            let reading = meter.reading();
            build_level_meter_scene(&reading, &LevelMeterViewSpec::default(), &mut scene);
        }
        PatternVizView::Vectorscope => {
            let mut scope = VectorscopeAnalyzer::new(VectorscopeConfig {
                max_points: 128,
                ..VectorscopeConfig::default()
            })
            .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
            scope.push_interleaved_stereo(&pcm);
            build_vectorscope_scene(&scope, &VectorscopeViewSpec::default(), &mut scene);
        }
        PatternVizView::Tuner => {
            let mut tuner = TunerAnalyzer::new(TunerConfig::default_for(sample_rate))
                .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
            tuner.push_interleaved_stereo(&pcm);
            tuner.flush();
            build_tuner_scene(tuner.estimate(), &mut scene);
        }
    }
    let svg = scene.to_svg(640, 240);
    let rendered_frames = FrameCount::new(u64::try_from(rendered_frames).map_err(|_| {
        ServiceError::Execution(bounded_error_text("rendered frame count overflow"))
    })?);
    Ok(PatternSvgArtifact {
        document: DocumentHandle::from_revision(revision),
        revision,
        pattern,
        instrument,
        view,
        rendered_frames,
        pcm_digest,
        svg,
    })
}

pub(crate) struct OwnerExecutionOutcome {
    pub outcome: Result<ServiceResponse, ServiceError>,
    pub committed: bool,
}

fn finish_edit_result(
    before: ProjectRevision,
    expected: ExpectedRevision,
    after_snapshot: ProjectRevision,
    result: ApplicationOperationResult,
    operations_applied: usize,
) -> OwnerExecutionOutcome {
    let scheduling_warning = result
        .scheduling_failure()
        .map(|err| bounded_error_text(err.to_string()));
    let op = result.operation();
    match op.effect() {
        OperationEffect::Complete => OwnerExecutionOutcome {
            outcome: Ok(ServiceResponse::Edited(EditReceipt {
                document: DocumentHandle::from_revision(after_snapshot),
                before,
                after: after_snapshot,
                operations_applied: EntityCount::new(operations_applied),
                created_count: EntityCount::new(op.created().len()),
                runtime_scheduling_warning: scheduling_warning,
            })),
            committed: true,
        },
        OperationEffect::Partial => {
            let message = op.diagnostics().first().map_or_else(
                || "partial document commit".to_owned(),
                |d| bounded_error_text(&d.message),
            );
            OwnerExecutionOutcome {
                outcome: Err(ServiceError::PartialCommit(message)),
                committed: true,
            }
        }
        OperationEffect::None => {
            if op
                .diagnostics()
                .iter()
                .any(|d| d.code == DiagnosticCode::StaleRevision)
            {
                return OwnerExecutionOutcome {
                    outcome: Err(ServiceError::StaleRevision {
                        expected,
                        actual: after_snapshot,
                    }),
                    committed: false,
                };
            }
            let message = op.diagnostics().first().map_or_else(
                || "operation refused".to_owned(),
                |d| bounded_error_text(&d.message),
            );
            OwnerExecutionOutcome {
                outcome: Err(ServiceError::Execution(message)),
                committed: false,
            }
        }
    }
}

fn execute_history<P>(
    owner: &mut ApplicationService<P>,
    expected: ExpectedRevision,
    direction: HistoryDirection,
    grants: ServiceGrants,
) -> OwnerExecutionOutcome {
    let before = match check_revision(owner.read().snapshot(), expected) {
        Ok(rev) => rev,
        Err(err) => {
            return OwnerExecutionOutcome {
                outcome: Err(err),
                committed: false,
            };
        }
    };
    let pos = owner.history_position().get();
    let target_entry = match direction {
        HistoryDirection::Undo => pos.checked_sub(1).and_then(|idx| owner.history().get(idx)),
        HistoryDirection::Redo => owner.history().get(pos),
    };
    if let Some(entry) = target_entry
        && let Err(denial) = grants.check_history_entry(entry)
    {
        return OwnerExecutionOutcome {
            outcome: Err(denial),
            committed: false,
        };
    }
    let prepared =
        match owner.prepare_history_with_origin(expected, direction, OperationOrigin::External) {
            Ok(prepared) => prepared,
            Err(err) => {
                return OwnerExecutionOutcome {
                    outcome: Err(map_admission_error(err)),
                    committed: false,
                };
            }
        };
    let result = match owner.reserve(prepared) {
        ApplicationReservation::Ready(reserved) => reserved.publish().schedule(),
        ApplicationReservation::Refused(res) => res,
        ApplicationReservation::Foreign(_) => {
            return OwnerExecutionOutcome {
                outcome: Err(ServiceError::Execution(bounded_error_text(
                    "foreign history preparation",
                ))),
                committed: false,
            };
        }
    };
    let after = owner.read().snapshot().revision();
    finish_edit_result(before, expected, after, result, 1)
}

/// Execute an authorized [`ServiceRequest`] against the sole [`ApplicationService`] owner.
/// Callers must have verified session liveness, grants, and headless custody mode immediately
/// before invoking this function (`MCP-INV-002`, `MCP-INV-004`).
pub(crate) fn execute_on_owner<P>(
    owner: &mut ApplicationService<P>,
    request: ServiceRequest,
    grants: ServiceGrants,
) -> OwnerExecutionOutcome {
    match request {
        ServiceRequest::ProjectOverview => {
            let read = owner.read();
            let snap = read.snapshot();
            let rev = snap.revision();
            let doc = snap.document().data();
            OwnerExecutionOutcome {
                outcome: Ok(ServiceResponse::ProjectOverview(ProjectOverview {
                    document: DocumentHandle::from_revision(rev),
                    revision: rev,
                    default_tempo: doc.transport.default_tempo,
                    tracks: EntityCount::new(doc.tracks.len()),
                    instruments: EntityCount::new(doc.instruments.len()),
                    patterns: EntityCount::new(doc.patterns.len()),
                    placements: EntityCount::new(doc.placements.len()),
                    note_graphs: EntityCount::new(doc.note_graphs.len()),
                    mod_grids: EntityCount::new(doc.mod_grids.len()),
                })),
                committed: false,
            }
        }
        ServiceRequest::ListPatterns {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<PatternId> = snap
                .document()
                .data()
                .patterns
                .iter()
                .map(|p| p.id)
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::Patterns),
                committed: false,
            }
        }
        ServiceRequest::ListInstruments {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<InstrumentId> = snap
                .document()
                .data()
                .instruments
                .iter()
                .map(|i| i.id)
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::Instruments),
                committed: false,
            }
        }
        ServiceRequest::ListNoteGrids {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<GraphId> = snap
                .document()
                .data()
                .note_graphs
                .iter()
                .map(|g| g.id)
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::NoteGrids),
                committed: false,
            }
        }
        ServiceRequest::ListPlacements {
            expected,
            cursor,
            page_size,
        } => {
            let read = owner.read();
            let snap = read.snapshot();
            let ids: Vec<PlacementId> = snap
                .document()
                .data()
                .placements
                .iter()
                .map(|p| match p {
                    Placement::Pattern(pat) => pat.id,
                    Placement::Automation(auto) => auto.id,
                })
                .collect();
            OwnerExecutionOutcome {
                outcome: paginate_ids(snap, expected, cursor, page_size, &ids)
                    .map(ServiceResponse::Placements),
                committed: false,
            }
        }
        ServiceRequest::AnalyzePattern { expected, pattern } => {
            let snap = owner.read().snapshot().clone();
            OwnerExecutionOutcome {
                outcome: execute_analyze_pattern(&snap, expected, pattern)
                    .map(ServiceResponse::PatternAnalysis),
                committed: false,
            }
        }
        ServiceRequest::InspectArrangement {
            expected,
            sample_rate,
        } => {
            let snap = owner.read().snapshot().clone();
            let outcome = check_revision(&snap, expected).and_then(|revision| {
                offline_export::inspect_arrangement(&snap, sample_rate)
                    .map_err(|e| ServiceError::Execution(bounded_error_text(e.to_string())))?;
                Ok(ServiceResponse::ArrangementInspected {
                    document: DocumentHandle::from_revision(revision),
                    revision,
                    sample_rate,
                })
            });
            OwnerExecutionOutcome {
                outcome,
                committed: false,
            }
        }
        ServiceRequest::AnalyzePatternAudio {
            expected,
            pattern,
            instrument,
            sample_rate,
            frames,
        } => {
            let snap = owner.read().snapshot().clone();
            OwnerExecutionOutcome {
                outcome: execute_analyze_pattern_audio(
                    &snap,
                    expected,
                    pattern,
                    instrument,
                    sample_rate,
                    frames,
                )
                .map(ServiceResponse::PatternAudioMeasurement),
                committed: false,
            }
        }
        ServiceRequest::RenderPatternSvg {
            expected,
            pattern,
            instrument,
            sample_rate,
            frames,
            view,
        } => {
            let snap = owner.read().snapshot().clone();
            OwnerExecutionOutcome {
                outcome: execute_render_pattern_svg(
                    &snap,
                    expected,
                    pattern,
                    instrument,
                    sample_rate,
                    frames,
                    view,
                )
                .map(ServiceResponse::PatternSvg),
                committed: false,
            }
        }
        ServiceRequest::ExecuteEdit {
            expected,
            operation,
        } => {
            let before = match check_revision(owner.read().snapshot(), expected) {
                Ok(rev) => rev,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(err),
                        committed: false,
                    };
                }
            };
            let result = match owner.execute_with_origin(
                expected,
                AtomicEdit::single(operation),
                OperationOrigin::External,
            ) {
                Ok(result) => result,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(map_admission_error(err)),
                        committed: false,
                    };
                }
            };
            let after = owner.read().snapshot().revision();
            finish_edit_result(before, expected, after, result, 1)
        }
        ServiceRequest::ExecuteBatch {
            expected,
            operations,
        } => {
            let before = match check_revision(owner.read().snapshot(), expected) {
                Ok(rev) => rev,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(err),
                        committed: false,
                    };
                }
            };
            let count = operations.len();
            let result = match owner.execute_with_origin(
                expected,
                AtomicEdit::new(operations),
                OperationOrigin::External,
            ) {
                Ok(result) => result,
                Err(err) => {
                    return OwnerExecutionOutcome {
                        outcome: Err(map_admission_error(err)),
                        committed: false,
                    };
                }
            };
            let after = owner.read().snapshot().revision();
            finish_edit_result(before, expected, after, result, count)
        }
        ServiceRequest::Undo { expected } => {
            execute_history(owner, expected, HistoryDirection::Undo, grants)
        }
        ServiceRequest::Redo { expected } => {
            execute_history(owner, expected, HistoryDirection::Redo, grants)
        }
    }
}

/// Exhaustively map typed [`OperationAdmissionError`] variants without string matching.
fn map_admission_error(error: OperationAdmissionError) -> ServiceError {
    match error {
        OperationAdmissionError::CounterExhausted => ServiceError::IdentityExhausted,
        OperationAdmissionError::ForeignPreparation(_)
        | OperationAdmissionError::InitialDocumentLimit
        | OperationAdmissionError::InitialAssetLimit
        | OperationAdmissionError::InitialHistoryLimit
        | OperationAdmissionError::HistoryCapacity
        | OperationAdmissionError::InitialStorageQuote(_) => {
            ServiceError::Execution(bounded_error_text(error.to_string()))
        }
    }
}
