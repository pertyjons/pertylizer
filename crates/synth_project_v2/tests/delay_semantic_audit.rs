//! Bounded legacy material and saved-pass timing observations, not final audio equivalence.
#[path = "support/note_rack_fixture.rs"]
mod canonical_fixture;

use serde::Deserialize;
use serde_json::{Value, json};
use synth_core::{Bpm, MidiNote};
use synth_project_v2::{
    authoring::AllocationAuthority,
    document::ProjectDocument,
    identity::{GraphId, NodeId, PlacementId},
    note_grid::{
        DelayRepeatRequest, DelayTickRequest, NoteDelayVersion, NoteGrid, NoteGridAnalysisLimits,
        NoteGridConfig, NoteGridNode, NoteGridOutput,
    },
    note_sources::NoteSourceCount,
    note_transforms::{NoteMaterialCount, NoteTransformLimits, NoteTransformWork},
    notes::{NoteVelocity, TickSpan},
    occurrence::{LocalNoteTick, PlacementPass, TransportPass},
    patterns::ClipLength,
    sampling::UnitValue,
    timeline::{LoopMode, Placement},
};
use synth_sequencer::{
    ids::{NoteGraphId, NoteId, NoteModuleId, PatternId},
    note::Note,
    note_graph::{HostKey, NoteDelay, NoteGraph, NoteModuleConfig},
    pitch::{Pitch, Velocity},
    time::{Duration, PatternTick},
};

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Corpus {
    format_version: u8,
    scope: String,
    cases: Vec<Case>,
}
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Case {
    name: String,
    spacing: u32,
    repeats: u8,
    feedback: f32,
    source: SourceExpectation,
    native: NativeExpectation,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum SourceExpectation {
    Kernel {
        onsets: Vec<u32>,
        window_end: u32,
        velocity: f32,
        velocity_check: VelocityCheck,
    },
    RetentionOnly,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum NativeExpectation {
    Material { onsets: Vec<u32> },
    StoredOnly,
}
#[derive(Debug, Deserialize)]
#[serde(rename_all = "snake_case")]
enum VelocityCheck {
    ExactBits,
    BuildObservation,
}
#[derive(Debug, Clone, PartialEq)]
struct Observed {
    at: LocalNoteTick,
    duration: TickSpan,
    pitch: MidiNote,
    velocity: NoteVelocity,
}

fn corpus() -> Corpus {
    let corpus: Corpus = serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/delay-semantic-cases.json"
    ))
    .unwrap();
    assert_eq!(corpus.format_version, 2);
    assert_eq!(
        corpus.scope,
        "single_node_kernel_and_unfiltered_material_only"
    );
    assert_eq!(corpus.cases.len(), 17);
    let names: std::collections::BTreeSet<_> =
        corpus.cases.iter().map(|case| case.name.as_str()).collect();
    assert_eq!(names.len(), 17, "duplicate corpus labels");
    let control = corpus
        .cases
        .iter()
        .find(|case| case.name == "positive_control")
        .unwrap();
    assert_eq!(
        (
            control.spacing,
            control.repeats,
            control.feedback.to_bits(),
            kernel_context(control).1.to_bits()
        ),
        (100, 2, 1.0_f32.to_bits(), 1.0_f32.to_bits())
    );
    let SourceExpectation::Kernel { onsets, .. } = &control.source else {
        panic!()
    };
    assert_eq!(onsets, &[0, 100, 200]);
    let NativeExpectation::Material { onsets } = &control.native else {
        panic!()
    };
    assert_eq!(onsets, &[0, 100, 200]);
    corpus
}
fn kernel_context(case: &Case) -> (u32, f32, &VelocityCheck) {
    let SourceExpectation::Kernel {
        window_end,
        velocity,
        velocity_check,
        ..
    } = &case.source
    else {
        panic!("retention-only row has no execution context")
    };
    (*window_end, *velocity, velocity_check)
}

