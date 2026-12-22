//! Capture-qualified unplaced pattern-pass preparation for loop playback and pattern previews.
//!
//! Runs the exact same canonical V2 note pipeline as [`crate::placement_source`]
//! (ornament expansion, all 12 `NoteGridConfig` node kinds, control graphs, portable
//! scripts, post-graph `accent`/`gate`/`ghost`/`probability` shaping, and interval
//! resolution) directly on an unplaced [`PatternId`] without fabricating a placement.

use crate::{
    authoring::revision::{ProjectRevision, ProjectSnapshot},
    automation::SongTick,
    identity::{PatternId, ProjectNamespace},
    note_clock::{NoteClockSegmentCount, SignedSongTick},
    note_generation::{GeneratorWindow, GeneratorWindowError},
    note_intervals::{
        NoteIntervalDisposition, NoteIntervalError, NoteIntervalScope, NoteOnsetSelection,
    },
    note_script::NoteScriptDiagnostic,
    note_sources::PreparedNoteSources,
    note_transforms::{
        NoteMaterialCount, NotePipelineTarget, NoteTransformLimits, NoteTransformWork,
    },
    notes::ClipTick,
    occurrence::{LocalNoteTick, PlacementPass, TransportPass},
    placement_source::NoteStreamRejection,
};
use thiserror::Error;

/// Validated request to prepare one pass of an unplaced pattern over `[window_start, window_end)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct PatternSourceRequest {
    pattern: PatternId,
    anchor: SongTick,
    transport_pass: TransportPass,
    window_start: ClipTick,
    window_end: ClipTick,
    release_boundary: ClipTick,
}

impl PatternSourceRequest {
    pub fn new(
        pattern: PatternId,
        anchor: SongTick,
        transport_pass: TransportPass,
        window_start: ClipTick,
        window_end: ClipTick,
        release_boundary: ClipTick,
    ) -> Result<Self, PatternSourceError> {
        if window_end <= window_start {
            return Err(PatternSourceError::InvalidWindow {
                start: window_start,
                end: window_end,
            });
        }
        if release_boundary < window_end {
            return Err(PatternSourceError::ReleaseBeforeWindowEnd {
                window_end,
                release_boundary,
            });
        }
        Ok(Self {
            pattern,
            anchor,
            transport_pass,
            window_start,
            window_end,
            release_boundary,
        })
    }

    pub const fn pattern(self) -> PatternId {
        self.pattern
    }

    pub const fn anchor(self) -> SongTick {
        self.anchor
    }

    pub const fn transport_pass(self) -> TransportPass {
        self.transport_pass
    }

    pub const fn window_start(self) -> ClipTick {
        self.window_start
    }

    pub const fn window_end(self) -> ClipTick {
        self.window_end
    }

    pub const fn release_boundary(self) -> ClipTick {
        self.release_boundary
    }
}

