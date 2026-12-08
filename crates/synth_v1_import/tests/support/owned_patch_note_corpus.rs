//! Actual saved graph -> original-owner root -> real owned DSP; V1 owns deterministic oracles.
use super::converted_sampler_graph::{CapturedSource, captured_source_with_recipe};
use super::*;
use serde_json::Value;
use synth_project_v2::notes::Note;
use synth_sequencer::{
    note_graph::{HostKey, NoteGraph, NoteModuleConfig, NoteScopeCtx},
    note_processor::{ExpansionBuffer, lookback_pool},
    time::PatternTick,
};
use synth_v1_import::authoring::saved_note_config::LegacyNoteKind;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Scope {
    Pattern,
    Note,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Oracle {
    V1,
    NativeRandom,
    NativeProbability,
    NativeNoteTiming,
}
#[derive(Clone)]
pub(super) struct Recipe {
    kind: LegacyNoteKind,
    scope: Scope,
    oracle: Oracle,
    nodes: Value,
    connections: Value,
    notes: Value,
    rack: Option<Value>,
    shadowed_rack: bool,
    placements: usize,
    pattern_generator: bool,
    repeat_extent: Option<TickSpan>,
    song_start: SongTick,
    pattern_length: TickSpan,
    voices: synth_project_v2::values::VoiceLimit,
    pattern_graph_override: Option<Option<synth_v1_import::authoring::saved_note_pool::LegacyNoteGraphKey>>,
    note_graph_override: Option<Option<synth_v1_import::authoring::saved_note_pool::LegacyNoteGraphKey>>,
    pool_nodes_capacity: synth_v1_import::authoring::saved_note_pool::LegacyNotePoolNodeCount,
    pool_graph_nodes_capacity: synth_v1_import::authoring::saved_note_pool::LegacyNotePoolNodeCount,
    pool_edges_capacity: synth_v1_import::authoring::saved_note_pool::LegacyNotePoolEdgeCount,
    rack_capacity: synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount,
    notes_capacity: synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount,
}
impl Recipe {
    pub(super) fn timeline(&self, raw: &mut Value) {
        if self.placements == 2 {
            let mut second = raw["arrangement"][0].clone();
            second["start"] = json!(3840);
            raw["arrangement"].as_array_mut().unwrap().push(second);
        }
        if let Some(extent) = self.repeat_extent {
            raw["arrangement"][0]["loop_mode"] = json!("repeat");
            raw["arrangement"][0]["length_override"] = json!(extent.as_u64());
            raw["arrangement"][0]["start"] = json!(self.song_start.as_u64());
        }
        raw["patterns"][0]["length"] = json!(self.pattern_length.as_u64());
        raw["patterns"][0]["notes"] = self.notes.clone();
        raw["patterns"][0]["next_note_id"] = json!(self.notes.as_array().unwrap().len());
        raw["patterns"][0]["note_graph"] = if self.rack.is_some() && !self.shadowed_rack {
            Value::Null
        } else {
            json!(0)
        };
        if let Some(rack) = &self.rack {
            raw["patterns"][0]["processors"] = rack.clone();
        }
        if let Some(reference) = self.pattern_graph_override {
            raw["patterns"][0]["note_graph"] =
                reference.map_or(Value::Null, |key| json!(key.get()));
        }
        for note in raw["patterns"][0]["notes"].as_array_mut().unwrap() {
            note["note_graph"] = self.note_graph_override.map_or(json!(1), |reference| {
                reference.map_or(Value::Null, |key| json!(key.get()))
            });
        }
    }
    pub(super) fn pool(&self) -> Value {
        let mut graphs = json!([
            {"id":0,"name":"Same source name","nodes":{}},
            {"id":1,"name":"Same source name","nodes":{}}
        ]);
        let index = usize::from(self.scope == Scope::Note);
        if self.rack.is_none() || self.shadowed_rack {
            graphs[index]["nodes"] = self.nodes.clone();
            graphs[index]["connections"] = self.connections.clone();
        }
        if self.pattern_generator {
            assert_eq!(self.scope, Scope::Note);
            graphs[0]["nodes"] = recipe(LegacyNoteKind::Euclidean, Scope::Pattern).nodes;
        }
        graphs
    }
    pub(super) fn has_rack(&self) -> bool {
        self.rack.is_some()
    }
    pub(super) fn shadowed_rack(&self) -> bool {
        self.shadowed_rack
    }
    pub(super) fn voices(&self) -> synth_project_v2::values::VoiceLimit {
        self.voices
    }
    pub(super) fn notes_capacity(&self) -> synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount{
        self.notes_capacity
    }
    pub(super) fn pool_limits(
        &self,
        configuration: synth_v1_import::authoring::saved_note_config::LegacyNoteConfigLimits,
    ) -> synth_v1_import::authoring::saved_note_pool::LegacyNotePoolLimits {
        use synth_v1_import::authoring::saved_note_pool::*;
        LegacyNotePoolLimits {
            bytes: LegacyNotePoolBytes::new(65536),
            graphs: LegacyNotePoolGraphCount::new(2),
            nodes: self.pool_nodes_capacity,
            nodes_per_graph: self.pool_graph_nodes_capacity,
            edges: self.pool_edges_capacity,
            edges_per_graph: self.pool_edges_capacity,
            configuration,
        }
    }
    pub(super) fn rack_capacity(&self) -> synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount{
        use synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount;
        if self.has_rack() {
            self.rack_capacity
        } else {
            LegacyRetiredStageCount::new(0)
        }
    }
    pub(super) fn rack_stage_count(&self) -> synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount{
        synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount::new(self.rack.as_ref().map_or(0, |rack| rack.as_array().unwrap().len()))
    }
    fn source_notes(&self) -> Vec<synth_sequencer::Note> {
        self.notes
            .as_array()
            .unwrap()
            .iter()
            .map(|raw| {
                let mut raw = raw.clone();
                raw["note_graph"] = json!(1);
                serde_json::from_value(raw).unwrap()
            })
            .collect()
    }
}
fn raw_notes(
    count: u32,
    spacing: synth_sequencer::time::Duration,
    duration: synth_sequencer::time::Duration,
) -> Value {
    Value::Array((0..count).map(|id| json!({"id":id,"start":id.checked_mul(spacing.0).unwrap(),"duration":duration.0,"pitch":69,"velocity":0.5,"track":65535,"lane":255})).collect())
}
pub(super) fn dsp_recipe(pitch: synth_core_v2::MidiNote) -> Recipe {
    let mut recipe = recipe(LegacyNoteKind::ScaleQuantize, Scope::Pattern);
    recipe.nodes["0"]["Processor"]["ScaleQuantize"]["mask"] = json!(4095);
    recipe.pattern_length = TickSpan::new(1000);
    recipe.notes =
        json!([{ "id":0,"start":0,"duration":240,"pitch":pitch.as_u8(),"velocity":1.0 }]);
    recipe
}
fn recipe(kind: LegacyNoteKind, scope: Scope) -> Recipe {
    use LegacyNoteKind::*;
    let mut result = Recipe {
        kind,
        scope,
        oracle: Oracle::V1,
        rack: None,
        shadowed_rack: false,
        placements: 1,
        pattern_generator: false,
        repeat_extent: None,
        song_start: SongTick::new(0),
        pattern_length: TickSpan::new(3840),
        voices: 16.try_into().unwrap(),
        pattern_graph_override: None,
        note_graph_override: None,
        pool_nodes_capacity: synth_v1_import::authoring::saved_note_pool::LegacyNotePoolNodeCount::new(16),
        pool_graph_nodes_capacity: synth_v1_import::authoring::saved_note_pool::LegacyNotePoolNodeCount::new(8),
        pool_edges_capacity: synth_v1_import::authoring::saved_note_pool::LegacyNotePoolEdgeCount::new(16),
        rack_capacity: synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::note_pool::LegacyRetiredStageCount::new(8),
        notes_capacity: synth_v1_import::authoring::copy::legacy_modules::library::instruments::mixer::song::timeline::LegacyNoteCount::new(64),
        nodes: json!({}),
        connections: json!([]),
        notes: raw_notes(
            8,
            synth_sequencer::time::Duration(240),
            synth_sequencer::time::Duration(120),
        ),
    };
    let config = match kind {
        ScaleQuantize => json!({"Processor":{"ScaleQuantize":{"root":0,"mask":1}}}),
        Chord => {
            json!({"Processor":{"Chord":{"intervals":[0,2,4,5,7,9,11,12],"count":8,"strum":8,"direction":"Down"}}})
        }
        Arpeggiator => {
            result.notes = json!([{"id":0,"start":0,"duration":3840,"pitch":60,"velocity":0.5},{"id":1,"start":0,"duration":3840,"pitch":67,"velocity":0.5}]);
            json!({"Processor":{"Arpeggiator":{"rate":{"Ticks":120},"octaves":2,"gate":0.5,"legato":false}}})
        }
        Humanize => {
            result.oracle = Oracle::NativeRandom;
            result.notes = raw_notes(
                32,
                synth_sequencer::time::Duration(120),
                synth_sequencer::time::Duration(60),
            );
            json!({"Processor":{"Humanize":{"velocity":0.5,"gate":0.0,"seed":17}}})
        }
        Euclidean => {
            json!({"Euclidean":{"steps":8,"pulses":3,"rotation":1,"step_len":240,"pitch":65,"velocity":0.6}})
        }
        ProbabilityGate => json!({"ProbabilityGate":{"probability":0.0,"seed":17}}),
        NoteLfo => json!({"NoteLfo":{"shape":"Square","period":480,"phase":0.0,"depth":1.0}}),
        StepLfo => json!({"StepLfo":{"steps":[1.0,0.0],"step_len":240}}),
        Envelope => {
            json!({"NoteEnvelope":{"attack":120,"decay":120,"peak":1.0,"trigger":"SourceOnset"}})
        }
        Script => json!({"NoteScriptTransform":{"source":"out.pitch = 65"}}),
        Delay => {
            result.notes = raw_notes(
                8,
                synth_sequencer::time::Duration(500),
                synth_sequencer::time::Duration(120),
            );
            json!({"NoteDelay":{"delay_ticks":120,"repeats":3,"feedback":0.5}})
        }
        Ratchet => json!({"Ratchet":{"sub_ticks":30,"count":4,"decay":0.5}}),
    };
    result.nodes = json!({"0":config});
    if matches!(kind, NoteLfo | StepLfo | Envelope) {
        result.nodes["1"] = json!({"ProbabilityGate":{"probability":1.0,"seed":17}});
        result.connections = json!([{"from":0,"to":1,"port":"Value","to_input":0}]);
    }
    if kind == Envelope && scope == Scope::Pattern {
        result.nodes = json!({"0":{"NoteDelay":{"delay_ticks":120,"repeats":1,"feedback":1.0}},"1":{"NoteEnvelope":{"attack":0,"decay":120,"peak":1.0,"trigger":"SourceOnset"}},"2":{"ProbabilityGate":{"probability":1.0,"seed":17}}});
        result.connections = json!([{"from":0,"to":2,"port":"NoteStream"},{"from":1,"to":2,"port":"Value","to_input":0}]);
    }
    if scope == Scope::Note && matches!(kind, Delay | Ratchet) {
        result.oracle = Oracle::NativeNoteTiming;
    }
    result
}
#[derive(Debug, Clone, PartialEq)]
struct Event {
    start: ClipTick,
    duration: Option<TickSpan>,
    pitch: MidiNote,
    velocity: NoteVelocity,
}
fn legacy(recipe: &Recipe) -> Vec<Event> {
    legacy_mode(recipe, false)
}
fn legacy_mode(recipe: &Recipe, native_note_timing: bool) -> Vec<Event> {
    legacy_window(recipe, native_note_timing, PatternTick(3840))
}
fn legacy_window(recipe: &Recipe, native_note_timing: bool, end: PatternTick) -> Vec<Event> {
    let (events, dropped) = observe_legacy_window(recipe, native_note_timing, end);
    assert_eq!(
        dropped, 0,
        "zero-drop V1 oracle {:?}/{:?}",
        recipe.kind, recipe.scope
    );
    events
}
// Explicit overflow observation; callers must never mistake drops for parity.
fn observe_legacy_window(
    recipe: &Recipe,
    native_note_timing: bool,
    end: PatternTick,
) -> (Vec<Event>, u32) {
    let mut graphs: Vec<NoteGraph> = serde_json::from_value(recipe.pool()).unwrap();
    for graph in &mut graphs {
        graph.rebuild_derived().unwrap();
        for config in graph.nodes_mut() {
            if let NoteModuleConfig::NoteScriptTransform(script) = config {
                let options = synth_script::compile::CompileOptions {
                    note_event: true,
                    ..Default::default()
                };
                let (program, diagnostics) =
                    synth_script::compile::compile(script.source(), &options);
                assert!(diagnostics.is_empty());
                let program = program.unwrap();
                assert!(program.inputs.is_empty());
                script.set_compiled(Some(std::sync::Arc::new(
                    synth_core::script::BoundScript::new(
                        program.script,
                        vec![],
                        script.source().into(),
                    ),
                )));
                assert!(script.is_compiled());
            }
        }
    }
    let notes = recipe.source_notes();
    let pattern: synth_sequencer::Pattern = serde_json::from_value(json!({"id":0,"name":"Actual source notes","length":recipe.pattern_length.as_u64(),"notes":notes,"automation":[],"processors":recipe.rack.clone().unwrap_or(json!([])),"next_note_id":notes.len()})).unwrap();
    let mut scratch = ExpansionBuffer::new();
    let mut out = ExpansionBuffer::new();
    let mut lookback = lookback_pool();
    let mut events = Vec::new();
    let mut dropped = 0_u32;
    let mut append = |out: &ExpansionBuffer, tick: u32, events: &mut Vec<Event>| {
        dropped = dropped.checked_add(out.dropped()).unwrap();
        for note in out.notes() {
            assert!(!note.legato && note.glide.is_none() && note.expression.is_none());
            events.push(Event {
                start: ClipTick::new(u64::from(tick)),
                duration: note.duration.map(|d| TickSpan::new(u64::from(d.0))),
                pitch: MidiNote::new(note.pitch.as_midi()).unwrap(),
                velocity: NoteVelocity::new(
                    synth_project_v2::sampling::UnitValue::try_from(note.velocity.as_f32())
                        .unwrap(),
                ),
            });
        }
    };
    for tick in 0..end.0 {
        if native_note_timing {
            assert_eq!(recipe.scope, Scope::Note);
            for note in &notes {
                let mut note = note.clone();
                note.note_graph = None;
                graphs[1].expand_at_tick(
                    std::slice::from_ref(&note),
                    PatternTick(tick),
                    HostKey::from(note.id),
                    synth_core::Bpm::new(120.0),
                    |_| true,
                    None,
                    Some(&mut lookback),
                    &mut out,
                );
                append(&out, tick, &mut events);
            }
        } else {
            let mut scope = NoteScopeCtx {
                pool: &graphs,
                scratch: &mut scratch,
            };
            if recipe.rack.is_some() && !recipe.shadowed_rack {
                pattern.expand_at_tick(
                    PatternTick(tick),
                    |_| true,
                    synth_core::Bpm::new(120.0),
                    Some(&mut scope),
                    &mut out,
                );
            } else {
                graphs[0].expand_at_tick(
                    &notes,
                    PatternTick(tick),
                    HostKey::from(synth_sequencer::PatternId(0)),
                    synth_core::Bpm::new(120.0),
                    |_| true,
                    Some(&mut scope),
                    Some(&mut lookback),
                    &mut out,
                );
            }
            append(&out, tick, &mut events);
        }
    }
    (events, dropped)
}
fn program(snapshot: &ProjectSnapshot) -> owned_patch::NativeProgram {
    let requests = requests(snapshot)
        .into_iter()
        .map(|r| {
            PlacementSourceRequest::new(
                r.placement(),
                r.placement_pass(),
                r.transport_pass(),
                SongTick::new(8000),
            )
        })
        .collect::<Vec<_>>();
    owned_patch::compile(
        snapshot,
        &requests,
        profile(),
        limits(),
        MixPolicy::FloatHeadroom,
    )
    .unwrap()
}
fn admitted(program: &owned_patch::NativeProgram) -> Vec<Event> {
    use synth_engine_v2::tempo::projection::IntervalProjectionDisposition;
    use synth_project_v2::note_intervals::NoteIntervalDisposition;
    program
        .notes()
        .projection()
        .dispositions()
        .iter()
        .filter_map(|d| {
            let payload = match d {
                IntervalProjectionDisposition::Interval(n) => n.payload(),
                IntervalProjectionDisposition::Collapsed(n) => n.payload(),
                IntervalProjectionDisposition::Omitted(n) => n,
            };
            let NoteIntervalDisposition::Interval(note) = payload.source() else {
                return None;
            };
            Some(Event {
                start: ClipTick::new(u64::try_from(note.start().as_local_tick().get()).unwrap()),
                duration: note.shaped_intent().duration().as_optional_span(),
                pitch: note.pitch(),
                velocity: note.velocity().as_velocity(),
            })
        })
        .collect()
}
fn reference(snapshot: &ProjectSnapshot, events: &[Event]) -> ProjectSnapshot {
    let mut data = snapshot.document().candidate();
    let template = data.patterns[0].notes[0].clone();
    let authority = AllocationAuthority::open(data.allocation.clone());
    let mut batch = authority.begin();
    data.patterns[0].note_graph = None;
    data.patterns[0].notes = events
        .iter()
        .map(|e| {
            let mut note: Note = template.clone();
            note.id = mint(&mut batch);
            note.start = e.start;
            note.duration = e.duration;
            note.pitch = e.pitch;
            note.velocity = e.velocity;
            note.note_graph = None;
            note.legato = false;
            note.glide = None;
            note.expression = None;
            note.ornament = None;
            note
        })
        .collect();
    data.patterns[0].note_order = data.patterns[0].notes.iter().map(|note| note.id).collect();
    data.editor.note_lanes.clear();
    data.allocation = batch.candidate_snapshot(&authority).unwrap();
    capture(data, snapshot.assets().clone())
}
fn check(recipe: Recipe) {
    for mode in [CapturedSource::Project, CapturedSource::FreshProject] {
        check_mode(&recipe, mode);
    }
}
fn check_mode(recipe: &Recipe, mode: CapturedSource) {
    let snapshot = captured_source_with_recipe(mode, Some(recipe));
    assert_eq!(
        snapshot.document().data().transport.default_tempo.as_f64(),
        120.0
    );
    assert!(
        snapshot
            .document()
            .data()
            .transport
            .tempo_changes
            .is_empty()
    );
    let actual = program(&snapshot);
    assert!(
        actual
            .dispositions()
            .contains(&owned_patch::Disposition::UnqualifiedWholePerformance)
    );
    for disposition in actual.dispositions() {
        if let owned_patch::Disposition::NativeNoteScopeTiming { note, graph, node } = disposition {
            let data = snapshot.document().data();
            let owner = data.patterns[0]
                .notes
                .iter()
                .find(|n| n.id == *note)
                .unwrap();
            assert_eq!(owner.note_graph, Some(*graph));
            let definition = data.note_graphs.iter().find(|g| g.id == *graph).unwrap();
            let site = definition.nodes.iter().find(|n| n.id == *node).unwrap();
            assert!(matches!(
                site.config,
                synth_project_v2::note_grid::NoteGridConfig::Delay { .. }
                    | synth_project_v2::note_grid::NoteGridConfig::Ratchet { .. }
            ));
            let analysis = snapshot
                .document()
                .analyze_note_graph(*graph, limits().source.graph)
                .unwrap();
            assert!(analysis.stream_spine().contains(node));
        }
    }
    let events = admitted(&actual);
    let old = legacy(recipe);
    let expected = match recipe.oracle {
        Oracle::V1 => {
            assert_eq!(
                events, old,
                "{:?}/{:?} full event stream",
                recipe.kind, recipe.scope
            );
            old
        }
        Oracle::NativeNoteTiming => {
            let native_full = legacy_mode(recipe, true);
            assert_ne!(
                native_full, old,
                "native timing must retain the real V1 single-note contrast"
            );
            assert_eq!(
                events, native_full,
                "{:?}/{:?} native full-window timing",
                recipe.kind, recipe.scope
            );
            let sites = actual
                .dispositions()
                .iter()
                .filter(|d| matches!(d, owned_patch::Disposition::NativeNoteScopeTiming { .. }))
                .count();
            assert_eq!(sites, recipe.notes.as_array().unwrap().len());
            native_full
        }
        Oracle::NativeProbability => {
            assert!(!events.is_empty() && events.len() < recipe.notes.as_array().unwrap().len());
            assert!(
                events
                    .iter()
                    .all(|event| recipe.source_notes().iter().any(|note| {
                        event.start == ClipTick::new(u64::from(note.start.0))
                            && event.duration
                                == note.duration.map(|d| TickSpan::new(u64::from(d.0)))
                            && event.pitch == MidiNote::new(note.pitch.as_midi()).unwrap()
                            && event.velocity.as_unit().as_normalized().as_f32()
                                == note.velocity.as_f32()
                    }))
            );
            assert_ne!(
                events, old,
                "native random domain must retain its V1 contrast"
            );
            events.clone()
        }
        Oracle::NativeRandom => {
            assert_eq!(events.len(), 32);
            assert!(events.iter().all(|e|(0.25..=0.75).contains(&e.velocity.as_unit().as_normalized().as_f32())));
            assert!(
                events
                    .iter()
                    .any(|e| e.velocity.as_unit().as_normalized().as_f32() != 0.5)
            );
            assert_ne!(
                events, old,
                "native rekeyed draw domain must not claim V1 randomness"
            );
            events.clone()
        }
    };
    let audio = render(&actual, 100000);
    let reference_snapshot = reference(&snapshot, &expected);
    let expected_audio = render(&program(&reference_snapshot), 100000);
    assert!(
        audio == expected_audio,
        "{:?}/{:?} actual owned audio differs at {:?}",
        recipe.kind,
        recipe.scope,
        audio.iter().zip(&expected_audio).position(|(a, b)| a != b)
    );
    if mode == CapturedSource::FreshProject {
        use synth_project_v2::json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits};
        let encoded = serde_json::to_string(snapshot.document()).unwrap();
        let decoded = synth_project_v2::document::ProjectDocument::decode_json(
            &encoded,
            snapshot.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(encoded.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(decoded.data(), snapshot.document().data());
        let reopened = capture(decoded.candidate(), snapshot.assets().clone());
        assert_ne!(
            reopened.revision().instance(),
            snapshot.revision().instance()
        );
        let replay = program(&reopened);
        assert_eq!(admitted(&replay), events);
        assert_eq!(render(&replay, 100000), audio);
    }
    let raw: Vec<synth_sequencer::Note> = serde_json::from_value(recipe.notes.clone()).unwrap();
    let bypass = raw
        .iter()
        .map(|note| Event {
            start: ClipTick::new(u64::from(note.start.0)),
            duration: note.duration.map(|d| TickSpan::new(u64::from(d.0))),
            pitch: MidiNote::new(note.pitch.as_midi()).unwrap(),
            velocity: NoteVelocity::new(
                synth_project_v2::sampling::UnitValue::try_from(note.velocity.as_f32()).unwrap(),
            ),
        })
        .collect::<Vec<_>>();
    let bypass_audio = if matches!(
        recipe.kind,
        LegacyNoteKind::NoteLfo | LegacyNoteKind::StepLfo | LegacyNoteKind::Envelope
    ) {
        let mut disconnected = recipe.clone();
        disconnected
            .connections
            .as_array_mut()
            .unwrap()
            .retain(|edge| edge["port"] != json!("Value"));
        let capture = captured_source_with_recipe(mode, Some(&disconnected));
        render(&program(&capture), 100000)
    } else {
        render(&program(&reference(&snapshot, &bypass)), 100000)
    };
    assert!(
        audio != bypass_audio,
        "{:?}/{:?} must distinguish omitted processing",
        recipe.kind,
        recipe.scope
    );
    if matches!(
        recipe.oracle,
        Oracle::NativeRandom | Oracle::NativeProbability
    ) {
        let mut reordered = snapshot.document().candidate();
        reordered.patterns[0].notes.reverse();
        reordered.note_graphs.reverse();
        for graph in &mut reordered.note_graphs {
            graph.nodes.reverse();
            graph.edges.reverse();
        }
        let reordered = capture(reordered, snapshot.assets().clone());
        assert_eq!(audio, render(&program(&reordered), 100000));
    }
}
#[test]
fn all_twelve_saved_kinds_in_pattern_context_reach_actual_owned_audio() {
    use LegacyNoteKind::*;
    for kind in [
        ScaleQuantize,
        Chord,
        Arpeggiator,
        Humanize,
        Euclidean,
        ProbabilityGate,
        NoteLfo,
        StepLfo,
        Envelope,
        Script,
        Delay,
        Ratchet,
    ] {
        check(recipe(kind, Scope::Pattern));
    }
}
#[test]
fn all_twelve_saved_kinds_in_note_context_reach_actual_owned_audio() {
    use LegacyNoteKind::*;
    for kind in [
        Ratchet,
        ScaleQuantize,
        Chord,
        Arpeggiator,
        Humanize,
        Euclidean,
        ProbabilityGate,
        NoteLfo,
        StepLfo,
        Envelope,
        Script,
        Delay,
    ] {
        check(recipe(kind, Scope::Note));
    }
}

#[test]
fn saved_rate_probability_and_stream_compositions_reach_owned_audio() {
    use LegacyNoteKind::*;
    for scope in [Scope::Pattern, Scope::Note] {
        let mut hz = recipe(Arpeggiator, scope);
        hz.nodes["0"]["Processor"]["Arpeggiator"]["rate"] = json!({"MilliHz":1000});
        check(hz);
        let mut probability = recipe(ProbabilityGate, scope);
        probability.oracle = Oracle::NativeProbability;
        probability.nodes["0"]["ProbabilityGate"]["probability"] = json!(0.5);
        probability.notes = raw_notes(
            32,
            synth_sequencer::time::Duration(120),
            synth_sequencer::time::Duration(60),
        );
        check(probability);
    }
    let mut chain = recipe(ScaleQuantize, Scope::Pattern);
    chain.nodes["1"] = recipe(Chord, Scope::Pattern).nodes["0"].clone();
    chain.nodes["2"] = recipe(Delay, Scope::Pattern).nodes["0"].clone();
    chain.connections =
        json!([{"from":0,"to":1,"port":"NoteStream"},{"from":1,"to":2,"port":"NoteStream"}]);
    // More than sixteen simultaneous voices would exercise an unqualified stealing law.
    chain.notes = raw_notes(
        4,
        synth_sequencer::time::Duration(960),
        synth_sequencer::time::Duration(30),
    );
    chain.nodes["2"]["NoteDelay"]["repeats"] = json!(1);
    check(chain.clone());
    // Remove one stage and reconnect the others: isolate each contribution.
    for node in ["0", "1", "2"] {
        let mut omitted = chain.clone();
        omitted.nodes.as_object_mut().unwrap().remove(node);
        let remaining = [0, 1, 2]
            .into_iter()
            .filter(|id| id.to_string() != node)
            .collect::<Vec<_>>();
        omitted.connections = json!([{"from":remaining[0],"to":remaining[1],"port":"NoteStream"}]);
        assert_ne!(
            legacy(&chain),
            legacy(&omitted),
            "stage {node} must contribute"
        );
        check(omitted);
    }
    let mut generated = recipe(Euclidean, Scope::Pattern);
    generated.nodes["1"] = recipe(Delay, Scope::Pattern).nodes["0"].clone();
    generated.connections = json!([{"from":0,"to":1,"port":"NoteStream"}]);
    check(generated);
}
#[test]
fn retired_racks_and_pool_precedence_reach_owned_audio() {
    use LegacyNoteKind::*;
    for kind in [ScaleQuantize, Chord, Arpeggiator, Humanize] {
        let mut case = recipe(kind, Scope::Pattern);
        case.rack = Some(json!([case.nodes["0"]["Processor"].clone()]));
        check(case);
    }
    let mut shadowed = recipe(Script, Scope::Pattern);
    shadowed.rack = Some(json!([{"ScaleQuantize":{"root":0,"mask":1}}]));
    shadowed.shadowed_rack = true;
    check(shadowed);
}
#[test]
fn disconnected_note_timing_is_not_reported_as_an_active_native_site() {
    let mut inert = recipe(LegacyNoteKind::Script, Scope::Note);
    inert.nodes["9"] = recipe(LegacyNoteKind::Delay, Scope::Note).nodes["0"].clone();
    let capture = captured_source_with_recipe(CapturedSource::Project, Some(&inert));
    assert!(
        !program(&capture)
            .dispositions()
            .iter()
            .any(|d| matches!(d, owned_patch::Disposition::NativeNoteScopeTiming { .. }))
    );
    check(inert);
}

#[test]
fn saved_two_placement_source_limits_and_duplicate_requests_refuse_atomically() {
    for mode in [CapturedSource::Project, CapturedSource::FreshProject] {
        let mut case = recipe(LegacyNoteKind::Script, Scope::Pattern);
        case.placements = 2;
        let snapshot = captured_source_with_recipe(mode, Some(&case));
        assert_eq!(snapshot.document().data().placements.len(), 2);
        let requests = requests(&snapshot)
            .into_iter()
            .map(|r| {
                PlacementSourceRequest::new(
                    r.placement(),
                    r.placement_pass(),
                    r.transport_pass(),
                    SongTick::new(8000),
                )
            })
            .collect::<Vec<_>>();
        let before = snapshot.document().candidate();
        let complete = program(&snapshot);
        let one = &complete.contexts()[0];
        let (_, bodies) = snapshot
            .prepare_placement_source(requests[0], limits().source, limits().clock)
            .unwrap()
            .into_compilation_parts();
        let material = one.source().source_intent().raw().len()
            + one.source().source_intent().ornamented().len()
            + one.source().stream_rejections().len()
            + one.source().diagnostics().len()
            + bodies.len();
        for kind in 0..3 {
            let mut cap = limits();
            match kind {
                0 => {
                    cap.source.sources = NoteSourceCount::new(
                        one.source().source_intent().raw().len()
                            + one.source().source_intent().ornamented().len(),
                    )
                }
                1 => cap.source.material = NoteMaterialCount::new(material),
                2 => cap.source.work = one.source().work(),
                _ => unreachable!(),
            }
            for request in &requests {
                owned_patch::compile(
                    &snapshot,
                    &[*request],
                    profile(),
                    cap,
                    MixPolicy::FloatHeadroom,
                )
                .unwrap();
            }
            let failure = owned_patch::compile(
                &snapshot,
                &requests,
                profile(),
                cap,
                MixPolicy::FloatHeadroom,
            )
            .unwrap_err();
            match kind {
                0 => assert!(matches!(failure, owned_patch::Fault::Sources { .. })),
                1 => assert!(matches!(failure, owned_patch::Fault::Material { .. })),
                _ => assert!(matches!(failure, owned_patch::Fault::Work { .. })),
            }
            assert_eq!(snapshot.document().data(), &before);
        }
        let duplicate = owned_patch::compile(
            &snapshot,
            &[requests[0], requests[0]],
            profile(),
            limits(),
            MixPolicy::FloatHeadroom,
        )
        .unwrap_err();
        assert!(matches!(duplicate, owned_patch::Fault::Notes(_)));
        assert_eq!(snapshot.document().data(), &before);
        assert_eq!(render(&complete, 256), render(&program(&snapshot), 256));
    }
}

#[test]
fn pattern_generator_bypasses_unseeded_note_timing_and_its_analysis_budget() {
    for kind in [LegacyNoteKind::Delay, LegacyNoteKind::Ratchet] {
        let mut unseeded = recipe(kind, Scope::Note);
        unseeded.pattern_generator = true;
        unseeded.oracle = Oracle::V1;
        unseeded.nodes["9"] = recipe(LegacyNoteKind::Script, Scope::Note).nodes["0"].clone();
        let capture = captured_source_with_recipe(CapturedSource::Project, Some(&unseeded));
        let actual = program(&capture);
        assert!(
            !actual
                .dispositions()
                .iter()
                .any(|d| matches!(d, owned_patch::Disposition::NativeNoteScopeTiming { .. }))
        );
        let mut cap = limits();
        cap.source.graph.nodes = 1.try_into().unwrap();
        let requests = actual
            .contexts()
            .iter()
            .map(|context| context.request())
            .collect::<Vec<_>>();
        owned_patch::compile(
            &capture,
            &requests,
            profile(),
            cap,
            MixPolicy::FloatHeadroom,
        )
        .unwrap();
        check(unseeded);
    }
}

#[path = "owned_patch_saved_passes.rs"]
mod saved_passes;

#[path = "owned_patch_saved_resources.rs"]
mod saved_resources;

#[path = "owned_patch_saved_joins.rs"]
mod saved_joins;

#[test]
fn fresh_project_exact_source_refuses_a_seek_suffix_without_installing_a_scheduler() {
    use synth_engine_v2::schedule::SchedulePrepareError;
    let snapshot = captured_source_with_recipe(
        CapturedSource::FreshProject,
        Some(&recipe(LegacyNoteKind::Script, Scope::Pattern)),
    );
    let admitted = program(&snapshot);
    let first = admitted
        .notes()
        .stream()
        .events()
        .first()
        .unwrap()
        .position();
    let after = PlanPosition::new(first.as_u64() + 1);
    let (mut control, _renderer) = StreamControl::open(
        admitted.plan().clone(),
        StreamAnchor::new(SampleTime::ZERO, after),
    )
    .unwrap();
    for _ in 0..2 {
        assert_eq!(
            CompiledEventScheduler::prepare_exact(&mut control, admitted.notes().stream())
                .map(|_| ()),
            Err(SchedulePrepareError::BeforeAnchor {
                event_index: 0,
                position: first,
                anchor: after
            })
        );
    }
    // A separate origin stream still renders the captured source. This is a
    // refusal control, not a qualification of seek, activation or mixed input.
    assert!(render(&admitted, 8192).iter().any(|s| *s != 0.0));
}

#[test]
fn fresh_project_exact_source_seeks_without_repairing_same_key_occurrence_identity() {
    use synth_engine_v2::{schedule::exact::ExactCompiledPayload, stream::ActivationRequest};
    use synth_project_v2::json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits};
    let mut recipe = dsp_recipe(MidiNote::A4);
    recipe.voices = 2.try_into().unwrap();
    recipe.notes = json!([
        {"id":0,"start":0,"duration":120,"pitch":69,"velocity":0.25},
        {"id":1,"start":60,"duration":120,"pitch":69,"velocity":0.875}
    ]);
    let snapshot = captured_source_with_recipe(CapturedSource::FreshProject, Some(&recipe));
    let original = program(&snapshot);
    let source_events = original.notes().stream().events().to_vec();
    let next_on = source_events
        .iter()
        .filter(|e| matches!(e.payload(), ExactCompiledPayload::NoteOn { .. }))
        .map(|e| e.position())
        .find(|p| *p > PlanPosition::ZERO)
        .unwrap();
    let destination = PlanPosition::new(next_on.as_u64() / 2);
    assert!(destination > PlanPosition::ZERO && destination < next_on);
    let source_notes = admitted(&original);
    assert_eq!(source_notes.len(), 2);
    assert_eq!(source_notes[0].pitch, source_notes[1].pitch);
    let expected_snapshot = reference(&snapshot, &[source_notes[1].clone()]);
    let expected_program = program(&expected_snapshot);
    let frames = 12_000_usize;
    let destination_frames = usize::try_from(destination.as_u64()).unwrap();
    let reference_audio = render(
        &expected_program,
        frames + destination_frames + QUANTUM_FRAMES as usize,
    );
    let expected = &reference_audio[destination_frames * 2..];
    assert_eq!(expected.len(), frames * 2);
    assert!(expected.iter().any(|sample| *sample != 0.0));
    let first_release = source_events
        .iter()
        .find(|event| matches!(event.payload(), ExactCompiledPayload::NoteOff { .. }))
        .unwrap()
        .position();
    let release_frame = usize::try_from(first_release.as_u64()).unwrap() - destination_frames;
    assert!(
        expected[release_frame * 2..]
            .iter()
            .any(|sample| *sample != 0.0),
        "B must still be audible after A's crossing release"
    );
    let encoded = serde_json::to_string(snapshot.document()).unwrap();
    let decoded = synth_project_v2::document::ProjectDocument::decode_json(
        &encoded,
        snapshot.assets(),
        CanonicalJsonLimits {
            bytes: CanonicalJsonBytes::new(encoded.len()),
            depth: CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    let reopened = capture(decoded.candidate(), snapshot.assets().clone());
    assert_ne!(
        reopened.revision().instance(),
        snapshot.revision().instance()
    );
    let reloaded = program(&reopened);
    assert_eq!(admitted(&reloaded), source_notes);
    for input in [&original, &reloaded] {
        for block in [17_usize, 64, 256] {
            let (mut control, mut renderer) = StreamControl::open(
                input.plan().clone(),
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let quiet = synth_engine_v2::schedule::AdmittedCompiledStream::admit(input.plan(), &[])
                .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &quiet).unwrap();
            let activation = control
                .plan_exact_activation(
                    input.notes().stream(),
                    ActivationRequest {
                        at: SampleTime::ZERO,
                        position: destination,
                        loop_interval: None,
                    },
                )
                .unwrap();
            assert!(activation.omitted_releases() > 0);
            scheduler.offer(&mut renderer, activation).unwrap();
            let mut arbiter = PublicationArbiter::prepare(&profile()).unwrap();
            let mut samples = vec![0.0; (frames + QUANTUM_FRAMES as usize) * 2];
            for chunk in samples.chunks_mut(block * 2) {
                let count = chunk.len() / 2;
                let output = AudioBlockMut::new(chunk, count, ChannelLayout::Stereo).unwrap();
                let measured = allocation_counter::measure(|| {
                    scheduler
                        .render(&mut renderer, &mut arbiter, output)
                        .unwrap()
                });
                assert_eq!(
                    measured.count_total, 0,
                    "exact activation callback allocated"
                );
            }
            assert_eq!(
                &samples[QUANTUM_FRAMES as usize * 2..],
                expected,
                "block={block}"
            );
            control.adopted(scheduler.collect().unwrap()).unwrap();
            let next = control
                .plan_exact_activation(
                    input.notes().stream(),
                    ActivationRequest {
                        at: renderer.clock(),
                        position: destination,
                        loop_interval: None,
                    },
                )
                .unwrap();
            control.withdraw(next).unwrap();
        }
    }
    assert_eq!(original.notes().stream().events(), source_events);
    assert!(render(&original, 8192).iter().any(|sample| *sample != 0.0));
}

#[test]
fn fresh_project_exact_source_loops_same_key_notes_against_an_independent_cut_pass() {
    use synth_engine_v2::{
        looping::{CompiledLoopStream, LoopSettings},
        quantities::PreparedBytes,
        transport::LoopInterval,
    };
    use synth_project_v2::json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits};
    let mut recipe = dsp_recipe(MidiNote::A4);
    recipe.voices = 2.try_into().unwrap();
    recipe.notes = json!([
        {"id":0,"start":0,"duration":120,"pitch":69,"velocity":0.25},
        {"id":1,"start":60,"duration":120,"pitch":69,"velocity":0.875}
    ]);
    let snapshot = captured_source_with_recipe(CapturedSource::FreshProject, Some(&recipe));
    let original = program(&snapshot);
    let original_events = original.notes().stream().events().to_vec();
    let source_notes = admitted(&original);
    assert_eq!(source_notes.len(), 2);
    assert_eq!(source_notes[0].pitch, source_notes[1].pitch);
    let expected_snapshot = reference(&snapshot, &[source_notes[1].clone()]);
    let expected_program = program(&expected_snapshot);
    // At 44.1 kHz, 120 BPM and 960 PPQN, B's 60-tick onset is after 700,
    // A's 120-tick release before 3600, and B's release after 3600. Endpoints are
    // chosen independently of the compiler's event positions and miss Q.
    let start = 700_usize;
    let end = 3600_usize;
    assert!(original.notes().stream().events().iter().any(|event| {
        matches!(
            event.payload(),
            synth_engine_v2::schedule::exact::ExactCompiledPayload::NoteOff { .. }
        ) && event.position().as_u64() > start as u64
            && event.position().as_u64() < end as u64
    }));
    let reference_audio = render(&expected_program, end + QUANTUM_FRAMES as usize);
    let pass = &reference_audio[start * 2..end * 2];
    assert!(pass.iter().any(|sample| *sample != 0.0));
    let first_release = original_events
        .iter()
        .find(|event| {
            matches!(
                event.payload(),
                synth_engine_v2::schedule::exact::ExactCompiledPayload::NoteOff { .. }
            )
        })
        .unwrap()
        .position();
    let release_frame = usize::try_from(first_release.as_u64()).unwrap() - start;
    assert!(
        pass[release_frame * 2..]
            .iter()
            .any(|sample| *sample != 0.0),
        "the independent reference must still sound after A's crossing release"
    );
    let encoded = serde_json::to_string(snapshot.document()).unwrap();
    let decoded = synth_project_v2::document::ProjectDocument::decode_json(
        &encoded,
        snapshot.assets(),
        CanonicalJsonLimits {
            bytes: CanonicalJsonBytes::new(encoded.len()),
            depth: CanonicalJsonDepth::MAX,
        },
    )
    .unwrap();
    let reopened = capture(decoded.candidate(), snapshot.assets().clone());
    assert_ne!(
        reopened.revision().instance(),
        snapshot.revision().instance()
    );
    let reloaded = program(&reopened);
    assert_eq!(admitted(&reloaded), source_notes);
    let length = end - start;
    let frames = length * 4 + 137;
    for input in [&original, &reloaded] {
        for partition in [17_usize, 64, 127, 256] {
            let interval = LoopInterval::new(
                PlanPosition::new(start as u64),
                PlanPosition::new(end as u64),
            )
            .unwrap();
            let mut owner = CompiledLoopStream::prepare_exact(
                input.plan().clone(),
                input.notes().stream().clone(),
                profile(),
                LoopSettings::new(
                    interval,
                    interval.start(),
                    PreparedBytes::limit(1_000_000).unwrap(),
                )
                .unwrap(),
            )
            .unwrap();
            let mut samples = vec![9.0; (frames + QUANTUM_FRAMES as usize) * 2];
            let mut boundaries = Vec::new();
            for chunk in samples.chunks_mut(partition * 2) {
                let count = chunk.len() / 2;
                let block = AudioBlockMut::new(chunk, count, ChannelLayout::Stereo).unwrap();
                let measured = allocation_counter::measure(|| owner.render(block).unwrap());
                assert_eq!(
                    measured.count_total, 0,
                    "actual exact loop callback allocated"
                );
                boundaries.extend(owner.boundaries().map(|boundary| boundary.at));
            }
            let (audio_frames, remainder) = samples[QUANTUM_FRAMES as usize * 2..].as_chunks::<2>();
            assert!(remainder.is_empty());
            for (frame, channels) in audio_frames.iter().enumerate() {
                let position = frame % length;
                assert_eq!(
                    channels,
                    &pass[position * 2..position * 2 + 2],
                    "partition={partition}, frame={frame}"
                );
            }
            assert!(boundaries.len() >= 4);
            for (index, boundary) in boundaries.iter().enumerate() {
                assert_eq!(
                    boundary.as_u64(),
                    u64::try_from((index + 1) * length).unwrap()
                );
            }
            assert_eq!(owner.fault(), None);
        }
    }
    assert_eq!(original.notes().stream().events(), original_events);
    assert_eq!(render(&original, 8192), render(&program(&snapshot), 8192));
}

#[test]
fn fresh_source_delay_requests_keep_raw_values_through_audio_and_strict_reload() {
    use synth_project_v2::{
        json::{CanonicalJsonBytes, CanonicalJsonDepth, CanonicalJsonLimits},
        note_grid::{NoteDelayVersion, NoteGridConfig},
    };
    for spacing in [100, u32::MAX] {
        let mut recipe = recipe(LegacyNoteKind::Delay, Scope::Pattern);
        recipe.notes = json!([{ "id":0, "start":0, "duration":60, "pitch":69, "velocity":0.5 }]);
        recipe.nodes["0"]["NoteDelay"] =
            json!({"delay_ticks":spacing,"repeats":255,"feedback":1.0});
        let snapshot = captured_source_with_recipe(CapturedSource::FreshProject, Some(&recipe));
        let config = snapshot
            .document()
            .data()
            .note_graphs
            .iter()
            .flat_map(|graph| &graph.nodes)
            .find_map(|node| match node.config {
                NoteGridConfig::Delay {
                    version: NoteDelayVersion,
                    delay,
                    repeats,
                    ..
                } => Some((delay, repeats)),
                _ => None,
            })
            .unwrap();
        assert_eq!(config.0.requested(), spacing);
        assert_eq!(config.1.requested(), 255);
        let actual = program(&snapshot);
        let expected = legacy(&recipe);
        assert_eq!(expected.len(), if spacing == 100 { 17 } else { 1 });
        assert_eq!(admitted(&actual), expected);
        let audio = render(&actual, 60000);
        assert!(audio.iter().any(|sample| *sample != 0.0));
        assert_eq!(
            audio,
            render(&program(&reference(&snapshot, &expected)), 60000)
        );
        let encoded = serde_json::to_string(snapshot.document()).unwrap();
        let restored = synth_project_v2::document::ProjectDocument::decode_json(
            &encoded,
            snapshot.assets(),
            CanonicalJsonLimits {
                bytes: CanonicalJsonBytes::new(encoded.len()),
                depth: CanonicalJsonDepth::MAX,
            },
        )
        .unwrap();
        assert_eq!(restored.data(), snapshot.document().data());
        let reloaded = capture(restored.candidate(), snapshot.assets().clone());
        assert_ne!(
            reloaded.revision().instance(),
            snapshot.revision().instance()
        );
        let replay = program(&reloaded);
        assert_eq!(admitted(&replay), expected);
        assert_eq!(render(&replay, 60000), audio);
        assert_eq!(render(&actual, 60000), audio);
    }
}

#[cfg(feature = "mixed-source-rehearsal")]
#[path = "owned_patch_mixed.rs"]
mod mixed;

#[path = "owned_patch_timing_cases.rs"]
mod timing_storage;