fn sort(notes: &mut [Observed]) {
    notes.sort_by(|a, b| {
        a.at.get()
            .cmp(&b.at.get())
            .then_with(|| a.pitch.as_u8().cmp(&b.pitch.as_u8()))
            .then_with(|| a.duration.as_u64().cmp(&b.duration.as_u64()))
            .then_with(|| {
                a.velocity
                    .as_unit()
                    .as_normalized()
                    .as_f32()
                    .total_cmp(&b.velocity.as_unit().as_normalized().as_f32())
            })
    });
}
fn source_delay(case: &Case) -> NoteDelay {
    let value = json!({"delay_ticks":case.spacing,"repeats":case.repeats,"feedback":case.feedback});
    let delay: NoteDelay = serde_json::from_str(&value.to_string()).unwrap();
    // Legacy defaults/ignored keys must not manufacture a false retention pass.
    assert_eq!(delay.delay_ticks, Duration(case.spacing));
    assert_eq!(delay.repeats, case.repeats);
    assert_eq!(delay.feedback.as_f32().to_bits(), case.feedback.to_bits());
    let saved = serde_json::to_value(delay).unwrap();
    assert_eq!(saved["delay_ticks"], json!(case.spacing));
    assert_eq!(saved["repeats"], json!(case.repeats));
    delay
}
fn native_json(delay: NoteDelay) -> Value {
    // Explicit test projection, not a production import/default reconstruction law.
    json!({"delay":{"version":2,"delay":delay.delay_ticks.0,"repeats":delay.repeats,"feedback":delay.feedback.as_f32()}})
}
fn legacy(case: &Case, delay: NoteDelay) -> Vec<Observed> {
    let node = NoteModuleId::new(1);
    let mut graph = NoteGraph::new(NoteGraphId::new(1), "Single Delay audit");
    graph
        .try_insert_node(node, NoteModuleConfig::NoteDelay(delay))
        .unwrap();
    graph.rebuild_derived().unwrap();
    assert_eq!(graph.node_count(), 1);
    assert_eq!(graph.node(node), Some(&NoteModuleConfig::NoteDelay(delay)));
    assert_eq!(graph.stream_spine(), [node]);
    assert_eq!(graph.stream_output_node(), Some(node));
    let velocity = Velocity::new(kernel_context(case).1);
    assert_eq!(
        velocity.as_f32().to_bits(),
        kernel_context(case).1.to_bits()
    );
    let note = Note::new(
        NoteId(1),
        PatternTick::ZERO,
        Pitch::new(60).unwrap(),
        velocity,
    )
    .with_duration(Duration(960));
    let (baked, dropped) = graph.bake_counted(
        &[note],
        PatternTick(kernel_context(case).0),
        HostKey::from(PatternId::new(1)),
        Bpm::DEFAULT,
        None,
    );
    assert_eq!(dropped, 0, "{}", case.name);
    let dry: Vec<_> = baked
        .iter()
        .filter(|(at, _)| *at == PatternTick::ZERO)
        .collect();
    assert_eq!(dry.len(), 1, "{}: dry onset", case.name);
    let origin = i128::from(dry[0].0.0);
    let mut observed: Vec<_> = baked
        .into_iter()
        .map(|(at, n)| Observed {
            at: LocalNoteTick::new(i128::from(at.0) - origin),
            duration: TickSpan::new(u64::from(n.duration.unwrap().0)),
            pitch: MidiNote::new(n.pitch.as_midi()),
            velocity: NoteVelocity::new(UnitValue::try_from(n.velocity.as_f32()).unwrap()),
        })
        .collect();
    sort(&mut observed);
    observed
}
fn limits() -> NoteTransformLimits {
    NoteTransformLimits {
        graph: NoteGridAnalysisLimits {
            nodes: 8.try_into().unwrap(),
            edges: 8.try_into().unwrap(),
        },
        sources: NoteSourceCount::new(8),
        material: NoteMaterialCount::new(64),
        work: NoteTransformWork::new(10000),
    }
}
fn native_document(case: &Case, config: NoteGridConfig) -> (ProjectDocument, PlacementId) {
    let (mut candidate, assets) = canonical_fixture::fixture();
    assert_eq!(candidate.patterns.len(), 1);
    assert_eq!(candidate.patterns[0].notes.len(), 1);
    assert_eq!(candidate.placements.len(), 1);
    candidate.patterns[0].length = ClipLength::try_from(u64::from(kernel_context(case).0)).unwrap();
    let note = &mut candidate.patterns[0].notes[0];
    assert_eq!(note.start.as_u64(), 0);
    assert_eq!(note.duration, Some(TickSpan::new(960)));
    assert_eq!(note.pitch, MidiNote::new(60));
    assert!(note.note_graph.is_none());
    assert!(!note.legato);
    assert!(note.expression.is_none() && note.ornament.is_none() && note.glide.is_none());
    note.velocity = NoteVelocity::new(UnitValue::try_from(kernel_context(case).1).unwrap());
    assert_eq!(
        note.velocity.as_unit().as_normalized().as_f32().to_bits(),
        kernel_context(case).1.to_bits()
    );
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph: GraphId = batch.allocate().unwrap();
    let node: NodeId = batch.allocate().unwrap();
    candidate.note_graphs.push(NoteGrid {
        id: graph,
        name: "Single Delay audit".into(),
        description: String::new(),
        color: None,
        nodes: vec![NoteGridNode {
            id: node,
            description: String::new(),
            config,
        }],
        edges: vec![],
        output: NoteGridOutput::Node(node),
    });
    candidate.patterns[0].note_graph = Some(graph);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let Placement::Pattern(placement) = &candidate.placements[0] else {
        panic!()
    };
    assert_eq!(placement.start.as_u64(), 0);
    assert_eq!(placement.length_override, None);
    assert_eq!(placement.loop_mode, LoopMode::Clip);
    let placement = placement.id;
    let document = candidate.validate(&assets).unwrap();
    assert_eq!(
        document
            .analyze_note_graph(graph, limits().graph)
            .unwrap()
            .stream_spine(),
        [node]
    );
    (document, placement)
}
fn native(case: &Case, config: NoteGridConfig) -> Vec<Observed> {
    let (document, placement) = native_document(case, config);
    let prepared = document
        .prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            limits(),
        )
        .unwrap();
    let notes = prepared.notes();
    assert!(!notes.is_empty());
    let dry: Vec<_> = notes
        .iter()
        .filter(|n| n.onset() == LocalNoteTick::new(0))
        .collect();
    assert_eq!(dry.len(), 1);
    let origin = dry[0].onset().get();
    let mut observed: Vec<_> = notes
        .iter()
        .map(|n| {
            let relative = n.onset().get() - origin;
            // This is an observation check, not a native placement/window cut law.
            assert!(
                relative >= 0 && relative < i128::from(kernel_context(case).0),
                "{}: excluded material",
                case.name
            );
            Observed {
                at: LocalNoteTick::new(relative),
                duration: n.duration().unwrap(),
                pitch: n.pitch(),
                velocity: n.velocity(),
            }
        })
        .collect();
    sort(&mut observed);
    observed
}
fn onsets(notes: &[Observed]) -> Vec<u32> {
    notes
        .iter()
        .map(|n| u32::try_from(n.at.get()).unwrap())
        .collect()
}
fn report(notes: &[Observed]) -> Value {
    json!(notes.iter().map(|n| json!({"onset":n.at.get(),"duration":n.duration.as_u64(),"pitch":n.pitch.as_u8(),"velocity_bits":n.velocity.as_unit().as_normalized().as_f32().to_bits()})).collect::<Vec<_>>())
}

