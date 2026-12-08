//! Development-only adapter conformance, before 10E shipping endpoints. Real
//! synth_mcp argument DTOs and a real ProjectFile/SequencerTrack are decoded.
//! Supported delta: create instrument tracks, amplifier level/pan overrides,
//! and placements of an explicitly bound existing pattern. Other ProjectFile
//! fields must match a captured baseline; unknown/changed unsupported fields
//! refuse with a path. This is neither a whole-project converter nor native
//! MCP/CLI exposure. Source IDs are captured address-map keys, never native IDs.
//! Beat aliases are accepted only when exactly representable on the 960 PPQ
//! grid; fractional tick requests refuse rather than silently rounding.
use pertylizer::{
    patch::{InstrumentState, ModuleBuilder, ParamValue, Patch},
    project::{GlobalProjectState, ProjectFile},
};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use synth_core::{Gain, InstrumentId as LegacyInstrumentId, Semitones, params::ModuleType};
use synth_mcp::server::{
    CreateTracksParam, ParamValueInput, PlacePatternsParam, SetParametersParam,
};
use synth_project_v2::{
    authoring::{
        application::ApplicationService,
        copy::{CopyChoiceCount, CopyEntityCount},
        operations::*,
    },
    automation::SongTick,
    document::{TrackMetadata, TrackPerformanceMix},
    graph::{AmplifierDefinition, NodeDefinition},
    identity::{GraphId, InstrumentId, NodeId, PatternId},
    notes::TickSpan,
    sampling::UnitValue,
    timeline::LoopMode,
    values::{LinearGain, Pan, ProjectColor, Transpose},
};
use synth_sequencer::{
    PatternId as LegacyPatternId, PlacementLoopMode, SequencerTrack, Song, Tick,
    TrackId as LegacyTrackId,
};
use synth_v1_import::authoring::copy::legacy_modules::LegacyModuleAddress;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusal {
    Malformed,
    Unsupported,
    UnknownAddress,
    InvalidValue,
}
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("{kind:?} at {path}")]
struct AdapterError {
    kind: Refusal,
    path: String,
}
fn error(kind: Refusal, path: impl Into<String>) -> AdapterError {
    AdapterError {
        kind,
        path: path.into(),
    }
}
type Result<T> = std::result::Result<T, AdapterError>;
struct Addresses {
    instruments: Vec<(LegacyInstrumentId, InstrumentId)>,
    modules: Vec<((LegacyInstrumentId, LegacyModuleAddress), (GraphId, NodeId))>,
    patterns: BTreeMap<LegacyPatternId, PatternId>,
}
struct World {
    service: ApplicationService<()>,
    addresses: Addresses,
    baseline: ProjectFile,
}
fn limits() -> ApplicationLimits {
    ApplicationLimits {
        operations: OperationCount::new(32),
        document_bytes: DocumentByteCount::new(2_000_000),
        history_units: HistoryUnitCount::new(16),
        history_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
        restoration_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
        retained_asset_bytes: RetainedAssetByteCount::new(1_000_000),
        preparation_bytes: PreparationByteCount::new(8_000_000),
        copy_entities: CopyEntityCount::new(4096),
        copy_choices: CopyChoiceCount::new(4096),
    }
}
fn world() -> World {
    // Isolated deterministic replays intentionally use the same fixture token;
    // they do not model concurrent opens in one application registry.
    let (owner, instrument) = super::legacy_effect_settings::owner(241);
    let mut service = ApplicationService::new(ApplicationCore::new(owner, limits()).unwrap());
    let snapshot = service.read().snapshot().clone();
    let graph = snapshot
        .document()
        .data()
        .instruments
        .iter()
        .find(|i| i.id == instrument)
        .unwrap()
        .patch
        .graph
        .id;
    let mut modules = vec![];
    let mut patch = Patch::new("Bound existing instrument");
    for instance in [1_u16, 2] {
        let result = service
            .execute(
                service.read().snapshot().revision().expected(),
                AtomicEdit::single(ProjectOperation::AddNode {
                    graph: GraphTarget::Existing(graph),
                    draft: NodeDraft {
                        description: String::new(),
                        factory: NativeNodeFactory::Amplifier(AmplifierDefinition {
                            level: LinearGain::try_from(synth_core_v2::Gain::UNITY).unwrap(),
                            pan: Pan::CENTER,
                            cv_bipolar: false,
                        }),
                    },
                }),
            )
            .unwrap();
        assert_eq!(result.operation().effect(), OperationEffect::Complete);
        let node = NodeId::try_from(
            result
                .operation()
                .created()
                .iter()
                .find(|id| id.kind() == synth_project_v2::identity::EntityKind::Node)
                .unwrap()
                .ordinal()
                .as_u64(),
        )
        .unwrap();
        let (mut host, _) = super::Host::new(ModuleType::Amplifier);
        let real = synth_v1_import::authoring::native_parameters::convert_native_parameters(
            node,
            ModuleType::Amplifier,
            &host.snapshot(ModuleType::Amplifier),
        )
        .unwrap();
        assert_eq!(
            service
                .read()
                .snapshot()
                .document()
                .dsp_graph(graph)
                .unwrap()
                .nodes
                .iter()
                .find(|n| n.id == node)
                .unwrap()
                .definition,
            real
        );
        let source = ModuleBuilder::new(instance, ModuleType::Amplifier)
            .param_f("level", 1.0)
            .param_f("pan", 0.0)
            .build();
        modules.push((
            (LegacyInstrumentId::new(0), source.id.parse().unwrap()),
            (graph, node),
        ));
        patch.modules.push(source);
    }
    let legacy:InstrumentState=serde_json::from_value(json!({"id":0,"name":"Bound existing instrument","channel":0,"volume":1.0,"pan":0.0,"muted":false,"solo":false,"patch":patch})).unwrap();
    let mut song = Song::new("Captured legacy baseline");
    let source_pattern = song.create_pattern(synth_sequencer::Duration::WHOLE);
    let pattern = snapshot.document().data().patterns[0].id;
    World {
        service,
        addresses: Addresses {
            instruments: vec![(LegacyInstrumentId::new(0), instrument)],
            modules,
            patterns: BTreeMap::from([(source_pattern, pattern)]),
        },
        baseline: ProjectFile::new(vec![legacy], 0, None, song, GlobalProjectState::default()),
    }
}
fn only_fields(value: &Value, fields: &[&str], path: &str) -> Result<()> {
    let object = value
        .as_object()
        .ok_or_else(|| error(Refusal::Malformed, path))?;
    for field in object.keys() {
        if !fields.contains(&field.as_str()) {
            return Err(error(Refusal::Unsupported, format!("{path}/{field}")));
        }
    }
    Ok(())
}
fn first_difference(a: &Value, b: &Value, path: &str) -> Option<String> {
    if a == b {
        return None;
    }
    match (a, b) {
        (Value::Object(a), Value::Object(b)) => {
            for key in a.keys().chain(b.keys()) {
                match (a.get(key), b.get(key)) {
                    (Some(a), Some(b)) => {
                        if let Some(path) = first_difference(a, b, &format!("{path}/{key}")) {
                            return Some(path);
                        }
                    }
                    _ => return Some(format!("{path}/{key}")),
                }
            }
        }
        (Value::Array(a), Value::Array(b)) if a.len() == b.len() => {
            for (index, (a, b)) in a.iter().zip(b).enumerate() {
                if let Some(path) = first_difference(a, b, &format!("{path}/{index}")) {
                    return Some(path);
                }
            }
        }
        _ => {}
    }
    Some(path.to_owned())
}
fn instrument(addresses: &Addresses, id: LegacyInstrumentId) -> Result<InstrumentId> {
    addresses
        .instruments
        .iter()
        .find(|(source, _)| *source == id)
        .map(|(_, target)| *target)
        .ok_or_else(|| error(Refusal::UnknownAddress, "instrument"))
}
fn track(track: &SequencerTrack, addresses: &Addresses) -> Result<ProjectOperation> {
    if track.solo {
        return Err(error(Refusal::Unsupported, "track.solo"));
    }
    if track.mode != synth_sequencer::TrackMode::default() {
        return Err(error(Refusal::Unsupported, "track.mode"));
    }
    if !track.sends.is_empty() {
        return Err(error(Refusal::Unsupported, "track.sends"));
    }
    Ok(ProjectOperation::CreateTrack(CreateTrack::Instrument {
        metadata: TrackMetadata {
            name: track.name.clone(),
            description: track.description.clone(),
            color: ProjectColor::new([track.color.r, track.color.g, track.color.b, 255]),
        },
        instrument: Some(instrument(addresses, track.instrument)?),
        mix: TrackPerformanceMix {
            volume: UnitValue::try_from(track.volume.as_f32())
                .map_err(|_| error(Refusal::InvalidValue, "track.volume"))?,
            pan: Pan::try_from(track.pan.as_f32())
                .map_err(|_| error(Refusal::InvalidValue, "track.pan"))?,
            mute: track.mute,
        },
        sends: vec![],
    }))
}
fn resolve_module(
    addresses: &Addresses,
    owner: LegacyInstrumentId,
    address: LegacyModuleAddress,
) -> Result<(GraphId, NodeId)> {
    addresses
        .modules
        .iter()
        .find(|(source, _)| *source == (owner, address))
        .map(|(_, target)| *target)
        .ok_or_else(|| error(Refusal::UnknownAddress, "module"))
}
fn parameter(
    addresses: &Addresses,
    owner: LegacyInstrumentId,
    module: &str,
    name: &str,
    value: f64,
) -> Result<ProjectOperation> {
    let address: LegacyModuleAddress = module
        .parse()
        .map_err(|_| error(Refusal::UnknownAddress, "module"))?;
    let (graph, node) = resolve_module(addresses, owner, address)?;
    let raw: f32 = serde_json::from_value(json!(value))
        .map_err(|_| error(Refusal::InvalidValue, format!("parameter.{name}")))?;
    let value = match name {
        "level" if value.is_finite() && (0.0..=2.0).contains(&value) => {
            ParameterBaseValue::AmplifierLevel(
                LinearGain::try_from(
                    synth_core_v2::Gain::new(raw)
                        .map_err(|_| error(Refusal::InvalidValue, "parameter.level"))?,
                )
                .map_err(|_| error(Refusal::InvalidValue, "parameter.level"))?,
            )
        }
        "pan" if value.is_finite() && (-1.0..=1.0).contains(&value) => {
            ParameterBaseValue::AmplifierPan(
                Pan::try_from(raw).map_err(|_| error(Refusal::InvalidValue, "parameter.pan"))?,
            )
        }
        "level" | "pan" => return Err(error(Refusal::InvalidValue, format!("parameter.{name}"))),
        _ => return Err(error(Refusal::Unsupported, format!("parameter.{name}"))),
    };
    Ok(ProjectOperation::SetParameterBase { graph, node, value })
}
fn placement(
    addresses: &Addresses,
    tracks: &BTreeMap<LegacyTrackId, OperationPosition>,
    source: &synth_sequencer::PatternPlacement,
) -> Result<ProjectOperation> {
    let pattern = addresses
        .patterns
        .get(&source.pattern_id)
        .copied()
        .ok_or_else(|| error(Refusal::UnknownAddress, "pattern"))?;
    let track = tracks
        .get(&source.track_id)
        .copied()
        .ok_or_else(|| error(Refusal::UnknownAddress, "track"))?;
    let transpose = source.transpose.as_f32();
    let gain = source.gain.as_f32();
    if !transpose.is_finite() || !(-127.0..=127.0).contains(&transpose) {
        return Err(error(Refusal::InvalidValue, "placement.transpose"));
    }
    if !gain.is_finite() || !(0.0..=2.0).contains(&gain) {
        return Err(error(Refusal::InvalidValue, "placement.gain"));
    }
    if source.length_override.is_some_and(|d| d.0 == 0) {
        return Err(error(Refusal::InvalidValue, "placement.length"));
    }
    Ok(ProjectOperation::PlaceClip(PlaceClip {
        source: ClipSource::Pattern {
            pattern,
            transpose: Transpose::try_from(
                synth_core_v2::Semitones::new(source.transpose.as_f32())
                    .map_err(|_| error(Refusal::InvalidValue, "placement.transpose"))?,
            )
            .map_err(|_| error(Refusal::InvalidValue, "placement.transpose"))?,
            gain: LinearGain::try_from(
                synth_core_v2::Gain::new(source.gain.as_f32())
                    .map_err(|_| error(Refusal::InvalidValue, "placement.gain"))?,
            )
            .map_err(|_| error(Refusal::InvalidValue, "placement.gain"))?,
        },
        track: TrackTarget::CreatedBy(track),
        start: SongTick::new(source.start.0),
        length_override: source
            .length_override
            .map(|d| TickSpan::new(u64::from(d.0))),
        loop_mode: match source.loop_mode {
            PlacementLoopMode::Clip => LoopMode::Clip,
            PlacementLoopMode::Repeat => LoopMode::Repeat,
        },
        node_bindings: vec![],
    }))
}

