//! Development-only coexistence rehearsal, deliberately limited to one profile.
//!
//! Supported inventory: the complete `profile()` document, including its explicit
//! 12-TET tuning, one polyphonic MIDI instrument, constructor oscillator/output
//! settings, unity trims/mix, no tracks/patterns/placements/effects/assets,
//! 120 BPM / 4/4 transport without changes/loop/sections, and fixed graph.
//! Performance is Omni, all keys, zero transpose/glide, 8 voices, polyphonic /
//! oldest stealing, 1x oversampling, unison detune 10 cents / spread zero,
//! velocity amplitude sensitivity one / filter sensitivity zero. Editor focus,
//! layouts and note lanes are absent; the fixed row grid remains only in the
//! canonical capture. Fixed project name/description/song credit map to Song;
//! other fixed metadata/tuning labels remain in the canonical capture.
//! Only amplifier level/pan may vary. Real constructors
//! must round-trip those settings exactly; a private setter clamp refuses.
//! Allocation history, all identities, tuning and inert metadata remain canonical
//! truth in the retained snapshot. They are never reconstructed from a V1 save.
//! Every other changed/added/missing native value refuses with its JSON path.
//! This includes other instruments/topologies/modules, alternate identities,
//! samples, tuning, grids, automation, notes/placements, transport changes,
//! performance overrides, effects/sends, editor intent and metadata changes.
//! This is a bounded development test adapter, not full native V2 rendering.

use pertylizer::{
    patch::{ConnectionState, InstrumentState, ModuleState, Patch, Position},
    project::{GlobalProjectState, ProjectFile},
    session::SynthSession,
};
use std::{
    collections::BTreeMap,
    sync::{Arc, RwLock},
};
use synth_core::{
    AudioCallbackContext, AudioProcessor, BufferSize, ChannelCount, ModuleType, StreamInfo,
    audio::DeviceSampleRate,
    params::{AmplifierParam, Param},
};
use synth_engine::{EngineCommand, EngineHandle, ModuleId, SynthEngine};
use synth_project_v2::{
    assets::CanonicalAssets,
    authoring::{
        AllocationAuthority,
        application::ApplicationService,
        operations::{
            ApplicationCore, ApplicationLimits, AtomicEdit, DocumentByteCount, HistoryUnitCount,
            OperationCount, OperationEffect, ParameterBaseValue, PreparationByteCount,
            ProjectOperation, RetainedAssetByteCount,
        },
        revision::{
            DocumentRevisionOwner, OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot,
        },
    },
    document::ProjectCandidate,
    graph::NodeDefinition,
    identity::*,
};
use synth_v1_import::authoring::native_parameters::convert_native_parameters;

#[derive(Debug, thiserror::Error)]
enum ProjectionError {
    #[error("unsupported native value at {0}")]
    Unsupported(String),
    #[error("fresh runtime preparation failed: {0}")]
    Runtime(String),
}

/// Runtime addresses keep owner identity distinct from the module identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct RuntimeNodeAddress {
    instrument: synth_core::InstrumentId,
    module: ModuleId,
}

struct PreparedRuntime {
    source: ProjectSnapshot,
    project: ProjectFile,
    engine: SynthEngine,
    handle: EngineHandle,
    session: SynthSession,
    song: Arc<synth_sequencer::SharedSong>,
    library: Arc<RwLock<synth_sampler::SampleLibrary>>,
    nodes: BTreeMap<NodeId, RuntimeNodeAddress>,
}

fn callback() -> AudioCallbackContext {
    AudioCallbackContext {
        sample_rate: DeviceSampleRate::CD_QUALITY,
        frames: 64,
        channels: 2,
        stream_time: 0.0,
        sample_position: 0,
        output_latency: synth_core::Seconds::ZERO,
    }
}

/// Return the first unsupported path, including added fields and length changes.
/// Comparing the entire canonical tree prevents an unclassified field from being
/// ignored when the native schema grows. Nothing is removed from the snapshot.
fn first_difference(
    expected: &serde_json::Value,
    actual: &serde_json::Value,
    path: &str,
) -> Option<String> {
    match (expected, actual) {
        (serde_json::Value::Object(a), serde_json::Value::Object(b)) => {
            for key in a.keys().chain(b.keys()) {
                let next = format!("{path}/{key}");
                match (a.get(key), b.get(key)) {
                    (Some(a), Some(b)) => {
                        if let Some(p) = first_difference(a, b, &next) {
                            return Some(p);
                        }
                    }
                    _ => return Some(next),
                }
            }
            None
        }
        (serde_json::Value::Array(a), serde_json::Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(path.to_owned());
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (a, b))| first_difference(a, b, &format!("{path}/{i}")))
        }
        _ => (expected != actual).then(|| path.to_owned()),
    }
}