#[test]
fn controlled_kernel_corpus_observes_retention_reach_gain_and_material_separately() {
    for case in corpus().cases {
        let source = source_delay(&case);
        let old = match &case.source {
            SourceExpectation::Kernel {
                onsets: expected, ..
            } => {
                let observed = legacy(&case, source);
                assert_eq!(&onsets(&observed), expected, "{}", case.name);
                Some(observed)
            }
            SourceExpectation::RetentionOnly => None,
        };
        let decoded = serde_json::from_str::<NoteGridConfig>(&native_json(source).to_string());
        match &case.native {
            NativeExpectation::Material { onsets: expected } => {
                let config = decoded.unwrap();
                let NoteGridConfig::Delay {
                    delay,
                    repeats,
                    feedback,
                    ..
                } = config
                else {
                    panic!()
                };
                assert_eq!(delay.requested(), case.spacing);
                assert_eq!(repeats.requested(), case.repeats);
                assert_eq!(
                    feedback.as_normalized().as_f32().to_bits(),
                    source.feedback.as_f32().to_bits()
                );
                let current = native(&case, config);
                assert_eq!(&onsets(&current), expected, "{}", case.name);
                let old = old
                    .as_ref()
                    .expect("paired kernel/material case has observed source output");
                for note in old {
                    let peer = current
                        .iter()
                        .find(|n| n.at == note.at && n.pitch == note.pitch)
                        .unwrap();
                    assert_eq!(peer.duration, note.duration);
                    if matches!(kernel_context(&case).2, VelocityCheck::ExactBits) {
                        assert_eq!(
                            peer.velocity.as_unit().as_normalized().as_f32().to_bits(),
                            note.velocity.as_unit().as_normalized().as_f32().to_bits(),
                            "{}",
                            case.name
                        );
                    }
                }
                println!(
                    "DELAY_AUDIT {}",
                    json!({"case":case.name,"source":report(old),"native":report(&current),"feedback_bits":source.feedback.as_f32().to_bits()})
                );
            }
            NativeExpectation::StoredOnly => {
                assert!(old.is_none());
                let config = decoded.unwrap();
                assert_eq!(serde_json::to_value(config).unwrap(), native_json(source));
                println!(
                    "DELAY_AUDIT {}",
                    json!({"case":case.name,
                    "source_retention":serde_json::to_value(source).unwrap(),
                    "native_retention":native_json(source)})
                );
            }
        }
    }
}

#[test]
fn gain_cutoff_depends_on_echo_gain_and_not_output_velocity() {
    let data = corpus();
    let unit = data
        .cases
        .iter()
        .find(|c| c.name == "gain_cutoff_unit")
        .unwrap();
    let half = data
        .cases
        .iter()
        .find(|c| c.name == "gain_cutoff_half")
        .unwrap();
    let a = legacy(unit, source_delay(unit));
    let b = legacy(half, source_delay(half));
    assert_eq!(onsets(&a), onsets(&b));
    assert_eq!(onsets(&b), [0, 100, 200, 300, 400, 500, 600]);
    let sixth = b
        .last()
        .unwrap()
        .velocity
        .as_unit()
        .as_normalized()
        .as_f32();
    assert_eq!(sixth.to_bits(), (1.0_f32 / 128.0).to_bits());
    assert!(sixth < 1.0 / 127.0);
}

#[test]
fn every_raw_repeat_request_is_retained_and_uses_the_same_bounded_material_entitlement() {
    let mut case = corpus()
        .cases
        .into_iter()
        .find(|case| case.name == "positive_control")
        .unwrap();
    case.spacing = 100;
    let SourceExpectation::Kernel { window_end, .. } = &mut case.source else {
        panic!()
    };
    *window_end = 7681;
    let mut distinct = std::collections::BTreeSet::new();
    for raw in u8::MIN..=u8::MAX {
        case.repeats = raw;
        let source = source_delay(&case);
        let old = legacy(&case, source);
        let config: NoteGridConfig =
            serde_json::from_str(&native_json(source).to_string()).unwrap();
        let NoteGridConfig::Delay { repeats, .. } = &config else {
            panic!()
        };
        assert_eq!(repeats.requested(), raw);
        assert_eq!(repeats.effective().get(), u32::from(raw.min(16)));
        let saved = serde_json::to_vec(&config).unwrap();
        assert!(distinct.insert(saved.clone()));
        assert_eq!(
            serde_json::from_slice::<NoteGridConfig>(&saved).unwrap(),
            config
        );
        let current = native(&case, config);
        assert_eq!(current.len(), usize::from(raw.min(16)) + 1);
        assert_eq!(current, old, "raw request {raw}");
    }
    assert_eq!(distinct.len(), 256);
}