fn legacy(
    raw: Value,
    baseline: &ProjectFile,
    addresses: &Addresses,
) -> Result<(AtomicEdit, Vec<&'static str>)> {
    let mut source: ProjectFile =
        serde_json::from_value(raw.clone()).map_err(|_| error(Refusal::Malformed, "project"))?;
    let encoded =
        serde_json::to_value(&source).map_err(|_| error(Refusal::Malformed, "project"))?;
    if let Some(path) = first_difference(&raw, &encoded, "") {
        return Err(error(Refusal::Unsupported, path));
    }
    let mut operations = vec![];
    let mut tracks = BTreeMap::new();
    for source in source.song.tracks() {
        if tracks
            .insert(source.id, OperationPosition::new(operations.len()))
            .is_some()
        {
            return Err(error(Refusal::InvalidValue, "track.id"));
        }
        operations.push(track(source, addresses)?);
    }
    let cursor = raw["song"]["next_track_id"]
        .as_u64()
        .ok_or_else(|| error(Refusal::Malformed, "song.next_track_id"))?;
    if source.song.tracks().any(|t| u64::from(t.id.0) >= cursor) {
        return Err(error(Refusal::InvalidValue, "song.next_track_id"));
    }
    // Module pools have explicit addresses. Source declaration order is not
    // used as identity; its normalization is disclosed for this V1 delta adapter.
    source.instruments.sort_by_key(|i| i.id.as_u64());
    for instrument in &mut source.instruments {
        instrument.patch.modules.sort_by(|a, b| a.id.cmp(&b.id));
    }
    for instrument in &source.instruments {
        for module in &instrument.patch.modules {
            for name in ["level", "pan"] {
                let Some(ParamValue::Float(value)) = module.parameters.get(name) else {
                    return Err(error(Refusal::Unsupported, format!("parameter.{name}")));
                };
                operations.push(parameter(
                    addresses,
                    instrument.id,
                    &module.id,
                    name,
                    f64::from(*value),
                )?);
            }
        }
    }
    for source in source.song.arrangement() {
        operations.push(placement(addresses, &tracks, source)?);
    }
    let mut covered =
        serde_json::to_value(&source).map_err(|_| error(Refusal::Malformed, "project"))?;
    let captured =
        serde_json::to_value(baseline).map_err(|_| error(Refusal::Malformed, "baseline"))?;
    for field in ["tracks", "next_track_id", "arrangement"] {
        covered["song"][field] = captured["song"][field].clone();
    }
    for (index, instrument) in source.instruments.iter().enumerate() {
        for (module_index, _) in instrument.patch.modules.iter().enumerate() {
            for name in ["level", "pan"] {
                covered["instruments"][index]["patch"]["modules"][module_index]["parameters"]
                    [name] =
                    captured["instruments"][index]["patch"]["modules"][module_index]["parameters"]
                        [name]
                        .clone();
            }
        }
    }
    if let Some(path) = first_difference(&captured, &covered, "") {
        return Err(error(Refusal::Unsupported, path));
    }
    Ok((
        AtomicEdit::new(operations),
        vec![
            "existing instrument and pattern bindings are explicit",
            "legacy track IDs/cursor remap to fresh canonical identities",
            "legacy module pool order normalized by explicit source address",
        ],
    ))
}
struct McpTrace {
    tracks: Value,
    parameters: Value,
    placements: Value,
}
fn beat_tick(beat: Option<f32>, tick: Option<Tick>) -> Result<Tick> {
    let from_beat = beat
        .map(|beat| {
            let value = f64::from(beat) * f64::from(synth_sequencer::TICKS_PER_QUARTER);
            if !value.is_finite()
                || !(0.0..=9999.0).contains(&f64::from(beat))
                || value.fract() != 0.0
            {
                return Err(error(Refusal::InvalidValue, "placement.start"));
            }
            value
                .to_string()
                .parse::<u64>()
                .map(Tick)
                .map_err(|_| error(Refusal::InvalidValue, "placement.start"))
        })
        .transpose()?;
    match (from_beat, tick) {
        (Some(a), Some(b)) if a != b => Err(error(Refusal::InvalidValue, "placement.start")),
        (Some(a), _) | (_, Some(a)) => Ok(a),
        _ => Err(error(Refusal::InvalidValue, "placement.start")),
    }
}
fn mcp(trace: McpTrace, baseline: &ProjectFile, addresses: &Addresses) -> Result<AtomicEdit> {
    only_fields(&trace.tracks, &["tracks"], "tracks")?;
    only_fields(
        &trace.parameters,
        &["instrument_id", "params"],
        "parameters",
    )?;
    only_fields(&trace.placements, &["placements"], "placements")?;
    for input in trace.tracks["tracks"]
        .as_array()
        .ok_or_else(|| error(Refusal::Malformed, "tracks"))?
    {
        only_fields(input, &["name", "instrument_id"], "tracks/item")?;
    }
    for input in trace.parameters["params"]
        .as_array()
        .ok_or_else(|| error(Refusal::Malformed, "parameters"))?
    {
        only_fields(
            input,
            &["module_id", "param_name", "value"],
            "parameters/item",
        )?;
    }
    for input in trace.placements["placements"]
        .as_array()
        .ok_or_else(|| error(Refusal::Malformed, "placements"))?
    {
        only_fields(
            input,
            &[
                "pattern_id",
                "track_id",
                "start_beat",
                "start_tick",
                "transpose_semitones",
                "gain",
                "length_beats",
                "length_ticks",
                "loop_mode",
            ],
            "placements/item",
        )?;
    }
    let tracks: CreateTracksParam =
        serde_json::from_value(trace.tracks).map_err(|_| error(Refusal::Malformed, "tracks"))?;
    let parameters: SetParametersParam = serde_json::from_value(trace.parameters)
        .map_err(|_| error(Refusal::Malformed, "parameters"))?;
    let placements: PlacePatternsParam = serde_json::from_value(trace.placements)
        .map_err(|_| error(Refusal::Malformed, "placements"))?;
    let mut operations = vec![];
    let mut source_song = baseline.song.clone();
    let mut bindings = BTreeMap::new();
    for input in tracks.tracks {
        let id = source_song.create_track(input.name);
        if let Some(instrument) = input.instrument_id {
            source_song
                .track_mut(id)
                .ok_or_else(|| error(Refusal::Malformed, "track"))?
                .instrument = instrument;
        }
        bindings.insert(id, OperationPosition::new(operations.len()));
        operations.push(track(
            source_song
                .track(id)
                .ok_or_else(|| error(Refusal::Malformed, "track"))?,
            addresses,
        )?);
    }
    // This bounded profile refuses repeated slots before canonical ordering;
    // no supplied earlier value is silently coalesced or discarded.
    let mut values = BTreeMap::new();
    for input in parameters.params {
        let ParamValueInput::Number(value) = input.value else {
            return Err(error(
                Refusal::Unsupported,
                format!("parameter.{}", input.param_name),
            ));
        };
        let address: LegacyModuleAddress = input
            .module_id
            .parse()
            .map_err(|_| error(Refusal::UnknownAddress, "module"))?;
        if values
            .insert((address, input.param_name), (input.module_id, value))
            .is_some()
        {
            return Err(error(Refusal::Unsupported, "parameter.duplicate"));
        }
    }
    for ((_, name), (module, value)) in values {
        operations.push(parameter(
            addresses,
            parameters.instrument_id,
            &module,
            &name,
            value,
        )?);
    }
    for input in placements.placements {
        let start = beat_tick(input.start_beat, input.start_tick)?;
        let length = match (input.length_beats, input.length_ticks) {
            (Some(_), Some(_)) => return Err(error(Refusal::InvalidValue, "placement.length")),
            (None, Some(n)) => Some(synth_sequencer::Duration(n)),
            (Some(beats), None) => {
                if !beats.is_finite() || !(0.001..=1024.0).contains(&beats) {
                    return Err(error(Refusal::InvalidValue, "placement.length"));
                }
                let ticks = beat_tick(Some(beats), None)?.0;
                Some(synth_sequencer::Duration(u32::try_from(ticks).map_err(
                    |_| error(Refusal::InvalidValue, "placement.length"),
                )?))
            }
            (None, None) => None,
        };
        let mut source =
            synth_sequencer::PatternPlacement::new(input.pattern_id, input.track_id, start)
                .with_transpose(Semitones::new(input.transpose_semitones.unwrap_or(0.0)))
                .with_gain(Gain::new(input.gain.unwrap_or(1.0)))
                .with_loop_mode(input.loop_mode.unwrap_or_default());
        source.length_override = length;
        operations.push(placement(addresses, &bindings, &source)?);
    }
    Ok(AtomicEdit::new(operations))
}