fn profile() -> ProjectCandidate {
    let (mut candidate, _) = super::legacy_identity_fixture::fixture();
    candidate.seed = None;
    candidate.patterns.clear();
    candidate.placements.clear();
    candidate.tracks.clear();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let instrument: InstrumentId = batch.allocate().unwrap();
    let patch: PatchId = batch.allocate().unwrap();
    let graph: GraphId = batch.allocate().unwrap();
    let channel: ChannelId = batch.allocate().unwrap();
    let inserts: GraphId = batch.allocate().unwrap();
    let kinds = [
        ModuleType::Oscillator,
        ModuleType::Amplifier,
        ModuleType::StereoOutput,
    ];
    let mut nodes = Vec::new();
    let mut ids = Vec::new();
    for kind in kinds {
        let id: NodeId = batch.allocate().unwrap();
        let (mut host, _) = super::Host::new(kind);
        let definition = convert_native_parameters(id, kind, &host.snapshot(kind)).unwrap();
        nodes.push(serde_json::json!({"id":id,"description":"","definition":definition}));
        ids.push(id);
    }
    let mut edges = Vec::new();
    for (from, from_port, to, to_port) in [
        (ids[0], "out", ids[1], "in"),
        (ids[1], "out_l", ids[2], "in_l"),
        (ids[1], "out_r", ids[2], "in_r"),
    ] {
        let id: EdgeId = batch.allocate().unwrap();
        edges.push(serde_json::json!({"id":id,"from":{"node":from,"port":from_port},"to":{"node":to,"port":to_port}}));
    }
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();
    let mut data = serde_json::to_value(candidate).unwrap();
    data["tunings"][0]["scale"]["degrees"] = serde_json::json!(
        (0..12)
            .map(|i| serde_json::json!({"kind":"cents","value":i * 100}))
            .collect::<Vec<_>>()
    );
    data["instruments"] = serde_json::json!([{
        "id":instrument,"name":"Coexistence voice","description":"","category":"uncategorized","color":null,
        "performance":{"midi_channel":{"omni":{}},"key_range":{"low":0,"high":127},
            "transpose":0.0,"max_voices":8,"allocation_mode":"polyphonic","stealing_strategy":"oldest",
            "oversampling":"one","unison_detune":10.0,"unison_spread":0.0,
            "velocity_amp_sensitivity":1.0,"velocity_filter_sensitivity":0.0,
            "tuning":{"kind":"project_default"},"preview_octave":0,"glide_override":null,"sidechain":null},
        "trim":1.0,"patch":{"id":patch,"metadata":{"name":"Coexistence patch","version":"1.0",
            "description":null,"notes":null,"author":null,"color":null,"tags":[]},
            "graph":{"id":graph,"nodes":nodes,"edges":edges,"output":null},"output_trim":1.0},
        "channel":{"id":channel,"mix":{"volume":1.0,"pan":0.0,"mute":false},
            "inserts":{"id":inserts,"nodes":[],"edges":[],"output":null},"insert_order":[]}
    }]);
    serde_json::from_value(data).unwrap()
}