#[test]
fn parser_defaults_normalization_and_misspelled_fields_are_not_range_evidence() {
    let defaults: NoteDelay = serde_json::from_str("{}").unwrap();
    assert_eq!(defaults, NoteDelay::default());
    assert_eq!(defaults.delay_ticks, Duration(480));
    assert_eq!(defaults.repeats, 3);
    assert_eq!(defaults.feedback.as_f32().to_bits(), 0.6_f32.to_bits());
    let typo: NoteDelay =
        serde_json::from_value(json!({"delay":7681,"repeats":2,"feedback":1.0})).unwrap();
    assert_eq!(typo.delay_ticks, Duration(480));
    assert_eq!(typo.repeats, 2);
    for (raw, effective) in [(-0.5, 0.0_f32), (1.5, 1.0_f32)] {
        let parsed: NoteDelay = serde_json::from_value(json!({"feedback":raw})).unwrap();
        assert_eq!(parsed.feedback.as_f32().to_bits(), effective.to_bits());
        assert!(matches!(
            UnitValue::try_from(raw),
            Err(synth_project_v2::sampling::SamplingError::InvalidUnitValue)
        ));
        let raw_native = json!({"delay":{"version":2,"delay":480,"repeats":3,"feedback":raw}});
        let error = serde_json::from_str::<NoteGridConfig>(&raw_native.to_string()).unwrap_err();
        assert!(
            error
                .to_string()
                .contains(&synth_project_v2::sampling::SamplingError::InvalidUnitValue.to_string())
        );
    }
    assert!(
        serde_json::from_str::<NoteGridConfig>(r#"{"delay":{}}"#)
            .unwrap_err()
            .to_string()
            .contains("missing field")
    );
    assert!(
        serde_json::from_str::<NoteGridConfig>(
            r#"{"delay":{"version":2,"delay_ticks":7681,"repeats":2,"feedback":1.0}}"#
        )
        .unwrap_err()
        .to_string()
        .contains("unknown field")
    );
}

#[test]
fn fixture_schema_refuses_missing_unknown_and_boolean_version_fields() {
    let value: Value = serde_json::from_str(include_str!(
        "../../../plans/v2/inventories/delay-semantic-cases.json"
    ))
    .unwrap();
    let mut extra = value.clone();
    extra["unrecognized"] = json!(true);
    assert!(serde_json::from_value::<Corpus>(extra).is_err());
    let mut missing = value.clone();
    missing["cases"][0]
        .as_object_mut()
        .unwrap()
        .remove("spacing");
    assert!(serde_json::from_value::<Corpus>(missing).is_err());
    let mut boolean = value;
    boolean["format_version"] = json!(true);
    assert!(serde_json::from_value::<Corpus>(boolean).is_err());
}

// Actual arrangement-tick queries, deliberately distinct from the bake walk above.
fn observed_playback_pass(delay: NoteDelay, note: Note, end: PatternTick) -> Vec<Observed> {
    use synth_sequencer::note_processor::{ExpansionBuffer, lookback_pool};
    let mut graph = NoteGraph::new(NoteGraphId::new(1), "Saved playback coverage");
    graph
        .try_insert_node(NoteModuleId::new(1), NoteModuleConfig::NoteDelay(delay))
        .unwrap();
    graph.rebuild_derived().unwrap();
    let mut out = ExpansionBuffer::new();
    let mut pool = lookback_pool();
    let mut notes = Vec::new();
    for tick in 0..end.0 {
        graph.expand_at_tick(
            std::slice::from_ref(&note),
            PatternTick(tick),
            HostKey::from(PatternId::new(1)),
            Bpm::DEFAULT,
            |_| true,
            None,
            Some(&mut pool),
            &mut out,
        );
        assert_eq!(out.dropped(), 0);
        for note in out.notes() {
            notes.push(Observed {
                at: LocalNoteTick::new(i128::from(tick)),
                duration: TickSpan::new(u64::from(note.duration.unwrap().0)),
                pitch: MidiNote::new(note.pitch.as_midi()),
                velocity: NoteVelocity::new(UnitValue::try_from(note.velocity.as_f32()).unwrap()),
            });
        }
    }
    sort(&mut notes);
    notes
}
fn capture(document: &ProjectDocument) -> synth_project_v2::authoring::revision::ProjectSnapshot {
    use synth_project_v2::authoring::revision::{OpenInstanceCount, OpenInstanceRegistry};
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    registry
        .open_with(
            document.candidate(),
            synth_project_v2::assets::CanonicalAssets::default(),
            |bytes| {
                bytes.fill(137);
                Ok(())
            },
        )
        .unwrap()
        .snapshot()
}
fn saved_case() -> Case {
    Case {
        name: "Full playback pass".into(),
        spacing: 10,
        repeats: 1,
        feedback: 1.0,
        source: SourceExpectation::Kernel {
            onsets: vec![],
            window_end: 100,
            velocity: 1.0,
            velocity_check: VelocityCheck::ExactBits,
        },
        native: NativeExpectation::Material { onsets: vec![] },
    }
}
fn observed_native_source(
    source: &synth_project_v2::placement_source::PreparedPlacementSource,
) -> Vec<Observed> {
    use synth_project_v2::note_intervals::NoteIntervalDisposition;
    let mut notes: Vec<_> = source
        .intervals()
        .dispositions()
        .iter()
        .filter_map(|value| {
            let NoteIntervalDisposition::Interval(note) = value else {
                return None;
            };
            Some(Observed {
                at: note.start().as_local_tick(),
                duration: TickSpan::new(
                    u64::try_from(
                        note.end().as_local_tick().get() - note.start().as_local_tick().get(),
                    )
                    .unwrap(),
                ),
                pitch: note.pitch(),
                velocity: note.velocity().as_velocity(),
            })
        })
        .collect();
    sort(&mut notes);
    notes
}
#[test]
fn saved_pass_suppresses_delayed_new_onsets_after_end_but_keeps_natural_release_tail() {
    use synth_project_v2::{
        automation::SongTick, note_clock::NoteClockSegmentCount, notes::ClipTick,
        placement_source::PlacementSourceRequest,
    };
    let mut case = saved_case();
    case.spacing = 20;
    let delay = source_delay(&case);
    let (document, placement) =
        native_document(&case, serde_json::from_value(native_json(delay)).unwrap());
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(90);
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(40));
    let snapshot = capture(
        &candidate
            .validate(&synth_project_v2::assets::CanonicalAssets::default())
            .unwrap(),
    );
    let source = snapshot
        .prepare_placement_source(
            PlacementSourceRequest::new(
                placement,
                PlacementPass::new(0),
                TransportPass::new(0),
                SongTick::new(300),
            ),
            limits(),
            NoteClockSegmentCount::new(8),
        )
        .unwrap();
    let legacy = Note::new(
        NoteId(1),
        PatternTick(90),
        Pitch::new(60).unwrap(),
        Velocity::new(1.0),
    )
    .with_duration(Duration(40));
    let expected = observed_playback_pass(delay, legacy, PatternTick(100));
    assert_eq!(onsets(&expected), [90]);
    assert_eq!(expected[0].duration, TickSpan::new(40));
    assert_eq!(observed_native_source(&source), expected);
    assert_eq!(source.intervals().stream_rejections().len(), 1);
    assert_eq!(
        source.intervals().stream_rejections()[0].onset(),
        LocalNoteTick::new(110)
    );
    assert_eq!(source.revision(), snapshot.revision());
}
#[test]
fn saved_pass_excludes_negative_grace_history_before_delay_without_erasing_raw_context() {
    use synth_project_v2::{
        automation::SongTick,
        note_clock::NoteClockSegmentCount,
        notes::{ClipTick, OrnamentDynamics, OrnamentHitCount, OrnamentPlacement, OrnamentSpacing},
        placement_source::PlacementSourceRequest,
        values::PitchOffset,
    };
    let case = saved_case();
    let delay = source_delay(&case);
    let (document, placement) =
        native_document(&case, serde_json::from_value(native_json(delay)).unwrap());
    let mut candidate = document.candidate();
    let note = &mut candidate.patterns[0].notes[0];
    note.start = ClipTick::new(5);
    note.duration = Some(TickSpan::new(25));
    note.ornament = Some(synth_project_v2::notes::Ornament {
        count: OrnamentHitCount::new(2),
        spacing: TickSpan::new(10),
        spacing_curve: OrnamentSpacing::Even,
        dynamics: OrnamentDynamics::Flat,
        placement: OrnamentPlacement::LeadIn,
        pitch_offset: PitchOffset::try_from(synth_core::Semitones::new(7.0)).unwrap(),
        grace_gate: UnitValue::try_from(0.5).unwrap(),
    });
    let snapshot = capture(
        &candidate
            .validate(&synth_project_v2::assets::CanonicalAssets::default())
            .unwrap(),
    );
    let source = snapshot
        .prepare_placement_source(
            PlacementSourceRequest::new(
                placement,
                PlacementPass::new(0),
                TransportPass::new(0),
                SongTick::new(300),
            ),
            limits(),
            NoteClockSegmentCount::new(8),
        )
        .unwrap();
    let legacy = Note::new(
        NoteId(1),
        PatternTick(5),
        Pitch::new(60).unwrap(),
        Velocity::new(1.0),
    )
    .with_duration(Duration(25))
    .with_ornament(synth_sequencer::note::Ornament {
        count: 2,
        spacing: Duration(10),
        spacing_curve: synth_sequencer::note::OrnamentSpacing::Even,
        dynamics: synth_sequencer::note::OrnamentDynamics::Flat,
        placement: synth_sequencer::note::OrnamentPlacement::LeadIn,
        pitch_offset: synth_core::Semitones::new(7.0),
        grace_gate: synth_core::NormalizedValue::new(0.5),
    });
    let standalone = snapshot
        .document()
        .prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            limits(),
        )
        .unwrap();
    assert!(
        standalone
            .notes()
            .iter()
            .any(|note| note.onset() == LocalNoteTick::new(5) && note.pitch() == MidiNote::new(67)),
        "signed standalone material keeps its explicitly different domain"
    );
    let expected = observed_playback_pass(delay, legacy, PatternTick(100));
    assert_eq!(onsets(&expected), [5, 15]);
    assert!(expected.iter().all(|note| note.pitch == MidiNote::new(60)));
    assert_eq!(observed_native_source(&source), expected);
    assert_eq!(source.intervals().stream_rejections().len(), 1);
    assert_eq!(
        source.intervals().stream_rejections()[0].onset(),
        LocalNoteTick::new(-5)
    );
    assert_eq!(source.intervals().source_intent().raw().len(), 1);
    assert!(
        source
            .intervals()
            .source_intent()
            .ornamented()
            .iter()
            .any(|note| note.onset() == LocalNoteTick::new(-5))
    );
}