fn source_project(baseline: &ProjectFile) -> ProjectFile {
    let mut source = baseline.clone();
    // A sparse, unrelated legacy ID exercises remapping rather than using a
    // source track ID or display position as the canonical allocation ordinal.
    assert!(source.song.insert_track(
        SequencerTrack::new(LegacyTrackId::new(27), "Adapter track"),
        None
    ));
    for module in &mut source.instruments[0].patch.modules {
        let (level, pan) = if module.id == "amp-1" {
            (0.625, -0.25)
        } else {
            (0.375, 0.5)
        };
        module
            .parameters
            .insert("level".into(), ParamValue::Float(level));
        module
            .parameters
            .insert("pan".into(), ParamValue::Float(pan));
    }
    source.instruments[0].patch.modules.reverse();
    let mut placement = synth_sequencer::PatternPlacement::new(
        LegacyPatternId::new(0),
        LegacyTrackId::new(27),
        Tick(480),
    )
    .with_transpose(Semitones::new(3.5))
    .with_gain(Gain::new(0.625))
    .with_loop_mode(PlacementLoopMode::Clip);
    placement.length_override = Some(synth_sequencer::Duration(1440));
    assert!(source.song.insert_placement(placement));
    source
}
fn trace() -> McpTrace {
    McpTrace {
        tracks: json!({"tracks":[{"name":"Adapter track","instrument_id":0}]}),
        parameters: json!({"instrument_id":0,"params":[{"module_id":"amp-2","param_name":"pan","value":0.5},{"module_id":"amp-1","param_name":"level","value":0.625},{"module_id":"amp-2","param_name":"level","value":0.375},{"module_id":"amp-1","param_name":"pan","value":-0.25}]}),
        placements: json!({"placements":[{"pattern_id":0,"track_id":0,"start_beat":0.5,"start_tick":480,"transpose_semitones":3.5,"gain":0.625,"length_ticks":1440,"loop_mode":"clip"}]}),
    }
}
fn direct(addresses: &Addresses) -> AtomicEdit {
    let source = SequencerTrack::new(LegacyTrackId::new(0), "Adapter track");
    let instrument = instrument(addresses, LegacyInstrumentId::new(0)).unwrap();
    let mut operations = vec![ProjectOperation::CreateTrack(CreateTrack::Instrument {
        metadata: TrackMetadata {
            name: "Adapter track".into(),
            description: String::new(),
            color: ProjectColor::new([source.color.r, source.color.g, source.color.b, 255]),
        },
        instrument: Some(instrument),
        mix: TrackPerformanceMix {
            volume: UnitValue::try_from(1.0).unwrap(),
            pan: Pan::CENTER,
            mute: false,
        },
        sends: vec![],
    })];
    for (module, level, pan) in [("amp-1", 0.625, -0.25), ("amp-2", 0.375, 0.5)] {
        let (graph, node) = resolve_module(
            addresses,
            LegacyInstrumentId::new(0),
            module.parse().unwrap(),
        )
        .unwrap();
        operations.extend([
            ProjectOperation::SetParameterBase {
                graph,
                node,
                value: ParameterBaseValue::AmplifierLevel(
                    LinearGain::try_from(synth_core_v2::Gain::new(level).unwrap()).unwrap(),
                ),
            },
            ProjectOperation::SetParameterBase {
                graph,
                node,
                value: ParameterBaseValue::AmplifierPan(Pan::try_from(pan).unwrap()),
            },
        ]);
    }
    operations.push(ProjectOperation::PlaceClip(PlaceClip {
        source: ClipSource::Pattern {
            pattern: addresses.patterns[&LegacyPatternId::new(0)],
            transpose: Transpose::try_from(synth_core_v2::Semitones::new(3.5).unwrap()).unwrap(),
            gain: LinearGain::try_from(synth_core_v2::Gain::new(0.625).unwrap()).unwrap(),
        },
        track: TrackTarget::CreatedBy(OperationPosition::new(0)),
        start: SongTick::new(480),
        length_override: Some(TickSpan::new(1440)),
        loop_mode: LoopMode::Clip,
        node_bindings: vec![],
    }));
    AtomicEdit::new(operations)
}