fn prepare(source: ProjectSnapshot) -> Result<PreparedRuntime, ProjectionError> {
    let data = source.document().data();
    let mut expected = profile();
    // These two values are the entire variable parameter surface of this
    // rehearsal. All constructor/private-setter behavior is checked below.
    for node in &data
        .instruments
        .first()
        .ok_or_else(|| ProjectionError::Unsupported("/instruments".into()))?
        .patch
        .graph
        .nodes
    {
        if let Some(target) = expected.instruments[0]
            .patch
            .graph
            .nodes
            .iter_mut()
            .find(|n| n.id == node.id)
            && let (NodeDefinition::Amplifier(a), NodeDefinition::Amplifier(b)) =
                (&mut target.definition, &node.definition)
        {
            a.level = b.level;
            a.pan = b.pan;
        }
    }
    // The profile is validated through the same root canonicalization as input.
    let expected = expected
        .validate(source.assets())
        .map_err(|e| ProjectionError::Runtime(e.to_string()))?;
    let expected = serde_json::to_value(expected.data())
        .map_err(|e| ProjectionError::Runtime(e.to_string()))?;
    let actual = serde_json::to_value(data).map_err(|e| ProjectionError::Runtime(e.to_string()))?;
    if let Some(path) = first_difference(&expected, &actual, "") {
        return Err(ProjectionError::Unsupported(path));
    }
    let instrument = &data.instruments[0];
    let runtime_instrument = synth_core::InstrumentId::new(instrument.id.ordinal().as_u64());
    let mut nodes = BTreeMap::new();
    let mut patch = Patch::new(&instrument.patch.metadata.name);
    for node in &instrument.patch.graph.nodes {
        let kind = match node.definition {
            NodeDefinition::Oscillator(_) => ModuleType::Oscillator,
            NodeDefinition::Amplifier(_) => ModuleType::Amplifier,
            NodeDefinition::StereoOutput(_) => ModuleType::StereoOutput,
            _ => return Err(ProjectionError::Unsupported(format!("node {}", node.id))),
        };
        let instance = u16::try_from(node.id.ordinal().as_u64()).map_err(|_| {
            ProjectionError::Unsupported(format!("node {} runtime identity range", node.id))
        })?;
        let module = ModuleId::new(kind, instance);
        let (mut host, descriptor) = super::Host::new(kind);
        if let NodeDefinition::Amplifier(value) = &node.definition {
            host.set(Param::Amplifier(AmplifierParam::Level(
                synth_core::Gain::new(value.level.as_gain().as_f32()),
            )));
            host.set(Param::Amplifier(AmplifierParam::Pan(
                synth_core::BipolarValue::new(value.pan.as_f32()),
            )));
        }
        let effective = convert_native_parameters(node.id, kind, &host.snapshot(kind))
            .map_err(|e| ProjectionError::Runtime(e.to_string()))?;
        if effective != node.definition {
            return Err(ProjectionError::Unsupported(format!(
                "node {} private setter would change native value",
                node.id
            )));
        }
        patch.modules.push(ModuleState {
            id: module.to_string(),
            module_type: kind,
            position: Position { x: 0.0, y: 0.0 },
            description: String::new(),
            parameters: host.saved_values(&descriptor),
            scripts: BTreeMap::new(),
        });
        nodes.insert(
            node.id,
            RuntimeNodeAddress {
                instrument: runtime_instrument,
                module,
            },
        );
    }
    for edge in &instrument.patch.graph.edges {
        let from = nodes
            .get(&edge.from.node)
            .ok_or_else(|| ProjectionError::Runtime("missing source mapping".into()))?;
        let to = nodes
            .get(&edge.to.node)
            .ok_or_else(|| ProjectionError::Runtime("missing target mapping".into()))?;
        patch.connections.push(ConnectionState {
            from: (from.module.to_string(), edge.from.port.as_str().into()),
            to: (to.module.to_string(), edge.to.port.as_str().into()),
        });
    }
    let state: InstrumentState = serde_json::from_value(serde_json::json!({
        "id":runtime_instrument,"name":instrument.name,"channel":0,"volume":1.0,"pan":0.0,
        "muted":false,"solo":false,"patch":patch
    }))
    .map_err(|e| ProjectionError::Runtime(e.to_string()))?;
    let mut projected_song = synth_sequencer::Song::new(&data.metadata.name);
    projected_song
        .description
        .clone_from(&data.metadata.description);
    projected_song.author.clone_from(&data.metadata.song_author);
    let project = ProjectFile::new(
        vec![state],
        runtime_instrument.as_u64(),
        None,
        projected_song,
        GlobalProjectState {
            master_volume: synth_core::Gain::new(data.master.volume.as_gain().as_f32()),
            ..Default::default()
        },
    );
    let (mut engine, handle) = SynthEngine::new();
    engine.on_stream_start(&StreamInfo {
        sample_rate: DeviceSampleRate::CD_QUALITY,
        buffer_size: BufferSize::new(64),
        channels: ChannelCount::Stereo,
        output_latency: std::time::Duration::ZERO,
        input_latency: None,
    });
    let session = SynthSession::new(handle.command_sender(), Arc::clone(&handle.state));
    let song = Arc::new(synth_sequencer::SharedSong::new(
        synth_sequencer::Song::new("Preparing"),
    ));
    let library = Arc::new(RwLock::new(synth_sampler::SampleLibrary::default()));
    let report = pertylizer::project_apply::apply_project(&project, &session, &song, &library)
        .map_err(ProjectionError::Runtime)?;
    if !report.diagnostics.is_empty() {
        return Err(ProjectionError::Runtime(format!(
            "{:?}",
            report.diagnostics
        )));
    }
    for _ in 0..4 {
        engine.process(&mut [0.0; 128], &callback());
    }
    if !session.wait_for_pending_commands(0) || session.dropped_commands() != 0 {
        return Err(ProjectionError::Runtime(
            "fresh runtime command installation incomplete".into(),
        ));
    }
    Ok(PreparedRuntime {
        source,
        project,
        engine,
        handle,
        session,
        song,
        library,
        nodes,
    })
}