#[test]
fn saved_pass_stop_is_explicit_and_component_signed_material_stays_available() {
    use synth_project_v2::{
        automation::SongTick,
        note_clock::NoteClockSegmentCount,
        note_intervals::{NoteIntervalDisposition, NoteIntervalRelease},
        notes::ClipTick,
        placement_source::{PlacementSourceError, PlacementSourceRequest},
    };
    let mut case = saved_case();
    case.spacing = 20;
    let delay = source_delay(&case);
    let (document, placement) =
        native_document(&case, serde_json::from_value(native_json(delay)).unwrap());
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(90);
    candidate.patterns[0].notes[0].duration = Some(TickSpan::new(40));
    let snapshot = capture(
        &candidate
            .validate(&synth_project_v2::assets::CanonicalAssets::default())
            .unwrap(),
    );
    let request = |stop| {
        PlacementSourceRequest::new(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            stop,
        )
    };
    let before = serde_json::to_vec(&snapshot.document().candidate()).unwrap();
    assert!(matches!(
        snapshot.prepare_placement_source(
            request(SongTick::new(99)),
            limits(),
            NoteClockSegmentCount::new(8)
        ),
        Err(PlacementSourceError::StopBeforeEnd { .. })
    ));
    let source = snapshot
        .prepare_placement_source(
            request(SongTick::new(110)),
            limits(),
            NoteClockSegmentCount::new(8),
        )
        .unwrap();
    let NoteIntervalDisposition::Interval(note) = &source.intervals().dispositions()[0] else {
        panic!("positive interval")
    };
    assert_eq!(note.end().as_local_tick(), LocalNoteTick::new(110));
    assert_eq!(note.release(), NoteIntervalRelease::ReleaseBoundary);
    let material = snapshot
        .document()
        .prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            limits(),
        )
        .unwrap();
    assert!(
        material
            .notes()
            .iter()
            .any(|note| note.onset() == LocalNoteTick::new(110)),
        "standalone material has no saved playback selection policy"
    );
    let mut short = limits();
    short.work = NoteTransformWork::new(1);
    assert!(
        snapshot
            .prepare_placement_source(
                request(SongTick::new(300)),
                short,
                NoteClockSegmentCount::new(8)
            )
            .is_err()
    );
    assert_eq!(
        serde_json::to_vec(&snapshot.document().candidate()).unwrap(),
        before
    );
}