#[test]
fn real_mcp_dtos_and_project_file_normalize_to_the_same_direct_service_transaction() {
    let mut direct_world = world();
    let mut mcp_world = world();
    let mut legacy_world = world();
    let direct = direct(&direct_world.addresses);
    let mcp = mcp(trace(), &mcp_world.baseline, &mcp_world.addresses).unwrap();
    let source = source_project(&legacy_world.baseline);
    let (legacy, report) = legacy(
        serde_json::to_value(source).unwrap(),
        &legacy_world.baseline,
        &legacy_world.addresses,
    )
    .unwrap();
    assert_eq!(mcp, direct);
    assert_eq!(legacy, direct);
    assert_eq!(report.len(), 3);
    let base = direct_world.service.read().snapshot().clone();
    let expected = base.revision().expected();
    let expected_mcp = mcp_world.service.read().snapshot().revision().expected();
    let expected_legacy = legacy_world.service.read().snapshot().revision().expected();
    let a = direct_world
        .service
        .execute(expected, direct.clone())
        .unwrap();
    let b = mcp_world
        .service
        .execute(expected_mcp, mcp.clone())
        .unwrap();
    let c = legacy_world
        .service
        .execute(expected_legacy, legacy.clone())
        .unwrap();
    for result in [b.operation(), c.operation()] {
        assert_eq!(result.effect(), a.operation().effect());
        assert_eq!(result.created(), a.operation().created());
        assert_eq!(result.affected(), a.operation().affected());
        assert_eq!(result.compile_impact(), a.operation().compile_impact());
        assert_eq!(result.diagnostics(), a.operation().diagnostics());
        assert_eq!(result.result_revision(), a.operation().result_revision());
    }
    assert_eq!(a.operation().effect(), OperationEffect::Complete);
    let document = direct_world
        .service
        .read()
        .snapshot()
        .document()
        .data()
        .clone();
    assert_eq!(
        mcp_world.service.read().snapshot().document().data(),
        &document
    );
    assert_eq!(
        legacy_world.service.read().snapshot().document().data(),
        &document
    );
    assert_eq!(direct_world.service.history().len(), 3);
    assert_eq!(mcp_world.service.history().len(), 3);
    assert_eq!(legacy_world.service.history().len(), 3);
    for (module, level, pan) in [("amp-1", 0.625, -0.25), ("amp-2", 0.375, 0.5)] {
        let (graph, node) = resolve_module(
            &direct_world.addresses,
            LegacyInstrumentId::new(0),
            module.parse().unwrap(),
        )
        .unwrap();
        let actual = direct_world.service.read();
        let node = actual
            .snapshot()
            .document()
            .dsp_graph(graph)
            .unwrap()
            .nodes
            .iter()
            .find(|n| n.id == node)
            .unwrap();
        let NodeDefinition::Amplifier(config) = &node.definition else {
            panic!()
        };
        assert_eq!(config.level.as_gain().as_f32(), level);
        assert_eq!(config.pan.as_f32(), pan);
    }
    // Replaying the same normalized requests with the captured precondition is
    // an ordinary stale operation in all adapters, never an implicit retry key.
    let a = direct_world.service.execute(expected, direct).unwrap();
    let b = mcp_world.service.execute(expected_mcp, mcp).unwrap();
    let c = legacy_world
        .service
        .execute(expected_legacy, legacy)
        .unwrap();
    assert_eq!(a.operation().effect(), OperationEffect::None);
    assert_eq!(
        a.operation().diagnostics()[0].code,
        DiagnosticCode::StaleRevision
    );
    assert_eq!(a.operation().diagnostics(), b.operation().diagnostics());
    assert_eq!(a.operation().diagnostics(), c.operation().diagnostics());
    assert_eq!(
        direct_world.service.read().snapshot().document().data(),
        &document
    );
}
#[test]
fn unsupported_or_invalid_source_fields_never_disappear_in_adapter_normalization() {
    let world = world();
    let before = world.service.read().snapshot().clone();
    let mut unknown = trace();
    unknown.tracks["tracks"][0]["colour"] = json!("red");
    let refusal = mcp(unknown, &world.baseline, &world.addresses).unwrap_err();
    assert_eq!(refusal, error(Refusal::Unsupported, "tracks/item/colour"));
    let mut unknown = serde_json::to_value(source_project(&world.baseline)).unwrap();
    unknown["song"]["unrecognized_authoring_intent"] = json!(1);
    assert!(legacy(unknown, &world.baseline, &world.addresses).is_err());
    let mut changed = source_project(&world.baseline);
    changed.song.track_mut(LegacyTrackId::new(27)).unwrap().solo = true;
    let refusal = legacy(
        serde_json::to_value(changed).unwrap(),
        &world.baseline,
        &world.addresses,
    )
    .unwrap_err();
    assert_eq!(refusal, error(Refusal::Unsupported, "track.solo"));
    let mut changed = source_project(&world.baseline);
    changed.global.octave_offset = 3;
    let refusal = legacy(
        serde_json::to_value(changed).unwrap(),
        &world.baseline,
        &world.addresses,
    )
    .unwrap_err();
    assert_eq!(
        refusal,
        error(Refusal::Unsupported, "/global/octave_offset")
    );
    let mut invalid = trace();
    invalid.parameters["params"][1]["value"] = json!(-0.5);
    let a = mcp(invalid, &world.baseline, &world.addresses).unwrap_err();
    let mut invalid = source_project(&world.baseline);
    invalid.instruments[0]
        .patch
        .modules
        .iter_mut()
        .find(|m| m.id == "amp-1")
        .unwrap()
        .parameters
        .insert("level".into(), ParamValue::Float(-0.5));
    let b = legacy(
        serde_json::to_value(invalid).unwrap(),
        &world.baseline,
        &world.addresses,
    )
    .unwrap_err();
    assert_eq!(a, b);
    assert_eq!(a, error(Refusal::InvalidValue, "parameter.level"));
    assert!(LinearGain::try_from(synth_core_v2::Gain::new(-0.5).unwrap()).is_err());
    assert_eq!(
        world.service.read().snapshot().revision(),
        before.revision()
    );
}
#[test]
fn real_wire_address_scope_and_placement_aliases_are_checked_before_admission() {
    let world = world();
    let mut request = trace();
    request.parameters["instrument_id"] = json!(99);
    assert_eq!(
        mcp(request, &world.baseline, &world.addresses).unwrap_err(),
        error(Refusal::UnknownAddress, "module")
    );
    let mut request = trace();
    request.parameters["params"][0]["module_id"] = json!("amp-99");
    assert_eq!(
        mcp(request, &world.baseline, &world.addresses).unwrap_err(),
        error(Refusal::UnknownAddress, "module")
    );
    let mut request = trace();
    request.placements["placements"][0]["start_tick"] = json!(481);
    assert_eq!(
        mcp(request, &world.baseline, &world.addresses).unwrap_err(),
        error(Refusal::InvalidValue, "placement.start")
    );
    let mut request = trace();
    request.placements["placements"][0]["length_beats"] = json!(1.5);
    assert_eq!(
        mcp(request, &world.baseline, &world.addresses).unwrap_err(),
        error(Refusal::InvalidValue, "placement.length")
    );
    let mut request = trace();
    request.placements["placements"][0]["track_id"] = json!(27);
    assert_eq!(
        mcp(request, &world.baseline, &world.addresses).unwrap_err(),
        error(Refusal::UnknownAddress, "track")
    );
    let mut duplicate = source_project(&world.baseline);
    let repeated = duplicate.instruments[0].patch.modules[0].clone();
    duplicate.instruments[0].patch.modules.push(repeated);
    assert!(
        legacy(
            serde_json::to_value(duplicate).unwrap(),
            &world.baseline,
            &world.addresses
        )
        .is_err()
    );
}