impl PreparedRuntime {
    fn replace(&mut self, source: ProjectSnapshot) -> Result<(), ProjectionError> {
        let prepared = prepare(source)?;
        *self = prepared;
        Ok(())
    }
    fn sound(&mut self) -> Vec<f32> {
        let instrument = self.nodes.values().next().unwrap().instrument;
        self.handle
            .send_blocking(EngineCommand::NoteOn {
                note: synth_core::MidiNote::A4,
                velocity: synth_core::Velocity::MAX,
                channel: synth_engine::MidiChannelSelection::CH1,
                instrument_id: Some(instrument),
            })
            .unwrap();
        let mut audio = vec![0.0; 128 * 64];
        for block in audio.as_chunks_mut::<128>().0 {
            self.engine.process(block, &callback());
        }
        audio
    }
}

fn open() -> DocumentRevisionOwner {
    OpenInstanceRegistry::new(OpenInstanceCount::new(1))
        .open(profile(), CanonicalAssets::default())
        .unwrap()
}
// Negative input fixtures deliberately exercise native values outside the
// adapter profile. Successful authoring below uses the application vocabulary.
fn edit_refusal_fixture(
    owner: &mut DocumentRevisionOwner,
    change: impl FnOnce(&mut ProjectCandidate),
) -> ProjectSnapshot {
    let before = owner.snapshot();
    let mut candidate = before.document().candidate();
    change(&mut candidate);
    let prepared = owner
        .prepare(
            before.revision().expected(),
            candidate,
            before.assets().clone(),
        )
        .unwrap();
    owner.commit(prepared).unwrap().snapshot().clone()
}

#[test]
fn committed_canonical_gain_and_pan_reach_real_audio_and_v1_saved_state() {
    let core = ApplicationCore::new(
        open(),
        ApplicationLimits {
            operations: OperationCount::new(8),
            document_bytes: DocumentByteCount::new(1_000_000),
            history_units: HistoryUnitCount::new(8),
            history_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(1 << 30),
            restoration_bytes: synth_project_v2::authoring::operations::HistoryByteCount::new(
                1 << 30,
            ),
            retained_asset_bytes: RetainedAssetByteCount::new(1_000_000),
            preparation_bytes: PreparationByteCount::new(4_000_000),
            copy_entities: synth_project_v2::authoring::copy::CopyEntityCount::new(4096),
            copy_choices: synth_project_v2::authoring::copy::CopyChoiceCount::new(4096),
        },
    )
    .unwrap();
    let mut service = ApplicationService::<()>::new(core);
    let original = service.read().snapshot().clone();
    let mut runtime = prepare(original.clone()).unwrap();
    let mapping = runtime.nodes.clone();
    let loud = runtime.sound();
    assert!(loud.iter().any(|v| v.abs() > 0.01));
    let graph = &original.document().data().instruments[0].patch.graph;
    let node = graph
        .nodes
        .iter()
        .find(|node| matches!(node.definition, NodeDefinition::Amplifier(_)))
        .unwrap()
        .id;
    let result = service
        .execute(
            original.revision().expected(),
            AtomicEdit::new(vec![
                ProjectOperation::SetParameterBase {
                    graph: graph.id,
                    node,
                    value: ParameterBaseValue::AmplifierLevel(
                        synth_project_v2::values::LinearGain::try_from(
                            synth_core_v2::Gain::new(0.125).unwrap(),
                        )
                        .unwrap(),
                    ),
                },
                ProjectOperation::SetParameterBase {
                    graph: graph.id,
                    node,
                    value: ParameterBaseValue::AmplifierPan(
                        synth_project_v2::values::Pan::try_from(-1.0).unwrap(),
                    ),
                },
            ]),
        )
        .unwrap();
    assert_eq!(result.operation().effect(), OperationEffect::Complete);
    assert!(result.scheduling_failure().is_none());
    let edited = service.read().snapshot().clone();
    assert_eq!(service.read().runtime().queued(), Some(edited.revision()));
    // The narrow coexistence harness does not impersonate a native host
    // activation: application telemetry remains unacknowledged here.
    assert_eq!(service.read().runtime().audible(), None);
    runtime.replace(edited.clone()).unwrap();
    assert_eq!(runtime.nodes, mapping);
    let quiet = runtime.sound();
    let left: f32 = quiet.as_chunks::<2>().0.iter().map(|p| p[0] * p[0]).sum();
    let right: f32 = quiet.as_chunks::<2>().0.iter().map(|p| p[1] * p[1]).sum();
    assert!(
        left > 0.0 && right < left * 0.001,
        "left={left},right={right}"
    );
    assert!(
        quiet.iter().map(|v| v.abs()).sum::<f32>()
            < loud.iter().map(|v| v.abs()).sum::<f32>() * 0.3
    );
    let saved = pertylizer::project_apply::build_project_from_engine(
        &runtime.session,
        &runtime.song,
        &runtime.library,
        Default::default(),
    );
    let amp = saved.instruments[0]
        .patch
        .modules
        .iter()
        .find(|m| m.module_type == ModuleType::Amplifier)
        .unwrap();
    assert_eq!(
        amp.parameters["level"],
        pertylizer::patch::ParamValue::Float(0.125)
    );
    assert_eq!(runtime.source.revision(), edited.revision());
    assert_eq!(
        service.read().snapshot().document().data(),
        edited.document().data()
    );
    assert_eq!(service.history().len(), 1);
    assert_ne!(original.revision(), edited.revision());
}

