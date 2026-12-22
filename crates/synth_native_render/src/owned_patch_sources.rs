//! Full captured source bodies become projected exact notes for the real owned graph.
use super::timing_sites::{NativeTimingSite, is_timing_site};
use super::*;
use synth_engine_v2::{
    articulation::{
        GlideInterpolation as EngineGlideInterpolation, GlideSource as EngineGlideSource,
        NoteArticulation, NoteGlideIntent, NoteVibratoIntent, VibratoShape as EngineVibratoShape,
    },
    quantities::{Hertz, MidiNote, Seconds, Semitones, Velocity},
    schedule::exact::notes::{ExactNoteTarget, ProjectedNoteIntent, admit_projected_notes},
    tempo::{
        Bpm, MusicalTick, TempoChange, TempoMap,
        projection::{IntervalProjectionInput, ProjectionInterval, project_intervals},
    },
};
use synth_project_v2::{
    note_intervals::NoteIntervalDisposition,
    occurrence::{LocalNoteTick, LogicalNoteOccurrence},
    transport::TempoShape,
};
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceFilter {
    KeyRange,
    InstanceTranspose,
}
#[derive(Debug)]
pub struct NativeIntent {
    source: NoteIntervalDisposition,
    target: Option<ExactNoteTarget>,
    filter: Option<VoiceFilter>,
}
#[allow(clippy::cast_possible_truncation)]
pub(super) fn transpose_note(
    note: synth_core_v2::MidiNote,
    semitones: synth_core_v2::Semitones,
) -> Option<synth_core_v2::MidiNote> {
    let offset = semitones.as_f32().round();
    // No key on the MIDI keyboard can survive a larger offset.
    if !(-127.0..=127.0).contains(&offset) {
        return None;
    }
    let shifted = i16::from(note.as_u8()) + offset as i16;
    u8::try_from(shifted)
        .ok()
        .and_then(|raw| synth_core_v2::MidiNote::new(raw).ok())
}
#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub(crate) enum ArticulationMappingError {
    #[error("glide source pitch out of MIDI range after placement transpose")]
    PlacementGlidePitchOutOfRange,
    #[error("glide source pitch out of MIDI range after instrument transpose")]
    InstrumentGlidePitchOutOfRange,
    #[error(transparent)]
    Quantity(#[from] synth_core_v2::UnitError),
    #[error(transparent)]
    Articulation(#[from] synth_engine_v2::articulation::ArticulationError),
}

pub(crate) fn build_note_articulation(
    note: &synth_project_v2::note_intervals::PreparedNoteInterval,
    placement_transpose: Option<synth_core_v2::Semitones>,
    instrument_transpose: synth_core_v2::Semitones,
) -> std::result::Result<NoteArticulation, ArticulationMappingError> {
    let glide = if let Some(authored) = note.glide() {
        let from = match authored.from {
            synth_project_v2::notes::GlideFrom::Semitones(offset) => {
                EngineGlideSource::Relative(Semitones::new(offset.as_semitones().as_f32())?)
            }
            synth_project_v2::notes::GlideFrom::Pitch(source_pitch) => {
                let placed_src = match placement_transpose {
                    Some(shift) => transpose_note(source_pitch, shift)
                        .ok_or(ArticulationMappingError::PlacementGlidePitchOutOfRange)?,
                    None => source_pitch,
                };
                let inst_src = transpose_note(placed_src, instrument_transpose)
                    .ok_or(ArticulationMappingError::InstrumentGlidePitchOutOfRange)?;
                EngineGlideSource::Key(MidiNote::new(inst_src.as_u8())?)
            }
        };
        let duration = Seconds::new(authored.time.as_milliseconds().as_f32() / 1000.0)?;
        let interpolation = match authored.interpolation {
            synth_project_v2::notes::GlideInterpolation::Continuous => {
                EngineGlideInterpolation::Continuous
            }
            synth_project_v2::notes::GlideInterpolation::Stepped => {
                EngineGlideInterpolation::Stepped
            }
        };
        Some(NoteGlideIntent::new(from, duration, interpolation)?)
    } else {
        None
    };

    let vibrato = if let Some(authored) = note.vibrato() {
        let depth = Semitones::new(authored.depth.as_semitones().as_f32())?;
        let rate = Hertz::new(authored.rate.as_hertz().as_f32())?;
        let fade_in = Seconds::new(authored.delay.as_milliseconds().as_f32() / 1000.0)?;
        let shape = match authored.shape {
            synth_project_v2::notes::VibratoShape::Sine => EngineVibratoShape::Sine,
            synth_project_v2::notes::VibratoShape::Triangle => EngineVibratoShape::Triangle,
            synth_project_v2::notes::VibratoShape::Square => EngineVibratoShape::Square,
            synth_project_v2::notes::VibratoShape::Saw => EngineVibratoShape::Saw,
        };
        Some(NoteVibratoIntent::new(depth, rate, fade_in, shape)?)
    } else {
        None
    };

    Ok(NoteArticulation {
        legato: note.legato(),
        glide,
        vibrato,
    })
}

impl NativeIntent {
    pub const fn source(&self) -> &NoteIntervalDisposition {
        &self.source
    }
    pub const fn voice_filter(&self) -> Option<VoiceFilter> {
        self.filter
    }
}
impl ProjectedNoteIntent for NativeIntent {
    const ADMITS_MONOPHONIC: bool = true;
    type LogicalKey = LogicalNoteOccurrence;
    fn logical_key(&self) -> &Self::LogicalKey {
        self.source.shaped_intent().occurrence()
    }
    fn target(&self) -> Option<ExactNoteTarget> {
        self.target
    }
}
impl NativeIntent {
    fn prepare(
        source: NoteIntervalDisposition,
        placed: &PatternPlacement,
        instance: &InstrumentInstance,
        target: NoteSlot,
    ) -> Result<Self> {
        let mut filter = None;
        let target = if let NoteIntervalDisposition::Interval(note) = &source {
            // V1's
            // arrangement fallback differs from the instance's rejecting transpose.
            let placed_key = transpose_note(note.pitch(), placed.transpose.as_semitones())
                .unwrap_or(note.pitch());
            if !instance.performance.key_range.holds(placed_key) {
                filter = Some(VoiceFilter::KeyRange);
                None
            } else if let Some(key) =
                transpose_note(placed_key, instance.performance.transpose.as_semitones())
            {
                let articulation = build_note_articulation(
                    note,
                    Some(placed.transpose.as_semitones()),
                    instance.performance.transpose.as_semitones(),
                )
                .map_err(|err| match err {
                    ArticulationMappingError::PlacementGlidePitchOutOfRange => unsupported(
                        placed.id,
                        "glide source pitch out of MIDI range after placement transpose",
                    ),
                    ArticulationMappingError::InstrumentGlidePitchOutOfRange => unsupported(
                        placed.id,
                        "glide source pitch out of MIDI range after instrument transpose",
                    ),
                    ArticulationMappingError::Quantity(e) => e.into(),
                    ArticulationMappingError::Articulation(e) => e.into(),
                })?;
                Some(
                    ExactNoteTarget::new(
                        target,
                        checked(MidiNote::new(key.as_u8()))?,
                        checked(Velocity::new(
                            note.velocity()
                                .as_velocity()
                                .as_unit()
                                .as_normalized()
                                .as_f32(),
                        ))?,
                    )
                    .with_articulation(articulation),
                )
            } else {
                filter = Some(VoiceFilter::InstanceTranspose);
                None
            }
        } else {
            None
        };
        Ok(Self {
            source,
            target,
            filter,
        })
    }
}
pub(super) fn tempo(
    snapshot: &ProjectSnapshot,
    host: HostProfile,
    limit: NoteClockSegmentCount,
) -> Result<TempoMap> {
    checked(synth_script_v2::validate_portable_note_environment())?;
    let transport = &snapshot.document().data().transport;
    let baseline = usize::from(
        transport
            .tempo_changes
            .first()
            .map(|change| change.at.as_u64())
            != Some(0),
    );
    let required = transport
        .tempo_changes
        .len()
        .checked_add(baseline)
        .ok_or(Fault::Overflow("tempo segments"))?;
    if required > limit.get() {
        return Err(Fault::ClockSegments {
            required: NoteClockSegmentCount::new(required),
            limit,
        });
    }
    let mut changes = source_storage::reserve(
        source_storage::SourceStorageEntries::new(transport.tempo_changes.len()),
        "tempo changes",
    )?;
    for change in &transport.tempo_changes {
        let at = MusicalTick::new(change.at.as_u64());
        let bpm = checked(Bpm::new(change.bpm.as_f64()))?;
        let change = match change.shape {
            TempoShape::Step => TempoChange::step(at, bpm),
            TempoShape::LinearPeriod => TempoChange::ramp(at, bpm),
        };
        source_storage::push(&mut changes, change, "tempo changes")?;
    }
    checked(TempoMap::new(
        checked(Bpm::new(transport.default_tempo.as_f64()))?,
        &changes,
        host.capabilities().sample_rate(),
    ))
}
fn accumulate(total: &mut usize, amount: usize, field: &'static str) -> Result<()> {
    *total = total.checked_add(amount).ok_or(Fault::Overflow(field))?;
    Ok(())
}
// Conservative admitted-site metadata, not a claim that every site emitted an event.
fn note_timing_sites(
    snapshot: &ProjectSnapshot,
    placed: &PatternPlacement,
    limits: &NativeLimits,
) -> Result<NativeSet<NativeTimingSite>> {
    let entries = TimingSiteStorageQuote::placement_entries(snapshot, placed, limits)?;
    let mut sites = NativeSet::prepare(entries, "placement timing sites")?;
    let data = snapshot.document().data();
    let pattern = checked(
        snapshot
            .document()
            .analyze_pattern_note_graph(placed.pattern, limits.source.graph),
    )?;
    for source in pattern.seeded_sources() {
        let Some(graph_id) = source.note_graph else {
            continue;
        };
        let graph = data
            .note_graphs
            .iter()
            .find(|g| g.id == graph_id)
            .ok_or_else(|| unsupported(graph_id, "note graph"))?;
        let analysis = checked(
            snapshot
                .document()
                .analyze_note_graph(graph_id, limits.source.graph),
        )?;
        for node in analysis.stream_spine() {
            let config = graph
                .nodes
                .iter()
                .find(|n| n.id == *node)
                .ok_or_else(|| unsupported(*node, "note graph node"))?;
            if is_timing_site(&config.config) {
                sites.insert((source.note, graph_id, *node))?;
            }
        }
    }
    Ok(sites)
}

pub(super) enum InstrumentTargets {
    Single {
        instrument: InstrumentId,
        slot: NoteSlot,
    },
    Project(NativeBindings<InstrumentId, NoteSlot>),
}
impl InstrumentTargets {
    fn for_instrument(&self, instrument: InstrumentId) -> Result<NoteSlot> {
        match self {
            Self::Single {
                instrument: expected,
                slot,
            } if *expected == instrument => Ok(*slot),
            Self::Project(targets) => targets
                .get(&instrument)
                .copied()
                .ok_or_else(|| unsupported(instrument, "compiled instrument target")),
            Self::Single { .. } => Err(unsupported(
                instrument,
                "foreign compiled instrument target",
            )),
        }
    }
    #[cfg(all(test, feature = "mixed-source-rehearsal"))]
    fn live_target(&self) -> Option<NoteSlot> {
        match self {
            Self::Single { slot, .. } => Some(*slot),
            Self::Project(_) => None,
        }
    }
}

pub(super) fn compile(
    snapshot: &ProjectSnapshot,
    requests: &[PlacementSourceRequest],
    host: HostProfile,
    limits: NativeLimits,
    policy: MixPolicy,
    ownership: VoiceOwnership,
) -> Result<NativeProgram> {
    check_pcm_profile(host, &limits)?;
    let bindings = compiler_bindings(snapshot, requests, &limits)?;
    let timing_quote = TimingSiteStorageQuote::for_requests(snapshot, requests, &limits)?;
    let (source_quote, mut graph) = match bindings {
        CompilerBindings::Single(binding) => {
            let source_quote = SourceAssemblyStorageQuote::for_binding(
                snapshot,
                &binding,
                requests,
                &limits,
                timing_quote,
                ownership,
            )?;
            let graph = lower_graph(snapshot, &binding, host, &limits, policy, ownership)?
                .map_target(|slot| InstrumentTargets::Single {
                    instrument: binding.instance.id,
                    slot,
                });
            (source_quote, graph)
        }
        CompilerBindings::Project(input) => {
            let quote =
                project_graph::ProjectGraphQuote::for_compiler(input, &limits, policy, ownership)?;
            let sources = SourceAssemblyStorageQuote::for_project(
                snapshot,
                requests,
                &limits,
                timing_quote,
                quote,
            )?;
            let graph = project_graph::compile(snapshot, requests, host, &limits, policy)?
                .map_target(InstrumentTargets::Project);
            (sources, graph)
        }
    };
    source_quote.validate_plan(&graph.plan)?;
    let map = tempo(snapshot, host, limits.clock)?;
    let mut contexts = source_storage::reserve(source_quote.context_entries(), "source contexts")?;
    let mut native_timing_sites =
        NativeSet::prepare(timing_quote.global_entries(), "global timing sites")?;
    let mut inputs = source_storage::reserve(source_quote.input_entries(), "source inputs")?;
    let mut dispositions =
        source_storage::reserve(source_quote.disposition_entries(), "source dispositions")?;
    for disposition in std::mem::take(&mut graph.dispositions) {
        source_storage::push(&mut dispositions, disposition, "source dispositions")?;
    }
    let mut work = 0_usize;
    let mut material = 0_usize;
    let mut raw = 0_usize;
    for request in requests {
        let placed = source_placement(snapshot, request)?;
        let instrument = project_graph::requested_instance(snapshot, request)?;
        let instance = snapshot
            .document()
            .data()
            .instruments
            .iter()
            .find(|instance| instance.id == instrument)
            .ok_or_else(|| unsupported(instrument, "source instrument"))?;
        let target = graph.target.for_instrument(instrument)?;
        let source = snapshot
            .prepare_placement_source(*request, limits.source, limits.clock)
            .map_err(|source| Fault::Source {
                placement: request.placement(),
                source,
            })?;
        let local_sites = note_timing_sites(snapshot, placed, &limits)?;
        for site in local_sites.iter() {
            native_timing_sites.insert(*site)?;
        }
        // A single local set is live during each merge. Destroy it before the
        // next request, as the quote uses the largest local backing, not a sum.
        drop(local_sites);
        let clock = checked(
            snapshot
                .document()
                .placement_clock_binding(request.placement(), request.placement_pass()),
        )?;
        let (context, bodies) = source.into_compilation_parts();
        accumulate(
            &mut raw,
            context.source().source_intent().raw().len(),
            "combined raw sources",
        )?;
        accumulate(
            &mut raw,
            context.source().source_intent().ornamented().len(),
            "combined ornamented sources",
        )?;
        if raw > limits.source.sources.get() {
            return Err(Fault::Sources {
                required: NoteSourceCount::new(raw),
                limit: limits.source.sources,
            });
        }
        accumulate(
            &mut work,
            context.source().work().get(),
            "combined source work",
        )?;
        if work > limits.source.work.get() {
            return Err(Fault::Work {
                required: NoteTransformWork::new(work),
                limit: limits.source.work,
            });
        }
        for count in [
            context.source().source_intent().raw().len(),
            context.source().source_intent().ornamented().len(),
            context.source().stream_rejections().len(),
            context.source().diagnostics().len(),
            bodies.len(),
        ] {
            accumulate(&mut material, count, "combined source material")?;
        }
        if material > limits.source.material.get() {
            return Err(Fault::Material {
                required: NoteMaterialCount::new(material),
                limit: limits.source.material,
            });
        }
        source_storage::push(
            &mut dispositions,
            Disposition::V1InertPlacementGain(placed.id),
            "source dispositions",
        )?;
        source_storage::push(&mut contexts, context, "source contexts")?;
        for body in bodies {
            let payload = NativeIntent::prepare(body, placed, instance, target)?;
            let input = match (&payload.source, payload.filter) {
                (NoteIntervalDisposition::Interval(note), None) => {
                    let tick = |local: LocalNoteTick| -> Result<MusicalTick> {
                        let absolute = checked(clock.song_tick(local))?;
                        Ok(MusicalTick::new(
                            u64::try_from(absolute.as_i128())
                                .map_err(|_| Fault::Overflow("absolute song tick"))?,
                        ))
                    };
                    let interval = checked(ProjectionInterval::new(
                        tick(note.start().as_local_tick())?,
                        tick(note.end().as_local_tick())?,
                    ))?;
                    IntervalProjectionInput::Interval { interval, payload }
                }
                _ => IntervalProjectionInput::Omitted(payload),
            };
            source_storage::push(&mut inputs, input, "source inputs")?;
        }
    }
    let projection = project_intervals(map, inputs, limits.projection)?;
    let any_mono = snapshot.document().data().instruments.iter().any(|inst| {
        matches!(
            inst.performance.allocation_mode,
            synth_project_v2::document::AllocationMode::Mono
        )
    });
    let per_note_events = if any_mono { 4usize } else { 2usize };
    let reserved_note_events = projection
        .dispositions()
        .iter()
        .filter(|d| {
            matches!(
                d,
                synth_engine_v2::tempo::projection::IntervalProjectionDisposition::Interval(_)
            )
        })
        .count()
        .saturating_mul(per_note_events);
    let controls = automation::collect_events(
        snapshot,
        &graph.plan,
        &graph.authored,
        &graph.derived,
        projection.tempo_map(),
        requests.iter().map(|r| r.stop()).max(),
        source_quote.automation(),
        reserved_note_events,
    )?;
    let notes = if controls.is_empty() {
        admit_projected_notes(&graph.plan, projection, limits.notes)?
    } else {
        synth_engine_v2::schedule::exact::notes::admit_projected_notes_with_controls(
            &graph.plan,
            projection,
            limits.notes,
            &controls,
        )?
    };
    source_storage::push(
        &mut dispositions,
        Disposition::NativeConfiguredNoteResources,
        "source dispositions",
    )?;
    for (note, graph, node) in native_timing_sites.iter().copied() {
        source_storage::push(
            &mut dispositions,
            Disposition::NativeNoteScopeTiming { note, graph, node },
            "source dispositions",
        )?;
    }
    Ok(NativeProgram {
        snapshot: snapshot.clone(),
        plan: std::sync::Arc::new(graph.plan),
        #[cfg(all(test, feature = "mixed-source-rehearsal"))]
        target: graph.target.live_target(),
        notes,
        contexts,
        authored: graph.authored,
        derived: graph.derived,
        lowered_nodes: graph.lowered_nodes,
        lowered_edges: graph.lowered_edges,
        modulations: graph.modulations,
        dispositions,
    })
}

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_sources_original.rs"]
pub(super) mod original;

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_sources_aux_original.rs"]
pub(super) mod aux_original;

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_sources_ir_original.rs"]
pub(super) mod ir_original;

#[cfg(test)]
#[path = "../../synth_project_v2/tests/support/owned_patch_sources_sampler_original.rs"]
pub(super) mod sampler_original;