#[test]
fn repeated_partial_pass_uses_its_own_origin_and_until_boundary_release() {
    use synth_project_v2::{
        automation::SongTick,
        note_clock::NoteClockSegmentCount,
        note_intervals::{NoteIntervalDisposition, NoteIntervalRelease},
        notes::ClipTick,
        placement_source::{PlacementSourceError, PlacementSourceRequest},
    };
    let case = saved_case();
    let delay = source_delay(&case);
    let (document, placement) =
        native_document(&case, serde_json::from_value(native_json(delay)).unwrap());
    let mut candidate = document.candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(0);
    candidate.patterns[0].notes[0].duration = None;
    let Placement::Pattern(placed) = &mut candidate.placements[0] else {
        panic!("placement")
    };
    placed.loop_mode = LoopMode::Repeat;
    placed.length_override = Some(TickSpan::new(150));
    let snapshot = capture(
        &candidate
            .validate(&synth_project_v2::assets::CanonicalAssets::default())
            .unwrap(),
    );
    let request = PlacementSourceRequest::new(
        placement,
        PlacementPass::new(1),
        TransportPass::new(7),
        SongTick::new(300),
    );
    let source = snapshot
        .prepare_placement_source(request, limits(), NoteClockSegmentCount::new(8))
        .unwrap();
    assert_eq!(
        source.intervals().request().generator_window.start(),
        LocalNoteTick::new(0)
    );
    assert_eq!(
        source.intervals().request().generator_window.end(),
        LocalNoteTick::new(50)
    );
    assert_eq!(
        source.intervals().request().scope.release_boundary(),
        LocalNoteTick::new(200)
    );
    for value in source.intervals().dispositions() {
        let NoteIntervalDisposition::Interval(note) = value else {
            panic!("positive interval")
        };
        assert_eq!(note.release(), NoteIntervalRelease::UntilBoundary);
        assert_eq!(note.end().as_local_tick(), LocalNoteTick::new(200));
        assert_eq!(note.occurrence().placement_pass(), PlacementPass::new(1));
        assert_eq!(note.occurrence().transport_pass(), TransportPass::new(7));
    }
    let exhausted = PlacementSourceRequest::new(
        placement,
        PlacementPass::new(2),
        TransportPass::new(7),
        SongTick::new(300),
    );
    assert!(matches!(
        snapshot.prepare_placement_source(exhausted, limits(), NoteClockSegmentCount::new(8)),
        Err(PlacementSourceError::Binding(_))
    ));
}

#[test]
fn prepared_pass_retains_its_original_capture_after_a_new_revision_is_committed() {
    use synth_project_v2::{
        authoring::revision::{OpenInstanceCount, OpenInstanceRegistry},
        automation::SongTick,
        note_clock::NoteClockSegmentCount,
        notes::ClipTick,
        placement_source::PlacementSourceRequest,
    };
    let case = saved_case();
    let delay = source_delay(&case);
    let (document, placement) =
        native_document(&case, serde_json::from_value(native_json(delay)).unwrap());
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    let mut owner = registry
        .open_with(
            document.candidate(),
            synth_project_v2::assets::CanonicalAssets::default(),
            |bytes| {
                bytes.fill(138);
                Ok(())
            },
        )
        .unwrap();
    let before = owner.snapshot();
    let request = PlacementSourceRequest::new(
        placement,
        PlacementPass::new(0),
        TransportPass::new(0),
        SongTick::new(1200),
    );
    let old = before
        .prepare_placement_source(request, limits(), NoteClockSegmentCount::new(8))
        .unwrap();
    let mut candidate = before.document().candidate();
    candidate.patterns[0].notes[0].start = ClipTick::new(50);
    let prepared = owner
        .prepare(
            before.revision().expected(),
            candidate,
            before.assets().clone(),
        )
        .unwrap();
    let after = owner.commit(prepared).unwrap().snapshot().clone();
    let new = after
        .prepare_placement_source(request, limits(), NoteClockSegmentCount::new(8))
        .unwrap();
    assert_eq!(onsets(&observed_native_source(&old)), [0, 10]);
    assert_eq!(onsets(&observed_native_source(&new)), [50, 60]);
    assert_ne!(old.revision(), new.revision());
    assert_eq!(old.capture().revision(), before.revision());
    drop(owner);
    drop(before);
    drop(after);
    assert_eq!(onsets(&observed_native_source(&old)), [0, 10]);
}