#[test]
fn unsupported_native_intent_and_private_setter_clamps_preserve_incumbent_audio() {
    let mut incumbent = prepare(open().snapshot()).unwrap();
    let mut control = prepare(open().snapshot()).unwrap();
    assert_eq!(incumbent.sound(), control.sound());
    let original = incumbent.source.revision();
    for case in 0..8 {
        let mut owner = open();
        let snapshot = edit_refusal_fixture(&mut owner, |data| match case {
            0 => data
                .metadata
                .description
                .push_str(" retained authored description"),
            1 => {
                data.instruments[0].performance.glide_override =
                    Some(serde_json::from_value(serde_json::json!(0.2)).unwrap())
            }
            2 => {
                data.instruments[0].patch.output_trim =
                    serde_json::from_value(serde_json::json!(0.5)).unwrap()
            }
            3 => data.editor.row_grid.rows = serde_json::from_value(serde_json::json!(32)).unwrap(),
            4 => {
                for node in &mut data.instruments[0].patch.graph.nodes {
                    if let NodeDefinition::Amplifier(value) = &mut node.definition {
                        value.level = serde_json::from_value(serde_json::json!(1000.0)).unwrap();
                    }
                }
            }
            5 => {
                for node in &mut data.instruments[0].patch.graph.nodes {
                    if let NodeDefinition::Oscillator(value) = &mut node.definition {
                        value.frequency = serde_json::from_value(serde_json::json!(880.0)).unwrap();
                    }
                }
            }
            6 => {
                let mut tuning = serde_json::to_value(&data.tunings[0]).unwrap();
                tuning["reference_frequency"] = serde_json::json!(450.0);
                data.tunings[0] = serde_json::from_value(tuning).unwrap();
            }
            _ => data.instruments.clear(),
        });
        let error = incumbent.replace(snapshot).err().unwrap().to_string();
        let expected_diagnostic = [
            "/metadata/description",
            "/instruments/0/performance/glide_override",
            "/instruments/0/patch/output_trim",
            "/editor/row_grid/rows",
            "private setter would change native value",
            "/definition/oscillator/frequency",
            "/tunings/0/reference_frequency",
            "/instruments",
        ][case];
        assert!(error.contains("unsupported native value"), "{error}");
        assert!(error.contains(expected_diagnostic), "case={case}: {error}");
        assert_eq!(incumbent.source.revision(), original);
        assert_eq!(incumbent.project.instruments.len(), 1);
    }
    // The old voices and DSP phase survive refusals exactly, not merely the old
    // project name. A freshly muted/rebuilt incumbent would fail this equality.
    let mut after = [0.0; 128];
    let mut expected = [0.0; 128];
    incumbent.engine.process(&mut after, &callback());
    control.engine.process(&mut expected, &callback());
    assert_eq!(after, expected);
    assert!(after.iter().any(|v| v.abs() > 0.01));
}

#[path = "canonical_save.rs"]
mod canonical_save;