#[test]
fn actual_legacy_track_fields_are_retained_and_other_project_versions_refuse() {
    let mut world = world();
    let mut source = source_project(&world.baseline);
    let original = source.song.track_mut(LegacyTrackId::new(27)).unwrap();
    original.description = "Retained legacy track intent".into();
    original.volume = synth_core::NormalizedValue::new(0.375);
    original.pan = synth_core::BipolarValue::new(-0.625);
    original.mute = true;
    original.color = synth_sequencer::TrackColor::new(7, 11, 19);
    let (request, _) = legacy(
        serde_json::to_value(&source).unwrap(),
        &world.baseline,
        &world.addresses,
    )
    .unwrap();
    let result = world
        .service
        .execute(
            world.service.read().snapshot().revision().expected(),
            request,
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
    let snapshot = world.service.read();
    let synth_project_v2::document::Track::Instrument(actual) =
        snapshot.snapshot().document().data().tracks.last().unwrap()
    else {
        panic!()
    };
    assert_eq!(actual.metadata.description, "Retained legacy track intent");
    assert_eq!(actual.metadata.color, ProjectColor::new([7, 11, 19, 255]));
    assert_eq!(actual.mix.volume.as_normalized().as_f32(), 0.375);
    assert_eq!(actual.mix.pan.as_f32(), -0.625);
    assert!(actual.mix.mute);
    source.version = "unsupported-next-version".into();
    let refused = legacy(
        serde_json::to_value(source).unwrap(),
        &world.baseline,
        &world.addresses,
    )
    .unwrap_err();
    assert_eq!(refused, error(Refusal::Unsupported, "/version"));
    let mut repeated = trace();
    let slot = repeated.parameters["params"][0].clone();
    repeated.parameters["params"]
        .as_array_mut()
        .unwrap()
        .push(slot);
    assert_eq!(
        mcp(repeated, &world.baseline, &world.addresses).unwrap_err(),
        error(Refusal::Unsupported, "parameter.duplicate")
    );
}