#[test]
fn full_pass_generator_retains_the_earlier_trigger_that_feeds_a_later_echo() {
    use synth_project_v2::{
        automation::SongTick,
        note_clock::NoteClockSegmentCount,
        note_generation::GeneratorWindow,
        note_grid::{NoteGridEdge, NoteInput, NoteSignal},
        note_intervals::{
            NoteIntervalDisposition, NoteIntervalRequest, NoteIntervalScope, NoteOnsetSelection,
        },
        occurrence::NoteOrigin,
        placement_source::PlacementSourceRequest,
    };
    let case = saved_case();
    let generator: NoteGridConfig = serde_json::from_value(json!({"euclidean":{"steps":4,"pulses":4,"rotation":0,"step_length":10,"pitch":60,"velocity":1.0}})).unwrap();
    let (document, placement) = native_document(&case, generator);
    let mut candidate = document.candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let graph = &mut candidate.note_graphs[0];
    let head = graph.nodes[0].id;
    let delay: NodeId = batch.allocate().unwrap();
    graph.nodes.push(NoteGridNode {
        id: delay,
        description: "History consumer".into(),
        config: serde_json::from_value(
            json!({"delay":{"version":2,"delay":20,"repeats":1,"feedback":1.0}}),
        )
        .unwrap(),
    });
    graph.edges.push(NoteGridEdge {
        id: batch.allocate().unwrap(),
        from: head,
        to: delay,
        signal: NoteSignal::Notes,
        input: NoteInput::Notes,
    });
    graph.output = NoteGridOutput::Node(delay);
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let snapshot = capture(
        &candidate
            .validate(&synth_project_v2::assets::CanonicalAssets::default())
            .unwrap(),
    );
    let full = snapshot
        .prepare_placement_source(
            PlacementSourceRequest::new(
                placement,
                PlacementPass::new(0),
                TransportPass::new(0),
                SongTick::new(300),
            ),
            limits(),
            NoteClockSegmentCount::new(8),
        )
        .unwrap();
    let at_eighty: Vec<_> = full
        .intervals()
        .dispositions()
        .iter()
        .filter_map(|value| match value {
            NoteIntervalDisposition::Interval(note)
                if note.start().as_local_tick() == LocalNoteTick::new(80) =>
            {
                Some(note.occurrence().origin())
            }
            _ => None,
        })
        .collect();
    assert_eq!(at_eighty.len(), 2);
    assert!(at_eighty.iter().any(|origin| matches!(origin, NoteOrigin::Generated { trigger, .. } if *trigger == LocalNoteTick::new(60))));
    let start = LocalNoteTick::new(80);
    let end = LocalNoteTick::new(100);
    let narrow = snapshot
        .document()
        .prepare_note_intervals(
            NoteIntervalRequest {
                placement,
                placement_pass: PlacementPass::new(0),
                transport_pass: TransportPass::new(0),
                generator_window: GeneratorWindow::new(start, end).unwrap(),
                scope: NoteIntervalScope::new(
                    NoteOnsetSelection::new(start, end).unwrap(),
                    LocalNoteTick::new(300),
                )
                .unwrap(),
            },
            limits(),
            NoteClockSegmentCount::new(8),
        )
        .unwrap();
    assert_eq!(narrow.dispositions().iter().filter(|value| matches!(value, NoteIntervalDisposition::Interval(note) if note.start().as_local_tick() == start)).count(), 1,
        "a narrow component request misses the earlier trigger; it must never certify full saved history");
}

#[test]
fn request_spacing_keeps_full_u32_data_and_uses_only_proven_active_values() {
    for raw in 0..=7681 {
        let request = DelayTickRequest::new(raw);
        let active = request.effective_spacing();
        assert_eq!(active.is_some(), (1..=7680).contains(&raw));
        if let Some(active) = active {
            assert_eq!(active.get(), u64::from(raw));
        }
        assert_eq!(request.requested(), raw);
    }
    for raw in [0, 1, 7680, 7681, 65_535, 1 << 31, u32::MAX - 1, u32::MAX] {
        let request = DelayTickRequest::new(raw);
        let encoded = serde_json::to_string(&request).unwrap();
        assert_eq!(encoded, raw.to_string());
        assert_eq!(
            serde_json::from_str::<DelayTickRequest>(&encoded).unwrap(),
            request
        );
        assert_eq!(request.requested(), raw);
        if raw > 7680 {
            assert_eq!(request.effective_spacing(), None);
        }
    }
}