#[derive(Debug, Error)]
pub enum PatternSourceError {
    #[error("pattern {pattern:?} is missing")]
    Pattern { pattern: PatternId },
    #[error("pattern window end {end:?} must be strictly greater than start {start:?}")]
    InvalidWindow { start: ClipTick, end: ClipTick },
    #[error("release boundary {release_boundary:?} precedes window end {window_end:?}")]
    ReleaseBeforeWindowEnd {
        window_end: ClipTick,
        release_boundary: ClipTick,
    },
    #[error("source domain failed: {0}")]
    Domain(#[from] GeneratorWindowError),
    #[error("source intervals failed: {0}")]
    Intervals(#[from] NoteIntervalError),
}

/// Immutable capture-qualified canonical note intervals for one pass of an unplaced pattern.
#[derive(Debug, Clone)]
#[must_use]
pub struct PreparedPatternSource {
    capture: ProjectSnapshot,
    namespace: ProjectNamespace,
    request: PatternSourceRequest,
    sources: PreparedNoteSources,
    probability_rejections: NoteMaterialCount,
    script_rejections: NoteMaterialCount,
    diagnostics: Vec<NoteScriptDiagnostic>,
    stream_rejections: Vec<NoteStreamRejection>,
    dispositions: Vec<NoteIntervalDisposition>,
    work: NoteTransformWork,
}

impl PreparedPatternSource {
    pub const fn capture(&self) -> &ProjectSnapshot {
        &self.capture
    }

    pub const fn revision(&self) -> ProjectRevision {
        self.capture.revision()
    }

    pub const fn namespace(&self) -> ProjectNamespace {
        self.namespace
    }

    pub const fn request(&self) -> PatternSourceRequest {
        self.request
    }

    pub fn dispositions(&self) -> &[NoteIntervalDisposition] {
        &self.dispositions
    }

    pub const fn source_intent(&self) -> &PreparedNoteSources {
        &self.sources
    }

    pub const fn probability_rejections(&self) -> NoteMaterialCount {
        self.probability_rejections
    }

    pub const fn script_rejections(&self) -> NoteMaterialCount {
        self.script_rejections
    }

    pub fn stream_rejections(&self) -> &[NoteStreamRejection] {
        &self.stream_rejections
    }

    pub fn diagnostics(&self) -> &[NoteScriptDiagnostic] {
        &self.diagnostics
    }

    pub const fn work(&self) -> NoteTransformWork {
        self.work
    }
}

impl ProjectSnapshot {
    /// Prepare one canonical note pass directly from an unplaced pattern, executing
    /// ornaments, all 12 `NoteGridConfig` node kinds, control graphs, portable scripts,
    /// post-graph `accent`/`gate`/`ghost`/`probability` shaping, and interval resolution.
    pub fn prepare_pattern_source(
        &self,
        request: PatternSourceRequest,
        limits: NoteTransformLimits,
        clock_capacity: NoteClockSegmentCount,
    ) -> Result<PreparedPatternSource, PatternSourceError> {
        let pattern = self
            .document()
            .data()
            .patterns
            .iter()
            .find(|candidate| candidate.id == request.pattern)
            .ok_or(PatternSourceError::Pattern {
                pattern: request.pattern,
            })?;
        let stream_end = pattern.length.as_u64().max(request.window_end.as_u64());
        let local_end = LocalNoteTick::new(i128::from(stream_end));
        let stream_window = GeneratorWindow::new(LocalNoteTick::new(0), local_end)?;
        let selection = NoteOnsetSelection::new(
            LocalNoteTick::new(i128::from(request.window_start.as_u64())),
            LocalNoteTick::new(i128::from(request.window_end.as_u64())),
        )?;
        let scope = NoteIntervalScope::new(
            selection,
            LocalNoteTick::new(i128::from(request.release_boundary.as_u64())),
        )?;
        let target = NotePipelineTarget::Pattern {
            pattern: request.pattern,
            origin: SignedSongTick::new(i128::from(request.anchor.as_u64())),
            local_end,
        };
        let prepared = self.document().prepare_target_note_intervals(
            crate::note_intervals::TargetNoteIntervalRequest {
                target,
                placement_pass: PlacementPass::new(0),
                transport_pass: request.transport_pass,
                generator_window: stream_window,
                scope,
                limits,
                clock_capacity,
                stream_domain: Some(stream_window),
            },
        )?;
        Ok(PreparedPatternSource {
            capture: self.clone(),
            namespace: prepared.namespace,
            request,
            sources: prepared.sources,
            probability_rejections: prepared.probability_rejections,
            script_rejections: prepared.script_rejections,
            diagnostics: prepared.diagnostics,
            stream_rejections: prepared.stream_rejections,
            dispositions: prepared.dispositions,
            work: prepared.work,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        archive::{self, ArchiveLimits, DecodedArchive},
        assets::CanonicalAssets,
        authoring::revision::{OpenInstanceCount, OpenInstanceRegistry},
        identity::{AllocationHighWater, EdgeId, EntityOrdinal, GraphId, NodeId, NoteId},
        note_grid::{
            ChordSelection, ChromaticInterval, GraphEdgeCapacity, GraphNodeCapacity, NoteGrid,
            NoteGridAnalysisLimits, NoteGridConfig, NoteGridEdge, NoteGridNode, NoteGridOutput,
            NoteInput, NoteSignal, PitchClass, ScaleMask, StrumDirection,
        },
        note_sources::NoteSourceCount,
        note_transforms::{NoteMaterialCount, NoteTransformWork},
        notes::{
            Note, NoteExpression, NoteVelocity, Ornament, OrnamentDynamics, OrnamentHitCount,
            OrnamentPlacement, OrnamentSpacing, TickSpan,
        },
        patterns::ClipLength,
        sampling::UnitValue,
        values::{LinearGain, PitchOffset, ProjectSeed},
    };
    use synth_core_v2::{Gain, MidiNote, Semitones};

    fn test_limits() -> (NoteTransformLimits, NoteClockSegmentCount) {
        (
            NoteTransformLimits {
                graph: NoteGridAnalysisLimits {
                    nodes: GraphNodeCapacity::try_from(256).unwrap(),
                    edges: GraphEdgeCapacity::try_from(512).unwrap(),
                },
                sources: NoteSourceCount::new(1024),
                material: NoteMaterialCount::new(4096),
                work: NoteTransformWork::new(262_144),
            },
            NoteClockSegmentCount::new(64),
        )
    }

    fn base_candidate_with_pattern() -> (
        crate::document::ProjectCandidate,
        CanonicalAssets,
        PatternId,
    ) {
        let source = include_bytes!(
            "../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip"
        );
        let DecodedArchive::Native {
            document, assets, ..
        } = archive::decode(&mut std::io::Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
        else {
            panic!("expected native archive");
        };
        let mut candidate = document.into_candidate();
        candidate.seed = Some(ProjectSeed::new(42));
        candidate.placements.clear(); // Explicitly unplaced!
        let pattern = &mut candidate.patterns[0];
        pattern.length = ClipLength::try_from(960).unwrap();
        pattern.notes.clear();
        pattern.note_order.clear();
        let pattern_id = pattern.id;
        candidate.editor.note_lanes.clear();
        (candidate, assets, pattern_id)
    }

    #[test]
    fn unplaced_pattern_runs_note_grid_ornaments_expression_and_scripts() {
        let (mut candidate, assets, pattern_id) = base_candidate_with_pattern();
        let high = candidate.allocation.high_water().as_u64();
        let graph_id = GraphId::try_from(high + 1).unwrap();
        let chord_node = NodeId::try_from(high + 2).unwrap();
        let quant_node = NodeId::try_from(high + 3).unwrap();
        let script_node = NodeId::try_from(high + 4).unwrap();
        let edge1 = EdgeId::try_from(high + 5).unwrap();
        let edge2 = EdgeId::try_from(high + 6).unwrap();
        let note_id = NoteId::try_from(high + 7).unwrap();
        candidate.allocation =
            candidate
                .allocation
                .with_high_water(AllocationHighWater::from_committed_ordinal(
                    EntityOrdinal::try_from(high + 10).unwrap(),
                ));

        candidate.note_graphs.push(NoteGrid {
            id: graph_id,
            name: "Chord + Quantize + Script".to_owned(),
            description: String::new(),
            color: None,
            nodes: vec![
                NoteGridNode {
                    id: chord_node,
                    description: String::new(),
                    config: NoteGridConfig::Chord {
                        intervals: vec![
                            ChromaticInterval::new(0),
                            ChromaticInterval::new(4),
                            ChromaticInterval::new(7),
                        ],
                        strum: TickSpan::new(0),
                        direction: StrumDirection::Up,
                        selection: ChordSelection::All,
                    },
                },
                NoteGridNode {
                    id: quant_node,
                    description: String::new(),
                    config: NoteGridConfig::ScaleQuantize {
                        root: PitchClass::try_from(0).unwrap(),
                        // C major: C, D, E, F, G, A, B (bits 0,2,4,5,7,9,11)
                        mask: ScaleMask::try_from(0b1010_1011_0101).unwrap(),
                    },
                },
                NoteGridNode {
                    id: script_node,
                    description: String::new(),
                    config: NoteGridConfig::Script {
                        source: "out.pitch = note_pitch + 12".to_owned(),
                    },
                },
            ],
            edges: vec![
                NoteGridEdge {
                    id: edge1,
                    from: chord_node,
                    to: quant_node,
                    signal: NoteSignal::Notes,
                    input: NoteInput::Notes,
                },
                NoteGridEdge {
                    id: edge2,
                    from: quant_node,
                    to: script_node,
                    signal: NoteSignal::Notes,
                    input: NoteInput::Notes,
                },
            ],
            output: NoteGridOutput::Node(script_node),
        });

        let pattern = candidate
            .patterns
            .iter_mut()
            .find(|p| p.id == pattern_id)
            .unwrap();
        pattern.note_graph = Some(graph_id);
        pattern.notes.push(Note {
            id: note_id,
            start: ClipTick::new(120),
            duration: Some(TickSpan::new(200)),
            pitch: MidiNote::new(60).unwrap(),
            velocity: NoteVelocity::new(UnitValue::try_from(0.5).unwrap()),
            legato: false,
            glide: None,
            expression: Some(NoteExpression {
                vibrato: None,
                accent: Some(LinearGain::try_from(Gain::new(1.5).unwrap()).unwrap()),
                gate: Some(UnitValue::try_from(0.5).unwrap()),
                ghost: false,
                probability: None,
            }),
            ornament: Some(Ornament {
                count: OrnamentHitCount::new(2),
                spacing: TickSpan::new(20),
                spacing_curve: OrnamentSpacing::Even,
                dynamics: OrnamentDynamics::Flat,
                placement: OrnamentPlacement::OnBeat,
                pitch_offset: PitchOffset::try_from(Semitones::new(1.0).unwrap()).unwrap(),
                grace_gate: UnitValue::try_from(0.5).unwrap(),
            }),
            note_graph: None,
        });
        pattern.note_order.push(note_id);

        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(candidate, assets)
            .unwrap();
        let snapshot = owner.snapshot();
        let (limits, clock_cap) = test_limits();
        let req = PatternSourceRequest::new(
            pattern_id,
            SongTick::new(0),
            TransportPass::new(0),
            ClipTick::new(0),
            ClipTick::new(960),
            ClipTick::new(960),
        )
        .unwrap();
        let prepared = snapshot
            .prepare_pattern_source(req, limits, clock_cap)
            .unwrap();

        let intervals: Vec<_> = prepared
            .dispositions()
            .iter()
            .filter_map(|d| match d {
                NoteIntervalDisposition::Interval(i) => Some(i),
                NoteIntervalDisposition::Suppressed(_) => None,
            })
            .collect();
        // 2 ornament hits * 3 chord tones = 6 intervals, all unplaced (`placement() == None`).
        assert_eq!(intervals.len(), 6);
        assert!(
            intervals
                .iter()
                .all(|i| i.occurrence().placement().is_none())
        );
        // Main hit (onset 120): C4(60)+{0,4,7} -> quantized C major -> +12 -> {72, 76, 79},
        // velocity shaped by accent 1.5 (0.5 * 1.5 = 0.75), duration gated 0.5 (200 -> 100).
        let main_hits: Vec<_> = intervals
            .iter()
            .filter(|i| i.start().as_local_tick() == LocalNoteTick::new(120))
            .collect();
        assert_eq!(main_hits.len(), 3);
        let main_pitches: Vec<u8> = main_hits.iter().map(|i| i.pitch().as_u8()).collect();
        assert_eq!(main_pitches, vec![72, 76, 79]);
        for hit in &main_hits {
            assert_eq!(hit.end().as_local_tick(), LocalNoteTick::new(220));
            assert!(
                (hit.velocity()
                    .as_velocity()
                    .as_unit()
                    .as_normalized()
                    .as_f32()
                    - 0.75)
                    .abs()
                    < 1e-4
            );
        }
    }

    #[test]
    fn pattern_source_request_rejects_invalid_windows_and_missing_pattern() {
        let (candidate, assets, pattern_id) = base_candidate_with_pattern();
        assert!(matches!(
            PatternSourceRequest::new(
                pattern_id,
                SongTick::new(0),
                TransportPass::new(0),
                ClipTick::new(480),
                ClipTick::new(480),
                ClipTick::new(480),
            ),
            Err(PatternSourceError::InvalidWindow { .. })
        ));
        assert!(matches!(
            PatternSourceRequest::new(
                pattern_id,
                SongTick::new(0),
                TransportPass::new(0),
                ClipTick::new(0),
                ClipTick::new(960),
                ClipTick::new(480),
            ),
            Err(PatternSourceError::ReleaseBeforeWindowEnd { .. })
        ));
        let owner = OpenInstanceRegistry::new(OpenInstanceCount::new(1))
            .open(candidate, assets)
            .unwrap();
        let snapshot = owner.snapshot();
        let (limits, clock_cap) = test_limits();
        let missing_id = PatternId::try_from(999_999).unwrap();
        let req = PatternSourceRequest::new(
            missing_id,
            SongTick::new(0),
            TransportPass::new(0),
            ClipTick::new(0),
            ClipTick::new(960),
            ClipTick::new(960),
        )
        .unwrap();
        assert!(matches!(
            snapshot.prepare_pattern_source(req, limits, clock_cap),
            Err(PatternSourceError::Pattern { pattern }) if pattern == missing_id
        ));
    }
}