#[test]
fn source_projection_retains_full_requests_and_distinguishes_defaulted_fields() {
    use synth_project_v2::authoring::saved_note_config::{
        LegacyNoteConfigBytes, LegacyNoteConfigDisposition, LegacyNoteConfigEntries,
        LegacyNoteConfigLimits, SavedLegacyNoteConfig,
    };
    let source_limits = LegacyNoteConfigLimits {
        bytes: LegacyNoteConfigBytes::new(4096),
        step_levels: LegacyNoteConfigEntries::new(32),
        custom_offsets: LegacyNoteConfigEntries::new(32),
    };
    for raw in u8::MIN..=u8::MAX {
        let text =
            json!({"NoteDelay":{"delay_ticks":u32::MAX,"repeats":raw,"feedback":0.5}}).to_string();
        let legacy: NoteDelay = serde_json::from_str(
            &json!({"delay_ticks":u32::MAX,"repeats":raw,"feedback":0.5}).to_string(),
        )
        .unwrap();
        let projection = SavedLegacyNoteConfig::parse(&text, source_limits)
            .unwrap()
            .project()
            .unwrap();
        let NoteGridConfig::Delay {
            version: NoteDelayVersion,
            delay,
            repeats,
            feedback,
        } = projection.config()
        else {
            panic!()
        };
        assert_eq!(delay.requested(), legacy.delay_ticks.0);
        assert_eq!(repeats.requested(), legacy.repeats);
        assert_eq!(
            feedback.as_normalized().as_f32().to_bits(),
            legacy.feedback.as_f32().to_bits()
        );
        assert_eq!(delay.effective_spacing(), None);
        let fields = projection.receipt().fields();
        for (field, expected) in [
            ("delay_ticks", u32::MAX.to_string()),
            ("repeats", raw.to_string()),
        ] {
            let row = fields.iter().find(|row| row.field() == field).unwrap();
            assert_eq!(row.raw(), Some(expected.as_str()));
            assert_eq!(row.projected(), expected);
            assert_eq!(row.disposition(), LegacyNoteConfigDisposition::Retained);
        }
    }
    let defaults = SavedLegacyNoteConfig::parse(r#"{"NoteDelay":{}}"#, source_limits)
        .unwrap()
        .project()
        .unwrap();
    let NoteGridConfig::Delay {
        delay,
        repeats,
        feedback,
        ..
    } = defaults.config()
    else {
        panic!()
    };
    assert_eq!(delay.requested(), 480);
    assert_eq!(repeats.requested(), 3);
    assert_eq!(
        feedback.as_normalized().as_f32().to_bits(),
        NoteDelay::default().feedback.as_f32().to_bits()
    );
    assert!(
        defaults
            .receipt()
            .fields()
            .iter()
            .all(|row| row.raw().is_none()
                && row.disposition() == LegacyNoteConfigDisposition::Defaulted)
    );
}

#[test]
fn versioned_request_shape_refuses_old_or_incomplete_or_invalid_input() {
    let valid = json!({"delay":{"version":2,"delay":u32::MAX,"repeats":255,"feedback":0.5}});
    let parsed: NoteGridConfig = serde_json::from_str(&valid.to_string()).unwrap();
    assert_eq!(serde_json::to_value(parsed).unwrap(), valid);
    for field in ["version", "delay", "repeats", "feedback"] {
        let mut missing = valid.clone();
        missing["delay"].as_object_mut().unwrap().remove(field);
        assert!(serde_json::from_str::<NoteGridConfig>(&missing.to_string()).is_err());
    }
    for (field, value) in [
        ("version", json!(1)),
        ("version", json!(3)),
        ("version", json!(2.0)),
        ("version", Value::Null),
        ("delay", json!(u64::from(u32::MAX) + 1)),
        ("delay", json!(-1)),
        ("delay", json!(1.5)),
        ("delay", json!(1.0)),
        ("delay", Value::Null),
        ("repeats", json!(256)),
        ("repeats", json!(-1)),
        ("repeats", json!(1.5)),
        ("repeats", json!("255")),
        ("repeats", Value::Null),
        ("unknown", json!(0)),
    ] {
        let mut invalid = valid.clone();
        invalid["delay"][field] = value;
        assert!(
            serde_json::from_str::<NoteGridConfig>(&invalid.to_string()).is_err(),
            "{field}"
        );
    }
    assert!(
        serde_json::from_str::<NoteGridConfig>(
            r#"{"delay":{"delay":480,"repeats":3,"feedback":0.5}}"#
        )
        .is_err()
    );
}

#[test]
fn derived_repeat_entitlement_keeps_exact_work_and_material_refusals_atomic() {
    use synth_project_v2::note_transforms::NoteTransformError;
    let mut case = corpus()
        .cases
        .into_iter()
        .find(|case| case.name == "positive_control")
        .unwrap();
    case.spacing = 100;
    let SourceExpectation::Kernel { window_end, .. } = &mut case.source else {
        panic!()
    };
    *window_end = 7681;
    let build = |raw| {
        let config = NoteGridConfig::Delay {
            version: NoteDelayVersion,
            delay: DelayTickRequest::new(100),
            repeats: DelayRepeatRequest::new(raw),
            feedback: UnitValue::try_from(1.0).unwrap(),
        };
        native_document(&case, config)
    };
    let (baseline, placement) = build(16);
    let expected = baseline
        .prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            limits(),
        )
        .unwrap();
    assert_eq!(expected.notes().len(), 17);
    let (document, placement) = build(255);
    let before = serde_json::to_vec(&document).unwrap();
    let prepared = document
        .prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            limits(),
        )
        .unwrap();
    assert_eq!(prepared.notes(), expected.notes());
    assert_eq!(prepared.work(), expected.work());
    let exact = NoteTransformLimits {
        material: NoteMaterialCount::new(17),
        work: prepared.work(),
        ..limits()
    };
    let retry = || {
        document.prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            exact,
        )
    };
    assert_eq!(retry().unwrap(), prepared);
    let less_material = NoteTransformLimits {
        material: NoteMaterialCount::new(16),
        ..exact
    };
    assert!(matches!(
        document.prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            less_material
        ),
        Err(NoteTransformError::Material { .. })
    ));
    assert!(prepared.work().get() > 0);
    let less_work = NoteTransformLimits {
        work: NoteTransformWork::new(prepared.work().get() - 1),
        ..exact
    };
    assert!(matches!(
        document.prepare_note_transforms(
            placement,
            PlacementPass::new(0),
            TransportPass::new(0),
            less_work
        ),
        Err(NoteTransformError::Work { .. })
    ));
    assert_eq!(retry().unwrap(), prepared);
    assert_eq!(serde_json::to_vec(&document).unwrap(), before);
}
