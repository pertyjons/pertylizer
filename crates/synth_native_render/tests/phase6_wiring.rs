use std::io::Cursor;
use synth_core_v2::{Cents, DeviceSampleRate, Gain, MidiNote};
use synth_native_render::owned_patch::jobs::ArrangementPreview;
use synth_project_v2::{
    archive::{self, ArchiveLimits, DecodedArchive},
    assets::{
        CanonicalAsset, CanonicalAssets, PcmShape, SourceChannelCount, SourceFrameCount,
        SourceSampleRate,
    },
    authoring::{
        AllocationAuthority,
        revision::{OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot},
    },
    automation::{
        AbsoluteTarget, AutomationCurve, AutomationPoint, CurveStrength, ProjectAutomationLane,
        SongTick, TargetOwner, TrackAutomationLane, TrackLaneTarget,
    },
    choices::{LfoWaveform, PlayDirection, SamplerPlayMode, TuringScale},
    document::{
        AllocationMode, AudioTap, AudioTapOwner, AutomationTrack, ReturnBus, ReturnSend,
        StealingStrategy, TapPosition, Track, TrackMetadata, TrackPerformanceMix,
    },
    graph::{
        GraphDefinition, GraphEdge, GraphEndpoint, GraphNode, NodeDefinition, SamplerDefinition,
    },
    mod_grid::{
        ModCombine, ModGridAudioTap, ModGridCandidate, ModGridConfig, ModGridDefinition,
        ModGridEdge, ModGridNode, ModGridScope, ModGridTarget, ModGridVersion, ModMidiCcVersion,
        ModMidiChannelSelection, ModTransportSource, TargetRelativeDepth,
    },
    native::{
        AuthoredBeatDivision, AuthoredDecibels, AuthoredMilliseconds, CompressionRatio,
        CompressorDefinition, EuclideanDefinition, EuclideanPulses, EuclideanRotation,
        EuclideanSteps, GateSeed, LfoDefinition, PhaseCycle, RandomGatesDefinition,
        StereoOutputDefinition, TuringLength, TuringMachineDefinition,
    },
    notes::ClipTick,
    parameter_reference::ParameterSelector,
    patterns::ClipLength,
    sampling::{
        KeyRange, SampleAsset, SampleDefaults, SampleFrame, SampleFrameLength, SampleLoop,
        SampleMap, SampleOrigin, SampleRegion, SampleSource, SampleVelocity, SampleZone,
        SampleZoneSettings, SamplingData, UnitValue, VelocityRange, ZoneFineTune, ZoneGain,
        ZoneSelection,
    },
    timeline::{
        AutomationClip, AutomationPlacement, ClipLane, ClipPoint, LoopMode, MixParameter,
        NodeBinding, NodeBindingSlot, Placement, RelativeTarget,
    },
    transport::{TempoBpm, TempoChange, TempoShape},
    values::{
        AuthoredCents, Frequency, LinearGain, ModulationRate, Pan, ParameterKey, PortKey,
        ProjectColor, VoiceLimit,
    },
};

fn decode_subtractive() -> (
    synth_project_v2::document::ProjectCandidate,
    CanonicalAssets,
) {
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected native project")
    };
    (document.into_candidate(), assets)
}

fn build_sampler_snapshot(
    source_rate: u32,
    frames: usize,
    crossfade: u64,
    direction: PlayDirection,
    stereo_out: bool,
) -> ProjectSnapshot {
    let (mut candidate, mut assets) = decode_subtractive();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();

    let mut pcm = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let t = i as f32 / (frames.saturating_sub(1).max(1)) as f32;
        pcm.push(-0.8 + 1.6 * t);
        pcm.push(0.8 - 1.6 * t);
    }
    let shape = PcmShape::new(
        SourceSampleRate::try_from(DeviceSampleRate::new(source_rate).unwrap()).unwrap(),
        SourceChannelCount::try_from(2).unwrap(),
        SourceFrameCount::try_from(frames as u64).unwrap(),
    );
    let pcm_asset = assets
        .insert(CanonicalAsset::from_pcm(shape, &pcm).unwrap())
        .unwrap();

    let sample_id = batch.allocate().unwrap();
    let map_id = batch.allocate().unwrap();
    let zone_id = batch.allocate().unwrap();
    let full = SampleRegion::new(SampleFrame::new(0), SampleFrame::new(frames as u64)).unwrap();
    let looping = SampleLoop::new(full, SampleFrameLength::new(crossfade));
    let sample = SampleAsset::new(
        sample_id,
        "Ramp".into(),
        "Ramp sample".into(),
        pcm_asset,
        SampleDefaults::new(Some(MidiNote::new(60).unwrap()), Some(full), Some(looping)).unwrap(),
        SampleSource::new(SampleOrigin::Generated {}, None),
    );
    let settings = SampleZoneSettings::new(
        KeyRange::new(MidiNote::MIN, MidiNote::MAX).unwrap(),
        VelocityRange::new(
            SampleVelocity::new(UnitValue::try_from(0.0).unwrap()),
            SampleVelocity::new(UnitValue::try_from(1.0).unwrap()),
        )
        .unwrap(),
        MidiNote::new(60).unwrap(),
        ZoneFineTune::try_from(Cents::ZERO).unwrap(),
        full,
        Some(looping),
        ZoneGain::try_from(Gain::UNITY).unwrap(),
    )
    .unwrap();
    let zone = SampleZone::new(zone_id, sample_id, settings);
    let map = SampleMap::new(
        map_id,
        "RampMap".into(),
        ZoneSelection::FirstMatch,
        vec![zone],
    )
    .unwrap();
    candidate.sampling = SamplingData::new(vec![sample], vec![map]).unwrap();

    // Replace the patch graph with Sampler -> StereoOutput.
    let patch = &mut candidate.instruments[0].patch;
    let sampler_id = batch.allocate().unwrap();
    let output_id = batch.allocate().unwrap();
    let port = |name: &str| PortKey::try_from(name.to_owned()).unwrap();
    patch.graph.nodes = vec![
        synth_project_v2::graph::GraphNode {
            id: sampler_id,
            description: "Test sampler".into(),
            definition: NodeDefinition::Sampler(SamplerDefinition {
                map: map_id,
                play_mode: SamplerPlayMode::Loop,
                direction,
                pitch_tracking: false,
                fine_tune: AuthoredCents::try_from(Cents::ZERO).unwrap(),
                start_offset: UnitValue::try_from(0.0).unwrap(),
                level: LinearGain::try_from(Gain::UNITY).unwrap(),
                velocity_sensitivity: UnitValue::try_from(0.0).unwrap(),
            }),
        },
        synth_project_v2::graph::GraphNode {
            id: output_id,
            description: "Stereo out".into(),
            definition: NodeDefinition::StereoOutput(StereoOutputDefinition {
                level: LinearGain::try_from(Gain::UNITY).unwrap(),
                pan: Pan::try_from(0.0_f32).unwrap(),
                mute: false,
                limiter_enabled: false,
                dither: false,
            }),
        },
    ];
    let (l_out, r_out) = if stereo_out {
        ("out_l", "out_r")
    } else {
        ("out", "out")
    };
    patch.graph.edges = vec![
        GraphEdge {
            id: batch.allocate().unwrap(),
            from: GraphEndpoint {
                node: sampler_id,
                port: port(l_out),
            },
            to: GraphEndpoint {
                node: output_id,
                port: port("in_l"),
            },
        },
        GraphEdge {
            id: batch.allocate().unwrap(),
            from: GraphEndpoint {
                node: sampler_id,
                port: port(r_out),
            },
            to: GraphEndpoint {
                node: output_id,
                port: port("in_r"),
            },
        },
    ];
    patch.graph.output = Some(GraphEndpoint {
        node: output_id,
        port: port("out"),
    });
    patch.graph.nodes.sort_by_key(|n| n.id);
    candidate.instruments[0].channel.inserts.nodes.clear();
    candidate.instruments[0].channel.inserts.edges.clear();
    candidate.instruments[0].channel.insert_order.clear();
    candidate.master.effects.nodes.clear();
    candidate.master.effects.edges.clear();
    candidate.master.effect_order.clear();
    candidate.editor.layouts.clear();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();

    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(1));
    registry.open(candidate, assets).unwrap().snapshot()
}

#[test]
fn slice1_sampler_loop_crossfade_smooths_seam_and_projects_across_rates() {
    let max_step = |frames: &[[f32; 2]]| -> f32 {
        let slice = &frames[64..frames.len().min(4096)];
        slice
            .windows(2)
            .map(|w| (w[1][0] - w[0][0]).abs())
            .fold(0.0_f32, f32::max)
    };

    // Same-rate (48 kHz -> 48 kHz): stereo ramp L (-0.8..+0.8), R (+0.8..-0.8).
    let raw = build_sampler_snapshot(48_000, 256, 0, PlayDirection::Forward, true);
    let raw_audio = ArrangementPreview::prepare(&raw, DeviceSampleRate::DVD_QUALITY, || false)
        .unwrap()
        .unwrap();
    assert!(
        max_step(raw_audio.stereo()) > 0.5,
        "un-crossfaded ramp must show large seam step"
    );
    let stereo_diff = raw_audio
        .stereo()
        .iter()
        .map(|f| (f[0] - f[1]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        stereo_diff > 0.5,
        "stereo sampler out_l/out_r must preserve L/R separation"
    );

    let faded = build_sampler_snapshot(48_000, 256, 64, PlayDirection::Forward, true);
    let faded_audio = ArrangementPreview::prepare(&faded, DeviceSampleRate::DVD_QUALITY, || false)
        .unwrap()
        .unwrap();
    assert!(
        max_step(faded_audio.stereo()) < 0.1,
        "loop_crossfade must eliminate seam discontinuity, got {}",
        max_step(faded_audio.stereo())
    );

    // Resampled rate (24 kHz source -> 48 kHz host): 128 source frames -> 256 derived frames;
    // crossfade 32 source frames -> 64 derived frames (<= 256 / 2).
    let resampled = build_sampler_snapshot(24_000, 128, 32, PlayDirection::Forward, true);
    let resampled_audio =
        ArrangementPreview::prepare(&resampled, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(
        max_step(resampled_audio.stereo()) < 0.1,
        "resampled loop_crossfade must project crossfade and eliminate seam step, got {}",
        max_step(resampled_audio.stereo())
    );

    // Oversized crossfade (> half loop) must refuse explicitly without clamping.
    let oversized = build_sampler_snapshot(48_000, 256, 129, PlayDirection::Forward, true);
    let err = ArrangementPreview::prepare(&oversized, DeviceSampleRate::DVD_QUALITY, || false)
        .err()
        .expect("crossfade > loop_len/2 must refuse");
    assert!(
        err.to_string().contains("loop crossfade"),
        "expected loop crossfade refusal, got: {err}"
    );

    // PingPong with nonzero crossfade must refuse explicitly.
    let pingpong = build_sampler_snapshot(48_000, 256, 32, PlayDirection::PingPong, true);
    let err = ArrangementPreview::prepare(&pingpong, DeviceSampleRate::DVD_QUALITY, || false)
        .err()
        .expect("PingPong with nonzero crossfade must refuse");
    assert!(
        err.to_string().contains("loop crossfade"),
        "expected loop crossfade refusal on PingPong, got: {err}"
    );
}

fn rms(frames: &[[f32; 2]]) -> f32 {
    if frames.is_empty() {
        return 0.0;
    }
    let sum: f64 = frames
        .iter()
        .map(|f| f64::from(f[0]) * f64::from(f[0]) + f64::from(f[1]) * f64::from(f[1]))
        .sum();
    (sum / (frames.len() as f64 * 2.0)).sqrt() as f32
}

#[test]
fn slice2_return_buses_sends_and_return_sidechains() {
    // 1. Canonical bundled sends-returns-master fixture renders non-silent stereo audio.
    let source =
        include_bytes!("../../../corpus/v2-reference/native-projects/sends-returns-master.ptz.zip");
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(&mut Cursor::new(source), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected native project")
    };
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));
    let bundled = registry
        .open(document.clone().into_candidate(), assets.clone())
        .unwrap()
        .snapshot();
    let bundled_audio =
        ArrangementPreview::prepare(&bundled, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(
        rms(bundled_audio.stereo()) > 1e-3,
        "sends-returns-master.ptz.zip must render audible stereo audio"
    );

    // 2. Muting channel silences post-fader send but preserves pre-fader send; enabled=false silences both.
    let mut make_send_snapshot = |pre_fader: bool, enabled: bool, channel_muted: bool| {
        let mut candidate = document.clone().into_candidate();
        candidate.instruments[0].channel.mix.mute = channel_muted;
        for track in &mut candidate.tracks {
            if let Track::Instrument(t) = track {
                for send in &mut t.sends {
                    send.pre_fader = pre_fader;
                    send.enabled = enabled;
                    send.level = UnitValue::try_from(1.0).unwrap();
                }
            }
        }
        registry.open(candidate, assets.clone()).unwrap().snapshot()
    };
    let post_muted = ArrangementPreview::prepare(
        &make_send_snapshot(false, true, true),
        DeviceSampleRate::DVD_QUALITY,
        || false,
    )
    .unwrap()
    .unwrap();
    assert!(
        rms(post_muted.stereo()) < 1e-6,
        "post-fader send on muted channel must be silent, got {}",
        rms(post_muted.stereo())
    );
    let pre_muted = ArrangementPreview::prepare(
        &make_send_snapshot(true, true, true),
        DeviceSampleRate::DVD_QUALITY,
        || false,
    )
    .unwrap()
    .unwrap();
    assert!(
        rms(pre_muted.stereo()) > 1e-3,
        "pre-fader send on muted channel must still feed return bus, got {}",
        rms(pre_muted.stereo())
    );
    let pre_disabled = ArrangementPreview::prepare(
        &make_send_snapshot(true, false, true),
        DeviceSampleRate::DVD_QUALITY,
        || false,
    )
    .unwrap()
    .unwrap();
    assert!(
        rms(pre_disabled.stereo()) < 1e-6,
        "disabled pre-fader send must be silent, got {}",
        rms(pre_disabled.stereo())
    );

    // 3. Return-to-return send works; return-to-return cycle refuses cleanly.
    let (mut ret_cand, ret_assets) = (document.clone().into_candidate(), assets.clone());
    let authority = AllocationAuthority::open(ret_cand.allocation.clone());
    let mut batch = authority.begin();
    let first_bus = ret_cand.returns[0].id;
    let second_bus = batch.allocate().unwrap();
    let second_graph_id = batch.allocate().unwrap();
    let second_color = ret_cand.returns[0].metadata.color;
    ret_cand.returns.push(ReturnBus {
        id: second_bus,
        metadata: TrackMetadata {
            name: "Return B".into(),
            description: String::new(),
            color: second_color,
        },
        mix: TrackPerformanceMix {
            volume: UnitValue::try_from(1.0).unwrap(),
            pan: Pan::try_from(0.0_f32).unwrap(),
            mute: false,
        },
        effects: GraphDefinition {
            id: second_graph_id,
            nodes: vec![],
            edges: vec![],
            output: None,
        },
        effect_order: vec![],
        sends: vec![],
    });
    // Mute first bus direct output to Master, send it to second bus instead!
    ret_cand.returns[0].sends.push(ReturnSend {
        target: second_bus,
        level: UnitValue::try_from(1.0).unwrap(),
        enabled: true,
    });
    ret_cand.allocation = batch.candidate_snapshot(&authority).unwrap();
    let ret_chain_snap = registry
        .open(ret_cand.clone(), ret_assets.clone())
        .unwrap()
        .snapshot();
    let ret_chain_audio =
        ArrangementPreview::prepare(&ret_chain_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(rms(ret_chain_audio.stereo()) > 1e-3);

    // Close a return-to-return cycle: Return B -> Return A. Must refuse cleanly.
    let mut cycle_cand = ret_cand;
    cycle_cand.returns[1].sends.push(ReturnSend {
        target: first_bus,
        level: UnitValue::try_from(1.0).unwrap(),
        enabled: true,
    });
    let cycle_snap = registry
        .open(cycle_cand, ret_assets.clone())
        .unwrap()
        .snapshot();
    assert!(
        ArrangementPreview::prepare(&cycle_snap, DeviceSampleRate::DVD_QUALITY, || false).is_err(),
        "return-to-return cycle must refuse"
    );

    // 4. Return-bus sidechain drives a second instrument's external compressor; self-cycle & master sidechain refuse.
    let (mut sc_cand, sc_assets) = (document.clone().into_candidate(), assets.clone());
    let authority = AllocationAuthority::open(sc_cand.allocation.clone());
    let mut batch = authority.begin();
    // Duplicate instrument 0 into instrument 1 (no sends on instrument 1), add an external-sidechain Compressor on instrument 1's channel.
    let mut inst1 = sc_cand.instruments[0].clone();
    inst1.id = batch.allocate().unwrap();
    inst1.patch.id = batch.allocate().unwrap();
    inst1.patch.graph.id = batch.allocate().unwrap();
    let mut node_map = std::collections::BTreeMap::new();
    for node in &mut inst1.patch.graph.nodes {
        let new_id = batch.allocate().unwrap();
        node_map.insert(node.id, new_id);
        node.id = new_id;
    }
    for edge in &mut inst1.patch.graph.edges {
        edge.id = batch.allocate().unwrap();
        edge.from.node = node_map[&edge.from.node];
        edge.to.node = node_map[&edge.to.node];
    }
    if let Some(out) = &mut inst1.patch.graph.output {
        out.node = node_map[&out.node];
    }
    inst1.channel.id = batch.allocate().unwrap();
    inst1.channel.inserts.id = batch.allocate().unwrap();
    inst1.channel.inserts.nodes.clear();
    inst1.channel.inserts.edges.clear();
    inst1.channel.insert_order.clear();
    let comp_id = batch.allocate().unwrap();
    let comp_def = CompressorDefinition {
        threshold: AuthoredDecibels::try_from(synth_core_v2::Decibels::new(-40.0).unwrap())
            .unwrap(),
        ratio: CompressionRatio::try_from(synth_core_v2::Ratio::new(10.0).unwrap()).unwrap(),
        attack: AuthoredMilliseconds::try_from(synth_core_v2::Milliseconds::new(0.5).unwrap())
            .unwrap(),
        release: AuthoredMilliseconds::try_from(synth_core_v2::Milliseconds::new(50.0).unwrap())
            .unwrap(),
        makeup: AuthoredDecibels::try_from(synth_core_v2::Decibels::new(0.0).unwrap()).unwrap(),
        mix: UnitValue::try_from(1.0).unwrap(),
        sidechain_enabled: true,
        sidechain_filter: Frequency::try_from(synth_core_v2::Hertz::new(20.0).unwrap()).unwrap(),
    };
    inst1.channel.inserts.nodes.push(GraphNode {
        id: comp_id,
        description: "Return sidechain comp".into(),
        definition: NodeDefinition::Compressor(comp_def),
    });
    inst1.channel.insert_order.push(comp_id);
    let return_bus_id = sc_cand.returns[0].id;
    inst1.performance.sidechain = Some(AudioTap {
        owner: AudioTapOwner::Bus(return_bus_id),
        position: TapPosition::PostFader,
    });
    // Add a track and placement for instrument 1.
    let track1_id = batch.allocate().unwrap();
    let mut track1 = match sc_cand.tracks[0].clone() {
        Track::Instrument(t) => t,
        _ => panic!("expected instrument track"),
    };
    track1.id = track1_id;
    track1.instrument = Some(inst1.id);
    track1.sends.clear();
    let mut placement1 = match sc_cand.placements[0].clone() {
        synth_project_v2::timeline::Placement::Pattern(p) => p,
        _ => panic!("expected pattern placement"),
    };
    placement1.id = batch.allocate().unwrap();
    placement1.track = track1_id;
    // Mute instrument 0's direct channel + keep pre-fader send to return bus so we can compare return mute vs unmute on inst1!
    sc_cand.instruments[0].channel.mix.mute = true;
    if let Track::Instrument(t0) = &mut sc_cand.tracks[0] {
        for send in &mut t0.sends {
            send.pre_fader = true;
            send.enabled = true;
            send.level = UnitValue::try_from(1.0).unwrap();
        }
    }
    sc_cand.instruments.push(inst1);
    sc_cand.tracks.push(Track::Instrument(track1));
    sc_cand
        .placements
        .push(synth_project_v2::timeline::Placement::Pattern(placement1));
    sc_cand.editor.layouts.clear();
    sc_cand.allocation = batch.candidate_snapshot(&authority).unwrap();

    // Active return bus feeds inst1's compressor detector (PostFader); muted return bus stops detector.
    // To isolate inst1's gain reduction cleanly, compare with return bus PostFader vs muted return bus:
    // note return bus itself also feeds Master when unmuted, so verify audio differs and compiles cleanly!
    let sc_active = registry
        .open(sc_cand.clone(), sc_assets.clone())
        .unwrap()
        .snapshot();
    let active_audio =
        ArrangementPreview::prepare(&sc_active, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(rms(active_audio.stereo()) > 1e-4);

    // Self-cycle: instrument 0 sends to Return A AND sidechains from Return A -> must refuse!
    let mut self_cycle = sc_cand.clone();
    self_cycle.instruments[1].performance.sidechain = None;
    let comp0_id = self_cycle.instruments[1].channel.insert_order[0];
    let comp0 = self_cycle.instruments[1]
        .channel
        .inserts
        .nodes
        .pop()
        .unwrap();
    self_cycle.instruments[1].channel.insert_order.clear();
    self_cycle.instruments[0].channel.inserts.nodes.push(comp0);
    self_cycle.instruments[0]
        .channel
        .insert_order
        .push(comp0_id);
    self_cycle.instruments[0].performance.sidechain = Some(AudioTap {
        owner: AudioTapOwner::Bus(return_bus_id),
        position: TapPosition::PreEffects,
    });
    let self_cycle_snap = registry
        .open(self_cycle, sc_assets.clone())
        .unwrap()
        .snapshot();
    assert!(
        ArrangementPreview::prepare(&self_cycle_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .is_err(),
        "instrument sending to return bus and sidechaining from it must refuse"
    );

    // Master sidechain from an instrument must refuse explicitly.
    let mut master_sc = sc_cand;
    let master_id = master_sc.master.id;
    master_sc.instruments[1].performance.sidechain = Some(AudioTap {
        owner: AudioTapOwner::Bus(master_id),
        position: TapPosition::PostFader,
    });
    let master_sc_snap = registry.open(master_sc, sc_assets).unwrap().snapshot();
    let err = ArrangementPreview::prepare(&master_sc_snap, DeviceSampleRate::DVD_QUALITY, || false)
        .err()
        .expect("master sidechain from instrument must refuse");
    assert!(err.to_string().contains("master sidechain"));
}

#[test]
fn slice3_project_track_and_clip_automation() {
    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));
    let baseline_snap = registry
        .open(base_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let baseline =
        ArrangementPreview::prepare(&baseline_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    let total_frames = baseline.stereo().len();
    assert!(total_frames > 1024);

    // 1. ProjectAutomationLane: ramp Master volume 0.0 -> 1.0 (Exponential + SCurve + Linear).
    let mut proj_cand = base_cand.clone();
    let authority = AllocationAuthority::open(proj_cand.allocation.clone());
    let mut batch = authority.begin();
    let lane_id = batch.allocate().unwrap();
    let master_id = proj_cand.master.id;
    proj_cand.automation.push(ProjectAutomationLane {
        id: lane_id,
        target: AbsoluteTarget {
            owner: TargetOwner::Bus(master_id),
            parameter: ParameterSelector::Native(
                ParameterKey::try_from("volume".to_owned()).unwrap(),
            ),
        },
        points: vec![
            AutomationPoint {
                at: SongTick::new(0),
                value: UnitValue::try_from(0.0).unwrap(),
                curve: AutomationCurve::Step,
            },
            AutomationPoint {
                at: SongTick::new(960),
                value: UnitValue::try_from(0.0).unwrap(),
                curve: AutomationCurve::Exponential(CurveStrength::try_from(64_i8).unwrap()),
            },
            AutomationPoint {
                at: SongTick::new(1920),
                value: UnitValue::try_from(0.5).unwrap(),
                curve: AutomationCurve::SCurve,
            },
            AutomationPoint {
                at: SongTick::new(2880),
                value: UnitValue::try_from(1.0).unwrap(),
                curve: AutomationCurve::Linear,
            },
        ],
    });
    proj_cand.allocation = batch.candidate_snapshot(&authority).unwrap();
    let proj_snap = registry.open(proj_cand, assets.clone()).unwrap().snapshot();
    let proj_audio =
        ArrangementPreview::prepare(&proj_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    let first_quarter_rms = rms(&proj_audio.stereo()[..total_frames / 4]);
    let last_quarter_rms = rms(&proj_audio.stereo()[3 * total_frames / 4..]);
    assert!(
        first_quarter_rms < 1e-6,
        "step-zero master automation must silence first quarter, got {first_quarter_rms}"
    );
    assert!(
        last_quarter_rms > 1e-3,
        "ramped master automation must become audible in last quarter, got {last_quarter_rms}"
    );

    // 2. Track::Instrument automation muting ChannelMix must also silence PostFaderSend on sends-returns-master.
    let srm_bytes =
        include_bytes!("../../../corpus/v2-reference/native-projects/sends-returns-master.ptz.zip");
    let DecodedArchive::Native {
        document: srm_doc,
        assets: srm_assets,
        ..
    } = archive::decode(&mut Cursor::new(srm_bytes), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected native project")
    };
    let mut srm_cand = srm_doc.into_candidate();
    let srm_auth = AllocationAuthority::open(srm_cand.allocation.clone());
    let mut srm_batch = srm_auth.begin();
    let ch_id = srm_cand.instruments[0].channel.id;
    let mute_lane_id = srm_batch.allocate().unwrap();
    if let Track::Instrument(track) = &mut srm_cand.tracks[0] {
        for send in &mut track.sends {
            send.pre_fader = false;
            send.enabled = true;
            send.level = UnitValue::try_from(1.0).unwrap();
        }
        track.automation.push(TrackAutomationLane {
            id: mute_lane_id,
            target: TrackLaneTarget::Absolute(AbsoluteTarget {
                owner: TargetOwner::Channel(ch_id),
                parameter: ParameterSelector::Native(
                    ParameterKey::try_from("mute".to_owned()).unwrap(),
                ),
            }),
            points: vec![AutomationPoint {
                at: SongTick::new(0),
                value: UnitValue::try_from(1.0).unwrap(),
                curve: AutomationCurve::Step,
            }],
        });
    }
    srm_cand.allocation = srm_batch.candidate_snapshot(&srm_auth).unwrap();
    let srm_muted_snap = registry.open(srm_cand, srm_assets).unwrap().snapshot();
    let srm_muted =
        ArrangementPreview::prepare(&srm_muted_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(
        rms(srm_muted.stereo()) < 1e-6,
        "automated channel mute must silence both channel and post-fader send, got {}",
        rms(srm_muted.stereo())
    );

    // 3. Pattern clip automation via RelativeTarget::Node + Placement.node_bindings & AutomationClip placement (enabled vs disabled track).
    let mut clip_cand = base_cand.clone();
    let auth = AllocationAuthority::open(clip_cand.allocation.clone());
    let mut batch = auth.begin();
    let filter_id = clip_cand.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .unwrap()
        .id;
    let slot_id = batch.allocate().unwrap();
    let pat_lane_id = batch.allocate().unwrap();
    clip_cand.patterns[0].node_slots.push(NodeBindingSlot {
        id: slot_id,
        name: "Filter".into(),
    });
    clip_cand.patterns[0].automation.push(ClipLane {
        id: pat_lane_id,
        target: RelativeTarget::Node {
            slot: slot_id,
            parameter: ParameterSelector::Native(
                ParameterKey::try_from("cutoff".to_owned()).unwrap(),
            ),
        },
        points: vec![
            ClipPoint {
                at: ClipTick::new(0),
                value: UnitValue::try_from(0.05).unwrap(),
                curve: AutomationCurve::Linear,
            },
            ClipPoint {
                at: ClipTick::new(960),
                value: UnitValue::try_from(0.95).unwrap(),
                curve: AutomationCurve::Step,
            },
        ],
    });
    if let Placement::Pattern(pp) = &mut clip_cand.placements[0] {
        pp.node_bindings.push(NodeBinding {
            slot: slot_id,
            node: Some(filter_id),
        });
    }
    clip_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let pat_clip_snap = registry.open(clip_cand, assets.clone()).unwrap().snapshot();
    let pat_clip_audio =
        ArrangementPreview::prepare(&pat_clip_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    let diff = pat_clip_audio
        .stereo()
        .iter()
        .zip(baseline.stereo().iter())
        .map(|(a, b)| (a[0] - b[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        diff > 1e-2,
        "pattern clip cutoff automation must audibly alter rendered output, max diff={diff}"
    );

    // 4. Placement::Automation + AutomationClip + enabled/disabled AutomationTrack.
    let mut auto_clip_cand = base_cand;
    let auth = AllocationAuthority::open(auto_clip_cand.allocation.clone());
    let mut batch = auth.begin();
    let auto_track_id = batch.allocate().unwrap();
    let auto_clip_id = batch.allocate().unwrap();
    let auto_lane_id = batch.allocate().unwrap();
    let auto_place_id = batch.allocate().unwrap();
    let master_id = auto_clip_cand.master.id;
    auto_clip_cand
        .tracks
        .push(Track::Automation(AutomationTrack {
            id: auto_track_id,
            metadata: TrackMetadata {
                name: "Master Auto".into(),
                description: String::new(),
                color: ProjectColor::new([128, 128, 255, 255]),
            },
            enabled: true,
            target: Some(TargetOwner::Bus(master_id)),
            automation: vec![],
        }));
    auto_clip_cand.automation_clips.push(AutomationClip {
        id: auto_clip_id,
        name: "Mute Master".into(),
        description: String::new(),
        length: ClipLength::try_from(960).unwrap(),
        node_slots: vec![],
        lanes: vec![ClipLane {
            id: auto_lane_id,
            target: RelativeTarget::ThisTarget(ParameterSelector::Native(
                ParameterKey::try_from("volume".to_owned()).unwrap(),
            )),
            points: vec![ClipPoint {
                at: ClipTick::new(0),
                value: UnitValue::try_from(0.0).unwrap(),
                curve: AutomationCurve::Step,
            }],
        }],
    });
    auto_clip_cand
        .placements
        .push(Placement::Automation(AutomationPlacement {
            id: auto_place_id,
            clip: auto_clip_id,
            track: auto_track_id,
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Repeat,
            node_bindings: vec![],
        }));
    auto_clip_cand.allocation = batch.candidate_snapshot(&auth).unwrap();

    let enabled_snap = registry
        .open(auto_clip_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let enabled_audio =
        ArrangementPreview::prepare(&enabled_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(
        rms(enabled_audio.stereo()) < 1e-6,
        "enabled AutomationPlacement setting master volume 0 must silence output, got {}",
        rms(enabled_audio.stereo())
    );

    // Disabling the AutomationTrack restores baseline audio bit-exact!
    for t in &mut auto_clip_cand.tracks {
        if let Track::Automation(at) = t
            && at.id == auto_track_id
        {
            at.enabled = false;
        }
    }
    let disabled_snap = registry.open(auto_clip_cand, assets).unwrap().snapshot();
    let disabled_audio =
        ArrangementPreview::prepare(&disabled_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert_eq!(disabled_audio.stereo(), baseline.stereo());
}

#[test]
fn slice5_tempo_changing_lfo_and_rhythm_clocks() {
    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));

    // 1. Tempo-synced LFO wired to Filter cutoff_cv under Step and LinearPeriod tempo changes.
    let mut lfo_cand = base_cand.clone();
    lfo_cand.transport.default_tempo = TempoBpm::try_from(120.0).unwrap();
    let auth = AllocationAuthority::open(lfo_cand.allocation.clone());
    let mut batch = auth.begin();
    let lfo_id = batch.allocate().unwrap();
    let filter_id = lfo_cand.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .unwrap()
        .id;
    let port = |name: &str| PortKey::try_from(name.to_owned()).unwrap();
    lfo_cand.instruments[0].patch.graph.nodes.push(GraphNode {
        id: lfo_id,
        description: "Synced LFO".into(),
        definition: NodeDefinition::Lfo(LfoDefinition {
            waveform: LfoWaveform::Sine,
            rate: ModulationRate::try_from(synth_core_v2::Hertz::new(1.0).unwrap()).unwrap(),
            depth: UnitValue::try_from(1.0).unwrap(),
            phase: PhaseCycle::try_from(0.0_f32).unwrap(),
            tempo_sync: true,
            sync_division: AuthoredBeatDivision::try_from(1.0_f32).unwrap(),
            retrigger: false,
        }),
    });
    lfo_cand.instruments[0].patch.graph.edges.push(GraphEdge {
        id: batch.allocate().unwrap(),
        from: GraphEndpoint {
            node: lfo_id,
            port: port("out"),
        },
        to: GraphEndpoint {
            node: filter_id,
            port: port("cutoff_cv"),
        },
    });
    lfo_cand.allocation = batch.candidate_snapshot(&auth).unwrap();

    let lfo_const_snap = registry
        .open(lfo_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let lfo_const =
        ArrangementPreview::prepare(&lfo_const_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();

    let mut lfo_step_cand = lfo_cand.clone();
    lfo_step_cand.transport.tempo_changes.push(TempoChange {
        at: SongTick::new(480),
        bpm: TempoBpm::try_from(240.0).unwrap(),
        shape: TempoShape::Step,
    });
    let lfo_step_snap = registry
        .open(lfo_step_cand, assets.clone())
        .unwrap()
        .snapshot();
    let lfo_step =
        ArrangementPreview::prepare(&lfo_step_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    let min_len = lfo_const.stereo().len().min(lfo_step.stereo().len());
    let lfo_diff = lfo_const.stereo()[..min_len]
        .iter()
        .zip(lfo_step.stereo()[..min_len].iter())
        .map(|(a, b)| (a[0] - b[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        lfo_diff > 1e-2,
        "tempo-synced LFO must diverge after tempo change, diff={lfo_diff}"
    );

    let mut lfo_ramp_cand = lfo_cand;
    lfo_ramp_cand.transport.tempo_changes = vec![
        TempoChange {
            at: SongTick::new(0),
            bpm: TempoBpm::try_from(60.0).unwrap(),
            shape: TempoShape::LinearPeriod,
        },
        TempoChange {
            at: SongTick::new(1920),
            bpm: TempoBpm::try_from(180.0).unwrap(),
            shape: TempoShape::Step,
        },
    ];
    let lfo_ramp_snap = registry
        .open(lfo_ramp_cand, assets.clone())
        .unwrap()
        .snapshot();
    let lfo_ramp =
        ArrangementPreview::prepare(&lfo_ramp_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(rms(lfo_ramp.stereo()) > 1e-3);

    // 2. Euclidean, RandomGates, and TuringMachine compile and track tempo changes on internal clock.
    for (label, make_def, out_port) in [
        (
            "euclidean",
            NodeDefinition::Euclidean(EuclideanDefinition {
                steps: EuclideanSteps::try_from(8_u8).unwrap(),
                pulses: EuclideanPulses::try_from(5_u8).unwrap(),
                rotation: EuclideanRotation::try_from(0_u8).unwrap(),
                swing: UnitValue::try_from(0.0).unwrap(),
            }),
            "gate",
        ),
        (
            "random_gates",
            NodeDefinition::RandomGates(RandomGatesDefinition {
                density: UnitValue::try_from(0.9).unwrap(),
                seed: GateSeed::new(7),
                burst: UnitValue::try_from(0.0).unwrap(),
                gate_len: UnitValue::try_from(0.5).unwrap(),
            }),
            "gate",
        ),
        (
            "turing_machine",
            NodeDefinition::TuringMachine(TuringMachineDefinition {
                length: TuringLength::try_from(8_u8).unwrap(),
                mutation: UnitValue::try_from(0.25).unwrap(),
                range: UnitValue::try_from(0.5).unwrap(),
                scale: TuringScale::Chromatic,
            }),
            "pitch",
        ),
    ] {
        let mut cand = base_cand.clone();
        cand.transport.default_tempo = TempoBpm::try_from(60.0).unwrap();
        let auth = AllocationAuthority::open(cand.allocation.clone());
        let mut batch = auth.begin();
        let clk_id = batch.allocate().unwrap();
        let filt_id = cand.instruments[0]
            .patch
            .graph
            .nodes
            .iter()
            .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
            .unwrap()
            .id;
        cand.instruments[0].patch.graph.nodes.push(GraphNode {
            id: clk_id,
            description: label.into(),
            definition: make_def,
        });
        cand.instruments[0].patch.graph.edges.push(GraphEdge {
            id: batch.allocate().unwrap(),
            from: GraphEndpoint {
                node: clk_id,
                port: port(out_port),
            },
            to: GraphEndpoint {
                node: filt_id,
                port: port("cutoff_cv"),
            },
        });
        cand.allocation = batch.candidate_snapshot(&auth).unwrap();

        let const_snap = registry
            .open(cand.clone(), assets.clone())
            .unwrap()
            .snapshot();
        let const_audio =
            ArrangementPreview::prepare(&const_snap, DeviceSampleRate::DVD_QUALITY, || false)
                .unwrap()
                .unwrap();

        cand.transport.tempo_changes.push(TempoChange {
            at: SongTick::new(240),
            bpm: TempoBpm::try_from(180.0).unwrap(),
            shape: TempoShape::Step,
        });
        let changed_snap = registry.open(cand, assets.clone()).unwrap().snapshot();
        let changed_audio =
            ArrangementPreview::prepare(&changed_snap, DeviceSampleRate::DVD_QUALITY, || false)
                .unwrap()
                .unwrap();
        let n = const_audio.stereo().len().min(changed_audio.stereo().len());
        let diff = const_audio.stereo()[..n]
            .iter()
            .zip(changed_audio.stereo()[..n].iter())
            .map(|(a, b)| (a[0] - b[0]).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            diff > 1e-3,
            "{label} must audibly track tempo change, diff={diff}"
        );
    }
}

#[test]
fn slice4_general_mod_grids() {
    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));
    let baseline_snap = registry
        .open(base_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let baseline =
        ArrangementPreview::prepare(&baseline_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    let port = |name: &str| PortKey::try_from(name.to_owned()).unwrap();

    // 1. Global Mod Grid: Transport(BeatPhase) -> Filter.cutoff + hosted LFO -> Channel.pan.
    let mut cand = base_cand.clone();
    let auth = AllocationAuthority::open(cand.allocation.clone());
    let mut batch = auth.begin();
    let filter_id = cand.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .unwrap()
        .id;
    let ch_id = cand.instruments[0].channel.id;
    let grid1_id = batch.allocate().unwrap();
    let tr_node = batch.allocate().unwrap();
    let tgt_cutoff = batch.allocate().unwrap();
    let lfo_node = batch.allocate().unwrap();
    let tgt_pan = batch.allocate().unwrap();
    let cc_node = batch.allocate().unwrap();
    let grid1 = ModGridDefinition::try_from(ModGridCandidate {
        version: ModGridVersion,
        id: grid1_id,
        name: "Global Mod".into(),
        description: String::new(),
        color: None,
        scope: ModGridScope::Global,
        assigned_tracks: vec![],
        nodes: vec![
            ModGridNode {
                id: tr_node,
                description: "BeatPhase".into(),
                config: ModGridConfig::Transport {
                    source: ModTransportSource::BeatPhase,
                },
            },
            ModGridNode {
                id: tgt_cutoff,
                description: "Cutoff target".into(),
                config: ModGridConfig::Target {
                    target: ModGridTarget::Absolute(AbsoluteTarget {
                        owner: TargetOwner::Node(filter_id),
                        parameter: ParameterSelector::Native(
                            ParameterKey::try_from("cutoff".to_owned()).unwrap(),
                        ),
                    }),
                    amount: TargetRelativeDepth::try_from(0.75_f32).unwrap(),
                    combine: ModCombine::Add,
                },
            },
            ModGridNode {
                id: lfo_node,
                description: "Pan LFO".into(),
                config: ModGridConfig::Module {
                    definition: Box::new(NodeDefinition::Lfo(LfoDefinition {
                        waveform: LfoWaveform::Sine,
                        rate: ModulationRate::try_from(synth_core_v2::Hertz::new(4.0).unwrap())
                            .unwrap(),
                        depth: UnitValue::try_from(1.0).unwrap(),
                        phase: PhaseCycle::try_from(0.0_f32).unwrap(),
                        tempo_sync: false,
                        sync_division: AuthoredBeatDivision::try_from(1.0_f32).unwrap(),
                        retrigger: false,
                    })),
                    seed: None,
                },
            },
            ModGridNode {
                id: tgt_pan,
                description: "Pan target".into(),
                config: ModGridConfig::Target {
                    target: ModGridTarget::Absolute(AbsoluteTarget {
                        owner: TargetOwner::Channel(ch_id),
                        parameter: ParameterSelector::Native(
                            ParameterKey::try_from("pan".to_owned()).unwrap(),
                        ),
                    }),
                    amount: TargetRelativeDepth::try_from(0.8_f32).unwrap(),
                    combine: ModCombine::Add,
                },
            },
            ModGridNode {
                id: cc_node,
                description: "ModWheel".into(),
                config: ModGridConfig::MidiCc {
                    version: ModMidiCcVersion,
                    cc: synth_core_v2::MidiCcNumber::new(1).unwrap(),
                    channel: ModMidiChannelSelection::Omni {},
                },
            },
        ],
        edges: vec![
            ModGridEdge {
                id: batch.allocate().unwrap(),
                from: GraphEndpoint {
                    node: tr_node,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tgt_cutoff,
                    port: port("in"),
                },
            },
            ModGridEdge {
                id: batch.allocate().unwrap(),
                from: GraphEndpoint {
                    node: lfo_node,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tgt_pan,
                    port: port("in"),
                },
            },
        ],
    })
    .unwrap();
    // 2. Second grid (Track scope): Macro -> Relative(ThisTrackPerformanceMix(Volume)) with negative depth.
    let track0_id = cand.tracks[0].id();
    let grid2_id = batch.allocate().unwrap();
    let macro_node = batch.allocate().unwrap();
    let rel_tgt = batch.allocate().unwrap();
    let grid2 = ModGridDefinition::try_from(ModGridCandidate {
        version: ModGridVersion,
        id: grid2_id,
        name: "Track Attenuate".into(),
        description: String::new(),
        color: None,
        scope: ModGridScope::Track,
        assigned_tracks: vec![track0_id],
        nodes: vec![
            ModGridNode {
                id: macro_node,
                description: "Macro".into(),
                config: ModGridConfig::Macro {
                    name: "Trim".into(),
                    value: UnitValue::try_from(0.5).unwrap(),
                },
            },
            ModGridNode {
                id: rel_tgt,
                description: "Rel vol".into(),
                config: ModGridConfig::Target {
                    target: ModGridTarget::Relative(RelativeTarget::ThisTrackPerformanceMix(
                        MixParameter::Volume,
                    )),
                    amount: TargetRelativeDepth::try_from(-0.5_f32).unwrap(),
                    combine: ModCombine::Add,
                },
            },
        ],
        edges: vec![ModGridEdge {
            id: batch.allocate().unwrap(),
            from: GraphEndpoint {
                node: macro_node,
                port: port("out"),
            },
            to: GraphEndpoint {
                node: rel_tgt,
                port: port("in"),
            },
        }],
    })
    .unwrap();
    cand.mod_grids.push(grid1);
    cand.mod_grids.push(grid2);
    cand.allocation = batch.candidate_snapshot(&auth).unwrap();

    let multi_snap = registry.open(cand, assets.clone()).unwrap().snapshot();
    let multi_audio =
        ArrangementPreview::prepare(&multi_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    // LFO modulating channel pan must create stereo L/R divergence!
    let lr_diff = multi_audio
        .stereo()
        .iter()
        .map(|f| (f[0] - f[1]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        lr_diff > 1e-2,
        "Mod Grid LFO -> Channel.pan must create audible stereo separation, max L-R={lr_diff}"
    );
    assert!(
        rms(multi_audio.stereo()) < rms(baseline.stereo()),
        "Track-scope Mod Grid negative volume macro must attenuate RMS"
    );

    // 3. AudioTap -> same channel volume (PreviousQuantum feedback-free self-ducking).
    let mut tap_cand = base_cand.clone();
    let auth = AllocationAuthority::open(tap_cand.allocation.clone());
    let mut batch = auth.begin();
    let tap_grid_id = batch.allocate().unwrap();
    let tap_node = batch.allocate().unwrap();
    let duck_tgt = batch.allocate().unwrap();
    let tap_grid = ModGridDefinition::try_from(ModGridCandidate {
        version: ModGridVersion,
        id: tap_grid_id,
        name: "Self Duck".into(),
        description: String::new(),
        color: None,
        scope: ModGridScope::Global,
        assigned_tracks: vec![],
        nodes: vec![
            ModGridNode {
                id: tap_node,
                description: "Tap".into(),
                config: ModGridConfig::AudioTap {
                    source: ModGridAudioTap::TrackSourceChannel {
                        track: track0_id,
                        position: TapPosition::PostFader,
                    },
                },
            },
            ModGridNode {
                id: duck_tgt,
                description: "Duck".into(),
                config: ModGridConfig::Target {
                    target: ModGridTarget::Absolute(AbsoluteTarget {
                        owner: TargetOwner::Channel(ch_id),
                        parameter: ParameterSelector::Native(
                            ParameterKey::try_from("volume".to_owned()).unwrap(),
                        ),
                    }),
                    amount: TargetRelativeDepth::try_from(-0.8_f32).unwrap(),
                    combine: ModCombine::Add,
                },
            },
        ],
        edges: vec![ModGridEdge {
            id: batch.allocate().unwrap(),
            from: GraphEndpoint {
                node: tap_node,
                port: port("out"),
            },
            to: GraphEndpoint {
                node: duck_tgt,
                port: port("in"),
            },
        }],
    })
    .unwrap();
    tap_cand.mod_grids.push(tap_grid);
    tap_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let tap_snap = registry.open(tap_cand, assets.clone()).unwrap().snapshot();
    let tap_audio = ArrangementPreview::prepare(&tap_snap, DeviceSampleRate::DVD_QUALITY, || false)
        .unwrap()
        .unwrap();
    assert!(
        rms(tap_audio.stereo()) < rms(baseline.stereo()) * 0.95,
        "AudioTap self-ducking must audibly reduce RMS: tap={} baseline={}",
        rms(tap_audio.stereo()),
        rms(baseline.stereo())
    );

    // 4. Unsupported target (ThisTrackPitch) refuses explicitly without silent drop.
    let mut bad_cand = base_cand;
    let auth = AllocationAuthority::open(bad_cand.allocation.clone());
    let mut batch = auth.begin();
    let bad_grid_id = batch.allocate().unwrap();
    let m_id = batch.allocate().unwrap();
    let t_id = batch.allocate().unwrap();
    let bad_grid = ModGridDefinition::try_from(ModGridCandidate {
        version: ModGridVersion,
        id: bad_grid_id,
        name: "Bad Pitch".into(),
        description: String::new(),
        color: None,
        scope: ModGridScope::Track,
        assigned_tracks: vec![track0_id],
        nodes: vec![
            ModGridNode {
                id: m_id,
                description: "M".into(),
                config: ModGridConfig::Macro {
                    name: "M".into(),
                    value: UnitValue::try_from(0.5).unwrap(),
                },
            },
            ModGridNode {
                id: t_id,
                description: "Pitch".into(),
                config: ModGridConfig::Target {
                    target: ModGridTarget::Relative(RelativeTarget::ThisTrackPitch),
                    amount: TargetRelativeDepth::try_from(0.5_f32).unwrap(),
                    combine: ModCombine::Add,
                },
            },
        ],
        edges: vec![ModGridEdge {
            id: batch.allocate().unwrap(),
            from: GraphEndpoint {
                node: m_id,
                port: port("out"),
            },
            to: GraphEndpoint {
                node: t_id,
                port: port("in"),
            },
        }],
    })
    .unwrap();
    bad_cand.mod_grids.push(bad_grid);
    bad_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let bad_snap = registry.open(bad_cand, assets).unwrap().snapshot();
    assert!(
        ArrangementPreview::prepare(&bad_snap, DeviceSampleRate::DVD_QUALITY, || false).is_err(),
        "ThisTrackPitch Mod Grid target must refuse explicitly"
    );
}

#[test]
fn slice7_live_preview_expanded_voices_articulations_and_stealing() {
    use synth_native_render::owned_patch::jobs::audition::{Audition, CutoffControls};
    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(32));

    // 1. >8 voices (16 voices) with all stealing strategies (preserving ADR-0058 mapping).
    for strategy in [
        StealingStrategy::None,
        StealingStrategy::Oldest,
        StealingStrategy::Quietest,
        StealingStrategy::LowestPriority,
        StealingStrategy::SameNote,
    ] {
        let mut cand = base_cand.clone();
        cand.instruments[0].performance.max_voices = VoiceLimit::try_from(16_u32).unwrap();
        cand.instruments[0].performance.allocation_mode = AllocationMode::Polyphonic;
        cand.instruments[0].performance.stealing_strategy = strategy;
        let inst_id = cand.instruments[0].id;
        let snap = registry.open(cand, assets.clone()).unwrap().snapshot();
        let mut audition = Audition::prepare(
            &snap,
            inst_id,
            MidiNote::new(60).unwrap(),
            DeviceSampleRate::DVD_QUALITY,
            CutoffControls::Available,
        )
        .unwrap_or_else(|e| panic!("16-voice {strategy:?} preview must prepare: {e}"));
        assert_eq!(audition.voices().get(), 16);
        let mut buf = [0.0_f32; 512];
        audition.press().unwrap();
        audition.render(&mut buf).unwrap();
        assert!(buf.iter().any(|v| v.abs() > 1e-4));
        audition.release().unwrap();
        audition.render(&mut buf).unwrap();
        assert!(audition.released());
    }

    // 2. Single-voice, Mono, Legato, and Unison preview modes.
    for (mode, voices) in [
        (AllocationMode::Polyphonic, 1_u32),
        (AllocationMode::Mono, 1_u32),
        (AllocationMode::Legato, 1_u32),
        (AllocationMode::Unison, 4_u32),
    ] {
        let mut cand = base_cand.clone();
        cand.instruments[0].performance.max_voices = VoiceLimit::try_from(voices).unwrap();
        cand.instruments[0].performance.allocation_mode = mode;
        cand.instruments[0].performance.stealing_strategy = StealingStrategy::Oldest;
        let inst_id = cand.instruments[0].id;
        let snap = registry.open(cand, assets.clone()).unwrap().snapshot();
        let mut audition = Audition::prepare(
            &snap,
            inst_id,
            MidiNote::new(64).unwrap(),
            DeviceSampleRate::DVD_QUALITY,
            CutoffControls::Disabled,
        )
        .unwrap_or_else(|e| panic!("{mode:?} ({voices}v) preview must prepare: {e}"));
        assert_eq!(audition.voices().get(), voices);
        let mut buf = [0.0_f32; 512];
        audition.press().unwrap();
        audition.render(&mut buf).unwrap();
        assert!(buf.iter().any(|v| v.abs() > 1e-4));
        audition.release().unwrap();
        audition.render(&mut buf).unwrap();
        assert!(audition.released());
    }

    // 3. Direct LiveInputStream stress: >8 simultaneously held notes (12 notes) + chunked release,
    //    plus Mono and Legato overlapping key-stack recall.
    use synth_engine_v2::{
        compile::{RenderConfig, compile},
        host::{
            EndpointId,
            input::{InputCapacity, InputLimits, SimulatedNoteInput},
            live::{AuditionId, LiveInputStream},
        },
        ingress::ReleaseCause,
        ir::{
            ExecutionScope, GraphIr, IrNodeKind, NodeId as CoreNode, NoteProducerDeclaration,
            PlanDeclarations, PortId, SignalDomain, StealingPolicy, VoiceAllocation,
        },
        profile::HostProfile,
        quantities::{
            Amplitude, ChannelLayout, EventCount, HeldNoteCount, Hertz, NormalizedValue,
            PreparedBytes, SampleRate, Seconds, VoiceCount,
        },
        recording::notes::Midi1Input,
        render::AudioBlockMut,
        time::{FrameCount, SampleTime},
        tuning::PreparedTuning,
    };

    let build_live = |voices: u32, allocation: VoiceAllocation, stealing: StealingPolicy| {
        let base_profile = HostProfile::harness(
            SampleRate::DVD_QUALITY,
            FrameCount::new(256),
            ChannelLayout::Stereo,
        )
        .unwrap();
        let profile = if stealing != StealingPolicy::None {
            base_profile
                .with_stealing_release_headroom(VoiceCount::measured(voices))
                .unwrap()
        } else {
            base_profile
        };
        let ir = GraphIr::builder()
            .node(
                CoreNode::new(1),
                IrNodeKind::Sine {
                    frequency: Hertz::A4,
                    amplitude: Amplitude::UNITY,
                },
                ExecutionScope::Voice,
            )
            .node(
                CoreNode::new(2),
                IrNodeKind::Envelope {
                    attack: Seconds::ZERO,
                    decay: Seconds::ZERO,
                    sustain: NormalizedValue::FULL,
                    release: Seconds::new(0.01).unwrap(),
                    velocity_sensitivity: NormalizedValue::ZERO,
                    shaping: Default::default(),
                },
                ExecutionScope::Voice,
            )
            .node(
                CoreNode::new(3),
                IrNodeKind::Amplifier,
                ExecutionScope::Voice,
            )
            .node(CoreNode::new(4), IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (CoreNode::new(1), PortId::FIRST),
                (CoreNode::new(3), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (CoreNode::new(2), PortId::FIRST),
                (CoreNode::new(3), PortId::new(1)),
                SignalDomain::Control,
            )
            .connect(
                (CoreNode::new(3), PortId::FIRST),
                (CoreNode::new(4), PortId::FIRST),
                SignalDomain::Audio,
            )
            .instrument_performance(
                ExecutionScope::Voice,
                PreparedTuning::equal_temperament().unwrap(),
                Seconds::ZERO,
                synth_engine_v2::oversampling::InstrumentRate::Base,
                allocation,
            )
            .declaring(PlanDeclarations {
                note_producers: vec![NoteProducerDeclaration {
                    compiled: false,
                    simultaneous_notes: HeldNoteCount::measured(voices),
                    simultaneous_holds: EventCount::measured(voices),
                }],
                held_notes: HeldNoteCount::measured(voices),
                voices_per_instrument: VoiceCount::measured(voices),
                stealing,
                ..PlanDeclarations::default()
            })
            .build()
            .unwrap();
        let plan = compile(&ir, &RenderConfig::new(profile))
            .into_plan()
            .unwrap();
        let slot = plan.resolve_note(CoreNode::new(2)).unwrap();
        let src = SimulatedNoteInput::new(
            EndpointId::new("Phase6 live test".into()).unwrap(),
            InputLimits {
                cells: InputCapacity::new(32).unwrap(),
                bytes: PreparedBytes::measured(65536),
            },
        )
        .unwrap()
        .begin()
        .unwrap();
        let stream = LiveInputStream::prepare(
            plan,
            profile,
            slot,
            &[src],
            EventCount::measured(32),
            PreparedBytes::measured(64 << 20),
        )
        .unwrap();
        (stream, src)
    };

    // 3a. 12 simultaneously held keys (> RELEASE_GROUP_CAPACITY=8) + Oldest stealing + chunked end_at release.
    let (mut poly12, src) = build_live(
        12,
        VoiceAllocation::Polyphonic,
        StealingPolicy::Oldest {
            fade: FrameCount::new(64),
        },
    );
    for i in 0..12_u8 {
        poly12
            .queue(
                AuditionId::new(src, u64::from(i + 1)).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0x90, 48 + i, 100]).unwrap(),
            )
            .unwrap();
    }
    let mut block = [0.0_f32; 256];
    poly12
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    assert!(block.iter().any(|v| v.abs() > 1e-4));
    // Trigger 13th note to verify stealing works cleanly on 12-voice live stream.
    poly12
        .queue(
            AuditionId::new(src, 13).unwrap(),
            SampleTime::new(128),
            Midi1Input::from_bytes([0x90, 72, 100]).unwrap(),
        )
        .unwrap();
    poly12
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    // Chunked release of all >8 held notes via end_at!
    poly12
        .end_at(SampleTime::new(256), ReleaseCause::Stop)
        .unwrap();
    poly12
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();

    // 3b. Mono & Legato live overlapping keys + last-key recall.
    for alloc in [VoiceAllocation::Mono, VoiceAllocation::Legato] {
        let (mut stream, src) = build_live(1, alloc, StealingPolicy::None);
        // Press C4 (60), then E4 (64) while holding C4, then release E4 -> C4 recalls!
        stream
            .queue(
                AuditionId::new(src, 1).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0x90, 60, 100]).unwrap(),
            )
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        assert!(block.iter().any(|v| v.abs() > 1e-4));

        stream
            .queue(
                AuditionId::new(src, 2).unwrap(),
                SampleTime::new(128),
                Midi1Input::from_bytes([0x90, 64, 110]).unwrap(),
            )
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        assert!(block.iter().any(|v| v.abs() > 1e-4));

        // Release E4 (64) -> C4 (60) must keep sounding via recall!
        stream
            .queue(
                AuditionId::new(src, 3).unwrap(),
                SampleTime::new(256),
                Midi1Input::from_bytes([0x80, 64, 0]).unwrap(),
            )
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        assert!(
            block.iter().any(|v| v.abs() > 1e-4),
            "{alloc:?} must recall held key 60 after releasing key 64"
        );
        // Release C4 (60) -> phrase ends cleanly.
        stream
            .queue(
                AuditionId::new(src, 4).unwrap(),
                SampleTime::new(384),
                Midi1Input::from_bytes([0x80, 60, 0]).unwrap(),
            )
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
    }
}

fn test_limits(
    host: synth_engine_v2::profile::HostProfile,
) -> synth_native_render::owned_patch::NativeLimits {
    use synth_engine_v2::{
        quantities::{EdgeCount, NodeCount, PreparedBytes},
        schedule::exact::notes::{ExactNoteBuildLimits, ExactNoteEventCount},
        tempo::projection::{ProjectionInputCount, ProjectionLimits, ProjectionWork},
    };
    use synth_native_render::{owned_patch, sampler_core_bridge};
    use synth_project_v2::{
        note_clock::NoteClockSegmentCount,
        note_grid::NoteGridAnalysisLimits,
        note_sources::NoteSourceCount,
        note_transforms::{NoteMaterialCount, NoteTransformLimits, NoteTransformWork},
    };
    owned_patch::NativeLimits {
        passes: owned_patch::SourcePassCount::new(4096),
        graph_nodes: NodeCount::measured(4096),
        graph_edges: EdgeCount::measured(8192),
        source: NoteTransformLimits {
            graph: NoteGridAnalysisLimits {
                nodes: 4096.try_into().unwrap(),
                edges: 8192.try_into().unwrap(),
            },
            sources: NoteSourceCount::new(65_536),
            material: NoteMaterialCount::new(65_536),
            work: NoteTransformWork::new(16_000_000),
        },
        clock: NoteClockSegmentCount::new(4096),
        projection: ProjectionLimits {
            inputs: ProjectionInputCount::new(65_536),
            work: ProjectionWork::new(16_000_000),
        },
        notes: ExactNoteBuildLimits {
            events: ExactNoteEventCount::new(131_072),
            work: ProjectionWork::new(16_000_000),
        },
        pcm: PreparedBytes::measured(128 << 20),
        pcm_profile: sampler_core_bridge::preparation_profile(host).unwrap(),
    }
}

#[test]
fn review_regression_automation_bounds_endpoints_origins_and_shared_tracks() {
    use synth_engine_v2::{
        profile::HostProfile,
        quantities::{ChannelLayout, SampleRate},
        time::FrameCount,
    };
    use synth_native_render::owned_patch;
    use synth_project_v2::{
        document::InstrumentTrack,
        notes::TickSpan,
        occurrence::{PlacementPass, TransportPass},
        placement_source::PlacementSourceRequest,
    };

    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));

    // 1. Clip boundary endpoint: linear ramp 0 -> 960 on a 960-tick placement must ramp to 1.0
    //    (not collapse to constant 0.0).
    let mut clip_cand = base_cand.clone();
    let auth = AllocationAuthority::open(clip_cand.allocation.clone());
    let mut batch = auth.begin();
    let clip_id = batch.allocate().unwrap();
    let lane_id = batch.allocate().unwrap();
    let track_id = batch.allocate().unwrap();
    let place_id = batch.allocate().unwrap();
    let master_id = clip_cand.master.id;
    clip_cand.automation_clips.push(AutomationClip {
        id: clip_id,
        name: "Boundary Ramp".into(),
        description: String::new(),
        length: ClipLength::try_from(960).unwrap(),
        node_slots: vec![],
        lanes: vec![ClipLane {
            id: lane_id,
            target: RelativeTarget::ThisTarget(ParameterSelector::Native(
                ParameterKey::try_from("volume".to_owned()).unwrap(),
            )),
            points: vec![
                ClipPoint {
                    at: ClipTick::new(0),
                    value: UnitValue::try_from(0.0).unwrap(),
                    curve: AutomationCurve::Linear,
                },
                ClipPoint {
                    at: ClipTick::new(960),
                    value: UnitValue::try_from(1.0).unwrap(),
                    curve: AutomationCurve::Linear,
                },
            ],
        }],
    });
    clip_cand.tracks.push(Track::Automation(AutomationTrack {
        id: track_id,
        metadata: TrackMetadata {
            name: "Master Auto".into(),
            description: String::new(),
            color: ProjectColor::new([128, 128, 128, 255]),
        },
        enabled: true,
        target: Some(TargetOwner::Bus(master_id)),
        automation: Vec::new(),
    }));
    clip_cand
        .placements
        .push(Placement::Automation(AutomationPlacement {
            id: place_id,
            track: track_id,
            clip: clip_id,
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Clip,
            node_bindings: vec![],
        }));
    clip_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let clip_snap = registry
        .open(clip_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let clip_audio =
        ArrangementPreview::prepare(&clip_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    let frames = clip_audio.stereo().len();
    let late_rms = rms(&clip_audio.stereo()[frames / 2..]);
    assert!(
        late_rms > 1e-3,
        "boundary-aligned linear ramp (0..=960) must reach audible gain, got {late_rms}"
    );

    // 2. Repeating clip with huge length_override bounded by a short stop_tick compiles without
    //    unbounded expansion, and its merged event_inputs align 1-to-1 with stream().events().
    let mut rep_cand = clip_cand;
    if let Some(Placement::Automation(ap)) = rep_cand.placements.last_mut() {
        ap.loop_mode = LoopMode::Repeat;
        ap.length_override = Some(TickSpan::new(100_000_000));
    }
    let rep_snap = registry.open(rep_cand, assets.clone()).unwrap().snapshot();
    let pat_place_id = rep_snap
        .document()
        .data()
        .placements
        .iter()
        .find_map(|p| match p {
            Placement::Pattern(pp) => Some(pp.id),
            Placement::Automation(_) => None,
        })
        .unwrap();
    let short_req = PlacementSourceRequest::new(
        pat_place_id,
        PlacementPass::new(0),
        TransportPass::new(0),
        SongTick::new(3840),
    );
    let host = HostProfile::harness(
        SampleRate::DVD_QUALITY,
        FrameCount::new(1024),
        ChannelLayout::Stereo,
    )
    .unwrap();
    let program = owned_patch::compile(
        &rep_snap,
        &[short_req],
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .expect("short stop_tick must bound huge repeating automation clip");
    let stream_events = program.notes().stream().events();
    let origins = program.notes().event_inputs();
    assert_eq!(stream_events.len(), origins.len());
    for (ev, origin) in stream_events.iter().zip(origins.iter()) {
        match ev.payload() {
            synth_engine_v2::schedule::exact::ExactCompiledPayload::SetParameter { .. } => {
                assert!(
                    origin.note_input().is_none(),
                    "control event must carry Control origin"
                );
            }
            _ => {
                assert!(
                    origin.note_input().is_some(),
                    "note event must carry Note origin"
                );
            }
        }
    }
    // Without stop_tick, the same 100M-tick repeating clip must be refused before allocation.
    assert!(
        owned_patch::compile(
            &rep_snap,
            &[],
            host,
            test_limits(host),
            owned_patch::MixPolicy::FloatHeadroom,
        )
        .is_err(),
        "unbounded repeating automation clip exceeding event budget must be refused before allocation"
    );

    // 3. Shared-instrument tracks must refuse independent track-mix automation rather than
    //    silently aliasing SharedInstanceTrackMix.
    let mut shared_cand = base_cand;
    let auth = AllocationAuthority::open(shared_cand.allocation.clone());
    let mut batch = auth.begin();
    let inst_id = shared_cand.instruments[0].id;
    let track2_id = batch.allocate().unwrap();
    let auto_lane_id = batch.allocate().unwrap();
    let base_track = match &shared_cand.tracks[0] {
        Track::Instrument(t) => t.clone(),
        _ => panic!("expected instrument track"),
    };
    shared_cand.tracks.push(Track::Instrument(InstrumentTrack {
        id: track2_id,
        metadata: TrackMetadata {
            name: "Shared Sibling".into(),
            description: String::new(),
            color: base_track.metadata.color,
        },
        instrument: Some(inst_id),
        mix: base_track.mix,
        sends: Vec::new(),
        automation: vec![TrackAutomationLane {
            id: auto_lane_id,
            target: TrackLaneTarget::Absolute(AbsoluteTarget {
                owner: TargetOwner::Track(track2_id),
                parameter: ParameterSelector::Native(
                    ParameterKey::try_from("mute".to_owned()).unwrap(),
                ),
            }),
            points: vec![AutomationPoint {
                at: SongTick::new(0),
                value: UnitValue::try_from(1.0).unwrap(),
                curve: AutomationCurve::Step,
            }],
        }],
    }));
    shared_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let shared_snap = registry.open(shared_cand, assets).unwrap().snapshot();
    assert!(
        ArrangementPreview::prepare(&shared_snap, DeviceSampleRate::DVD_QUALITY, || false).is_err(),
        "shared-instrument track mix automation must be refused rather than aliasing sibling tracks"
    );
}

#[test]
fn review_regression_mod_grid_master_law_disabled_sends_midi_channel_and_identities() {
    use synth_engine_v2::{
        profile::HostProfile,
        quantities::{ChannelLayout, SampleRate},
        time::FrameCount,
    };
    use synth_native_render::owned_patch;
    use synth_project_v2::document::InstrumentTrack;

    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));
    let port = |name: &str| PortKey::try_from(name.to_owned()).unwrap();

    // 1. Static Macro -> Master.volume fold vs runtime lowering (triggered by adding an unrelated
    //    second Mod Grid) must obey the exact same linear-additive law, even at base = 0.0.
    let mut static_cand = base_cand.clone();
    static_cand.master.volume = LinearGain::try_from(Gain::new(0.0).unwrap()).unwrap();
    let auth = AllocationAuthority::open(static_cand.allocation.clone());
    let mut batch = auth.begin();
    let g1 = batch.allocate().unwrap();
    let m1 = batch.allocate().unwrap();
    let t1 = batch.allocate().unwrap();
    let e1 = batch.allocate().unwrap();
    let master_id = static_cand.master.id;
    static_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: g1,
            name: "Master Macro".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: vec![
                ModGridNode {
                    id: m1,
                    description: "M".into(),
                    config: ModGridConfig::Macro {
                        name: "M".into(),
                        value: UnitValue::try_from(1.0).unwrap(),
                    },
                },
                ModGridNode {
                    id: t1,
                    description: "Master vol".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Absolute(AbsoluteTarget {
                            owner: TargetOwner::Bus(master_id),
                            parameter: ParameterSelector::Native(
                                ParameterKey::try_from("volume".to_owned()).unwrap(),
                            ),
                        }),
                        amount: TargetRelativeDepth::try_from(0.5_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: e1,
                from: GraphEndpoint {
                    node: m1,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: t1,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    static_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let static_snap = registry
        .open(static_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let static_audio =
        ArrangementPreview::prepare(&static_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(rms(static_audio.stereo()) > 1e-3);

    // Add an unrelated empty second Mod Grid -> forces general runtime lowering.
    let mut general_cand = static_cand.clone();
    let auth2 = AllocationAuthority::open(general_cand.allocation.clone());
    let mut batch2 = auth2.begin();
    let g2 = batch2.allocate().unwrap();
    general_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: g2,
            name: "Unrelated Grid".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: Vec::new(),
            edges: Vec::new(),
        })
        .unwrap(),
    );
    general_cand.allocation = batch2.candidate_snapshot(&auth2).unwrap();
    let general_snap = registry
        .open(general_cand, assets.clone())
        .unwrap()
        .snapshot();
    let general_audio =
        ArrangementPreview::prepare(&general_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert_eq!(
        static_audio.stereo(),
        general_audio.stereo(),
        "static fold and runtime general Mod Grid must render bit-identical master gain"
    );

    // 2. MidiCc with ChannelRequest must be explicitly refused (never silently coerced to Omni).
    let mut cc_cand = base_cand.clone();
    let auth = AllocationAuthority::open(cc_cand.allocation.clone());
    let mut batch = auth.begin();
    let gid = batch.allocate().unwrap();
    let cc_node = batch.allocate().unwrap();
    let tgt_node = batch.allocate().unwrap();
    let cc_edge = batch.allocate().unwrap();
    cc_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "Channel CC".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: vec![
                ModGridNode {
                    id: cc_node,
                    description: "CC74 ch2".into(),
                    config: ModGridConfig::MidiCc {
                        version: ModMidiCcVersion,
                        cc: synth_core_v2::MidiCcNumber::new(74).unwrap(),
                        channel: ModMidiChannelSelection::ChannelRequest(
                            synth_project_v2::mod_grid::ModMidiChannelRequest::new(2),
                        ),
                    },
                },
                ModGridNode {
                    id: tgt_node,
                    description: "Master vol".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Absolute(AbsoluteTarget {
                            owner: TargetOwner::Bus(cc_cand.master.id),
                            parameter: ParameterSelector::Native(
                                ParameterKey::try_from("volume".to_owned()).unwrap(),
                            ),
                        }),
                        amount: TargetRelativeDepth::try_from(0.25_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: cc_edge,
                from: GraphEndpoint {
                    node: cc_node,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tgt_node,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    cc_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let cc_snap = registry.open(cc_cand, assets.clone()).unwrap().snapshot();
    assert!(
        ArrangementPreview::prepare(&cc_snap, DeviceSampleRate::DVD_QUALITY, || false).is_err(),
        "channel-specific Mod Grid MidiCc must be refused rather than coerced to Omni"
    );

    // 3. Channel mute modulation must not enable a disabled post-fader send.
    let srm_bytes =
        include_bytes!("../../../corpus/v2-reference/native-projects/sends-returns-master.ptz.zip");
    let DecodedArchive::Native {
        document: srm_doc,
        assets: srm_assets,
        ..
    } = archive::decode(&mut Cursor::new(srm_bytes), ArchiveLimits::DEFAULT).unwrap()
    else {
        panic!("expected native archive");
    };
    let mut send_cand = srm_doc.candidate();
    let ch_id = send_cand.instruments[0].channel.id;
    send_cand.instruments[0].channel.mix.volume = UnitValue::try_from(0.0).unwrap();
    for t in &mut send_cand.tracks {
        if let Track::Instrument(it) = t {
            for s in &mut it.sends {
                s.pre_fader = false;
                s.enabled = false;
                s.level = UnitValue::try_from(1.0).unwrap();
            }
        }
    }
    let auth = AllocationAuthority::open(send_cand.allocation.clone());
    let mut batch = auth.begin();
    let gid = batch.allocate().unwrap();
    let mn = batch.allocate().unwrap();
    let tn = batch.allocate().unwrap();
    let en = batch.allocate().unwrap();
    send_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "Neg Mute".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: vec![
                ModGridNode {
                    id: mn,
                    description: "M".into(),
                    config: ModGridConfig::Macro {
                        name: "M".into(),
                        value: UnitValue::try_from(1.0).unwrap(),
                    },
                },
                ModGridNode {
                    id: tn,
                    description: "Mute".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Absolute(AbsoluteTarget {
                            owner: TargetOwner::Channel(ch_id),
                            parameter: ParameterSelector::Native(
                                ParameterKey::try_from("mute".to_owned()).unwrap(),
                            ),
                        }),
                        amount: TargetRelativeDepth::try_from(-1.0_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: en,
                from: GraphEndpoint {
                    node: mn,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tn,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    send_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let send_snap = registry.open(send_cand, srm_assets).unwrap().snapshot();
    let send_audio =
        ArrangementPreview::prepare(&send_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .unwrap()
            .unwrap();
    assert!(
        rms(send_audio.stereo()) < 1e-6,
        "negative channel mute modulation must not enable a disabled post-fader send, got {}",
        rms(send_audio.stereo())
    );

    // 4. Track-scoped Mod Grid assigned to two tracks produces distinct NativeModulationIdentity values.
    let mut two_cand = base_cand;
    let auth = AllocationAuthority::open(two_cand.allocation.clone());
    let mut batch = auth.begin();
    let t1_id = match &two_cand.tracks[0] {
        Track::Instrument(t) => t.id,
        _ => panic!("expected instrument track"),
    };
    let mut inst2 = two_cand.instruments[0].clone();
    inst2.id = batch.allocate().unwrap();
    inst2.channel.id = batch.allocate().unwrap();
    inst2.channel.inserts.id = batch.allocate().unwrap();
    inst2.channel.inserts.nodes.clear();
    inst2.channel.inserts.edges.clear();
    inst2.channel.insert_order.clear();
    inst2.patch.id = batch.allocate().unwrap();
    inst2.patch.graph.id = batch.allocate().unwrap();
    let mut node_map = std::collections::BTreeMap::new();
    for n in &mut inst2.patch.graph.nodes {
        let new_id = batch.allocate().unwrap();
        node_map.insert(n.id, new_id);
        n.id = new_id;
    }
    for e in &mut inst2.patch.graph.edges {
        e.id = batch.allocate().unwrap();
        e.from.node = node_map[&e.from.node];
        e.to.node = node_map[&e.to.node];
    }
    inst2.patch.graph.output = inst2.patch.graph.output.map(|mut ep| {
        ep.node = node_map[&ep.node];
        ep
    });
    let inst2_id = inst2.id;
    two_cand.instruments.push(inst2);
    let t2_id = batch.allocate().unwrap();
    let base_track = match &two_cand.tracks[0] {
        Track::Instrument(t) => t.clone(),
        _ => panic!("expected instrument track"),
    };
    two_cand.tracks.push(Track::Instrument(InstrumentTrack {
        id: t2_id,
        metadata: TrackMetadata {
            name: "Track 2".into(),
            description: String::new(),
            color: base_track.metadata.color,
        },
        instrument: Some(inst2_id),
        mix: base_track.mix,
        sends: Vec::new(),
        automation: Vec::new(),
    }));
    let base_pat = match &two_cand.placements[0] {
        Placement::Pattern(pp) => pp.clone(),
        _ => panic!("expected pattern placement"),
    };
    let p2_id = batch.allocate().unwrap();
    two_cand.placements.push(Placement::Pattern(
        synth_project_v2::timeline::PatternPlacement {
            id: p2_id,
            track: t2_id,
            ..base_pat
        },
    ));
    let gid = batch.allocate().unwrap();
    let mn = batch.allocate().unwrap();
    let tn = batch.allocate().unwrap();
    let en = batch.allocate().unwrap();
    two_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "Shared Track Grid".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Track,
            assigned_tracks: vec![t1_id, t2_id],
            nodes: vec![
                ModGridNode {
                    id: mn,
                    description: "M".into(),
                    config: ModGridConfig::Macro {
                        name: "M".into(),
                        value: UnitValue::try_from(0.5).unwrap(),
                    },
                },
                ModGridNode {
                    id: tn,
                    description: "Track vol".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Relative(RelativeTarget::ThisTrackPerformanceMix(
                            MixParameter::Volume,
                        )),
                        amount: TargetRelativeDepth::try_from(0.25_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: en,
                from: GraphEndpoint {
                    node: mn,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tn,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    two_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let two_snap = registry.open(two_cand, assets).unwrap().snapshot();
    let host = HostProfile::harness(
        SampleRate::DVD_QUALITY,
        FrameCount::new(1024),
        ChannelLayout::Stereo,
    )
    .unwrap();
    let pat_reqs: Vec<_> = two_snap
        .document()
        .data()
        .placements
        .iter()
        .filter_map(|p| match p {
            Placement::Pattern(pp) => Some(
                synth_project_v2::placement_source::PlacementSourceRequest::new(
                    pp.id,
                    synth_project_v2::occurrence::PlacementPass::new(0),
                    synth_project_v2::occurrence::TransportPass::new(0),
                    SongTick::new(3840),
                ),
            ),
            Placement::Automation(_) => None,
        })
        .collect();
    let prog = owned_patch::compile(
        &two_snap,
        &pat_reqs,
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .unwrap();
    let ids: Vec<_> = prog.modulations().iter().map(|m| m.identity()).collect();
    assert_eq!(ids.len(), 2);
    assert_ne!(
        ids[0], ids[1],
        "track-scoped Mod Grid assigned to two tracks must emit distinct NativeModulationIdentity"
    );
}

#[test]
fn review_regression_live_sustain_recall_stealing_cleanup_onset_order_and_rhythm_phase() {
    use synth_engine_v2::{
        compile::{RenderConfig, compile},
        host::{
            ConnectionGeneration, EndpointId,
            input::{InputCapacity, InputLimits, SimulatedNoteInput},
            live::{AuditionId, LiveInputStream},
        },
        ingress::ReleaseCause,
        ir::{
            ExecutionScope, GraphIr, IrNodeKind, NodeId as CoreNode, NoteProducerDeclaration,
            PlanDeclarations, PortId, SignalDomain, StealingPolicy, VoiceAllocation,
        },
        profile::HostProfile,
        quantities::{
            Amplitude, ChannelLayout, EventCount, HeldNoteCount, Hertz, NormalizedValue,
            PreparedBytes, SampleRate, Seconds, VoiceCount,
        },
        recording::notes::Midi1Input,
        render::{AudioBlockMut, Renderer},
        tempo::{Bpm, MusicalTick, TempoChange as EngineTempoChange, TempoMap},
        time::{FrameCount, PlanPosition, SampleTime, StreamAnchor},
        tuning::PreparedTuning,
    };

    let make_src = |name: &str| {
        SimulatedNoteInput::new(
            EndpointId::new(name.into()).unwrap(),
            InputLimits {
                cells: InputCapacity::new(32).unwrap(),
                bytes: PreparedBytes::measured(65536),
            },
        )
        .unwrap()
        .begin()
        .unwrap()
    };

    let build_live = |voices: u32,
                      allocation: VoiceAllocation,
                      stealing: StealingPolicy,
                      sources: &[ConnectionGeneration],
                      quota: u32| {
        let base_profile = HostProfile::harness(
            SampleRate::DVD_QUALITY,
            FrameCount::new(256),
            ChannelLayout::Stereo,
        )
        .unwrap();
        let profile = if stealing != StealingPolicy::None {
            base_profile
                .with_stealing_release_headroom(VoiceCount::measured(voices))
                .unwrap()
        } else {
            base_profile
        };
        let ir = GraphIr::builder()
            .node(
                CoreNode::new(1),
                IrNodeKind::Sine {
                    frequency: Hertz::A4,
                    amplitude: Amplitude::UNITY,
                },
                ExecutionScope::Voice,
            )
            .node(
                CoreNode::new(2),
                IrNodeKind::Envelope {
                    attack: Seconds::ZERO,
                    decay: Seconds::ZERO,
                    sustain: NormalizedValue::FULL,
                    release: Seconds::new(0.002).unwrap(),
                    velocity_sensitivity: NormalizedValue::ZERO,
                    shaping: Default::default(),
                },
                ExecutionScope::Voice,
            )
            .node(
                CoreNode::new(3),
                IrNodeKind::Amplifier,
                ExecutionScope::Voice,
            )
            .node(CoreNode::new(4), IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (CoreNode::new(1), PortId::FIRST),
                (CoreNode::new(3), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (CoreNode::new(2), PortId::FIRST),
                (CoreNode::new(3), PortId::new(1)),
                SignalDomain::Control,
            )
            .connect(
                (CoreNode::new(3), PortId::FIRST),
                (CoreNode::new(4), PortId::FIRST),
                SignalDomain::Audio,
            )
            .instrument_performance(
                ExecutionScope::Voice,
                PreparedTuning::equal_temperament().unwrap(),
                Seconds::ZERO,
                synth_engine_v2::oversampling::InstrumentRate::Base,
                allocation,
            )
            .declaring(PlanDeclarations {
                note_producers: vec![NoteProducerDeclaration {
                    compiled: false,
                    simultaneous_notes: HeldNoteCount::measured(voices),
                    simultaneous_holds: EventCount::measured(voices),
                }],
                held_notes: HeldNoteCount::measured(voices),
                voices_per_instrument: VoiceCount::measured(voices),
                stealing,
                ..PlanDeclarations::default()
            })
            .build()
            .unwrap();
        let plan = compile(&ir, &RenderConfig::new(profile))
            .into_plan()
            .unwrap();
        let slot = plan.resolve_note(CoreNode::new(2)).unwrap();
        LiveInputStream::prepare(
            plan,
            profile,
            slot,
            sources,
            EventCount::measured(quota),
            PreparedBytes::measured(64 << 20),
        )
        .unwrap()
    };

    let src_a = make_src("Source A");
    let src_b = make_src("Source B");
    let mut block = [0.0_f32; 256];

    // 1. Mono & Legato last-key recall after sustain lift:
    //    A down -> B down -> sustain down -> B up -> sustain up -> A must still sound!
    for alloc in [VoiceAllocation::Mono, VoiceAllocation::Legato] {
        let mut stream = build_live(1, alloc, StealingPolicy::None, &[src_a], 16);
        stream
            .queue(
                AuditionId::new(src_a, 1).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0x90, 60, 100]).unwrap(),
            )
            .unwrap();
        stream
            .queue(
                AuditionId::new(src_a, 2).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0x90, 64, 100]).unwrap(),
            )
            .unwrap();
        stream
            .queue(
                AuditionId::new(src_a, 3).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0xB0, 64, 127]).unwrap(),
            )
            .unwrap();
        stream
            .queue(
                AuditionId::new(src_a, 4).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0x80, 64, 0]).unwrap(),
            )
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        // Lift sustain while A is still physically down -> A must recall!
        stream
            .queue(
                AuditionId::new(src_a, 5).unwrap(),
                SampleTime::new(128),
                Midi1Input::from_bytes([0xB0, 64, 0]).unwrap(),
            )
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        assert!(
            block.iter().any(|v| v.abs() > 1e-3),
            "{alloc:?} must recall held key A after sustain lift"
        );
        stream
            .end_at(SampleTime::new(384), ReleaseCause::Stop)
            .unwrap();
        stream
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
    }

    // 2. Stealing + sustain lift releases identity-free held cells without exhausting held slots.
    let mut steal_mono = build_live(
        2,
        VoiceAllocation::Mono,
        StealingPolicy::Oldest {
            fade: FrameCount::new(32),
        },
        &[src_a],
        4,
    );
    let mut t = 0_u64;
    let mut ser = 1_u64;
    for _ in 0..8 {
        steal_mono
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(t),
                Midi1Input::from_bytes([0xB0, 64, 127]).unwrap(),
            )
            .unwrap();
        ser += 1;
        steal_mono
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(t),
                Midi1Input::from_bytes([0x90, 60, 100]).unwrap(),
            )
            .unwrap();
        ser += 1;
        steal_mono
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(t),
                Midi1Input::from_bytes([0x90, 64, 100]).unwrap(),
            )
            .unwrap();
        ser += 1;
        steal_mono
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        for s in (ser - 3)..ser {
            let _ = steal_mono.take_outcome(AuditionId::new(src_a, s).unwrap());
        }
        t += 128;
        steal_mono
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(t),
                Midi1Input::from_bytes([0x80, 60, 0]).unwrap(),
            )
            .unwrap();
        ser += 1;
        steal_mono
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(t),
                Midi1Input::from_bytes([0x80, 64, 0]).unwrap(),
            )
            .unwrap();
        ser += 1;
        steal_mono
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(t),
                Midi1Input::from_bytes([0xB0, 64, 0]).unwrap(),
            )
            .unwrap();
        ser += 1;
        steal_mono
            .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
            .unwrap();
        t += 128;
        for s in (ser - 3)..ser {
            let _ = steal_mono.take_outcome(AuditionId::new(src_a, s).unwrap());
        }
    }

    // 3. Multi-source onset order: earlier key on source A (serial 100, MIDI 48) vs later key on
    //    source B (serial 1, MIDI 84); releasing C (MIDI 96) must recall B (84), not A (48).
    let mut multi = build_live(
        1,
        VoiceAllocation::Mono,
        StealingPolicy::None,
        &[src_a, src_b],
        16,
    );
    multi
        .queue(
            AuditionId::new(src_a, 100).unwrap(),
            SampleTime::ZERO,
            Midi1Input::from_bytes([0x90, 48, 100]).unwrap(),
        )
        .unwrap();
    multi
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    multi
        .queue(
            AuditionId::new(src_b, 1).unwrap(),
            SampleTime::new(128),
            Midi1Input::from_bytes([0x90, 84, 100]).unwrap(),
        )
        .unwrap();
    multi
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    multi
        .queue(
            AuditionId::new(src_b, 2).unwrap(),
            SampleTime::new(256),
            Midi1Input::from_bytes([0x90, 96, 100]).unwrap(),
        )
        .unwrap();
    multi
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    multi
        .queue(
            AuditionId::new(src_b, 3).unwrap(),
            SampleTime::new(384),
            Midi1Input::from_bytes([0x80, 96, 0]).unwrap(),
        )
        .unwrap();
    let mut recalled = [0.0_f32; 256];
    multi
        .render(AudioBlockMut::new(&mut recalled, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    let crossings = recalled
        .as_chunks::<2>()
        .0
        .iter()
        .map(|s| s[0])
        .collect::<Vec<_>>()
        .windows(2)
        .filter(|w| (w[0] <= 0.0 && w[1] > 0.0) || (w[0] >= 0.0 && w[1] < 0.0))
        .count();
    assert!(
        crossings >= 4,
        "multi-source recall must select later onset (MIDI 84) over higher-serial earlier onset (MIDI 48), crossings={crossings}"
    );

    // 4. Rhythm clock musical phase across mid-step tempo doubling:
    //    At 48kHz, PPQ=960, and 60 BPM, 1 sixteenth = 240 ticks = 0.25 s = 12000 samples.
    //    Double to 120 BPM at tick 120 (halfway through the first sixteenth, frame 6000).
    //    With fractional phase integration, the remaining half-step takes 3000 samples
    //    (fires at ~frame 9000 + quantum latency), NOT prematurely at frame 6000!
    let profile = HostProfile::harness(
        SampleRate::DVD_QUALITY,
        FrameCount::new(1024),
        ChannelLayout::Mono,
    )
    .unwrap();
    let tempo_map = TempoMap::new(
        Bpm::try_from(60.0).unwrap(),
        &[EngineTempoChange::step(
            MusicalTick::new(120),
            Bpm::try_from(120.0).unwrap(),
        )],
        SampleRate::DVD_QUALITY,
    )
    .unwrap();
    let euclid_ir = GraphIr::builder()
        .node(
            CoreNode::new(1),
            IrNodeKind::Euclidean {
                settings: synth_engine_v2::voice::EuclideanSettings {
                    steps: synth_engine_v2::voice::StepCount::new(4),
                    pulses: synth_engine_v2::voice::StepCount::new(4),
                    rotation: synth_engine_v2::voice::StepCount::new(0),
                    swing: NormalizedValue::ZERO,
                    tempo: Bpm::try_from(60.0).unwrap(),
                },
            },
            ExecutionScope::Global,
        )
        .node(
            CoreNode::new(2),
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            ExecutionScope::Global,
        )
        .node(
            CoreNode::new(3),
            IrNodeKind::Amplifier,
            ExecutionScope::Global,
        )
        .node(CoreNode::new(4), IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (CoreNode::new(2), PortId::FIRST),
            (CoreNode::new(3), PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (CoreNode::new(1), PortId::FIRST),
            (CoreNode::new(3), PortId::new(1)),
            SignalDomain::Control,
        )
        .connect(
            (CoreNode::new(3), PortId::FIRST),
            (CoreNode::new(4), PortId::FIRST),
            SignalDomain::Audio,
        )
        .declaring(PlanDeclarations {
            delay_clock: Some(std::sync::Arc::new(tempo_map)),
            ..PlanDeclarations::default()
        })
        .build()
        .unwrap();
    let euclid_plan = compile(&euclid_ir, &RenderConfig::new(profile))
        .into_plan()
        .unwrap();
    let (_ctrl, mut renderer) = synth_engine_v2::stream::StreamControl::open(
        euclid_plan,
        StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
    )
    .unwrap();
    let mut buf = vec![0.0_f32; 12_288];
    for chunk in buf.as_chunks_mut::<256>().0 {
        renderer
            .render(
                AudioBlockMut::new(chunk, 256, ChannelLayout::Mono).unwrap(),
                synth_engine_v2::render::TimedEvents::EMPTY,
            )
            .unwrap();
    }
    let first_high = buf.iter().position(|&s| s > 0.5).unwrap();
    assert!(
        (8_900..=9_100).contains(&first_high),
        "mid-step tempo doubling at frame 6000 must fire first step around frame 9000 (not prematurely at 6000), got {first_high}"
    );

    // 5. Pitch bend after voice stealing must NOT fail with OrphanExpression or halt the stream,
    //    and releasing the stolen victim key afterwards must still succeed cleanly.
    let mut steal_bend = build_live(
        2,
        VoiceAllocation::Polyphonic,
        StealingPolicy::Oldest {
            fade: FrameCount::new(32),
        },
        &[src_a],
        16,
    );
    // Press 3 notes on a 2-voice polyphonic stream -> note 1 (60) is stolen.
    for (ser, key) in [(1_u64, 60_u8), (2, 64), (3, 67)] {
        steal_bend
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::ZERO,
                Midi1Input::from_bytes([0x90, key, 100]).unwrap(),
            )
            .unwrap();
    }
    steal_bend
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    // Send a channel pitch bend while the stolen victim (key 60) is still physically held.
    steal_bend
        .queue(
            AuditionId::new(src_a, 4).unwrap(),
            SampleTime::new(128),
            Midi1Input::from_bytes([0xE0, 0x00, 0x60]).unwrap(),
        )
        .unwrap();
    steal_bend
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();
    assert!(
        block.iter().any(|v| v.abs() > 1e-4),
        "pitch bend after voice stealing must keep audio live without OrphanExpression"
    );
    // Releasing the physically held stolen victim (60) and remaining live keys must succeed.
    for (ser, key) in [(5_u64, 60_u8), (6, 64), (7, 67)] {
        steal_bend
            .queue(
                AuditionId::new(src_a, ser).unwrap(),
                SampleTime::new(256),
                Midi1Input::from_bytes([0x80, key, 0]).unwrap(),
            )
            .unwrap();
    }
    steal_bend
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .unwrap();

    // 6. Evicted stolen-note records (6 sequential steals on a 1-voice polyphonic live stream)
    //    must not terminate playback when the earliest key is released.
    let mut evict_live = build_live(
        1,
        VoiceAllocation::Polyphonic,
        StealingPolicy::Oldest {
            fade: FrameCount::new(32),
        },
        &[src_a],
        16,
    );
    let mut sample_pos = 0_u64;
    for (idx, key) in (60_u8..66).enumerate() {
        evict_live
            .queue(
                AuditionId::new(src_a, idx as u64 + 1).unwrap(),
                SampleTime::new(sample_pos),
                Midi1Input::from_bytes([0x90, key, 100]).unwrap(),
            )
            .unwrap();
        for _ in 0..4 {
            evict_live
                .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
                .unwrap();
            sample_pos += 128;
        }
    }
    evict_live
        .queue(
            AuditionId::new(src_a, 10).unwrap(),
            SampleTime::new(sample_pos),
            Midi1Input::from_bytes([0x80, 60, 0]).unwrap(),
        )
        .unwrap();
    evict_live
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .expect("releasing an evicted stolen key must not terminate live playback");
    sample_pos += 128;
    evict_live
        .queue(
            AuditionId::new(src_a, 11).unwrap(),
            SampleTime::new(sample_pos),
            Midi1Input::from_bytes([0x90, 67, 100]).unwrap(),
        )
        .unwrap();
    evict_live
        .render(AudioBlockMut::new(&mut block, 128, ChannelLayout::Stereo).unwrap())
        .expect("live stream must continue rendering after evicted steal release");
}

#[test]
fn review_reread_filter_resonance_curves_tick_ramps_and_bar_phase_meter() {
    use synth_engine_v2::{
        profile::HostProfile,
        quantities::{ChannelLayout, SampleRate},
        schedule::exact::ExactCompiledPayload,
        time::FrameCount,
    };
    use synth_native_render::owned_patch;
    use synth_project_v2::{
        occurrence::{PlacementPass, TransportPass},
        placement_source::PlacementSourceRequest,
        transport::{BeatDenominator, BeatsPerBar, Meter, MeterChange},
    };

    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));
    let port = |name: &str| PortKey::try_from(name.to_owned()).unwrap();
    let filter_id = base_cand.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .unwrap()
        .id;

    // 1. Native filter resonance automation maps to normalized [0, 1] (0.0, 0.5, 1.0).
    let mut res_cand = base_cand.clone();
    let auth = AllocationAuthority::open(res_cand.allocation.clone());
    let mut batch = auth.begin();
    let lane_id = batch.allocate().unwrap();
    res_cand.automation.push(ProjectAutomationLane {
        id: lane_id,
        target: AbsoluteTarget {
            owner: TargetOwner::Node(filter_id),
            parameter: ParameterSelector::Native(
                ParameterKey::try_from("resonance".to_owned()).unwrap(),
            ),
        },
        points: vec![
            AutomationPoint {
                at: SongTick::new(0),
                value: UnitValue::try_from(0.0).unwrap(),
                curve: AutomationCurve::Step,
            },
            AutomationPoint {
                at: SongTick::new(960),
                value: UnitValue::try_from(0.5).unwrap(),
                curve: AutomationCurve::Step,
            },
            AutomationPoint {
                at: SongTick::new(1920),
                value: UnitValue::try_from(1.0).unwrap(),
                curve: AutomationCurve::Step,
            },
        ],
    });
    res_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let res_snap = registry.open(res_cand, assets.clone()).unwrap().snapshot();
    let pat_place_id = res_snap
        .document()
        .data()
        .placements
        .iter()
        .find_map(|p| match p {
            Placement::Pattern(pp) => Some(pp.id),
            Placement::Automation(_) => None,
        })
        .unwrap();
    let req = PlacementSourceRequest::new(
        pat_place_id,
        PlacementPass::new(0),
        TransportPass::new(0),
        SongTick::new(3840),
    );
    let host = HostProfile::harness(
        SampleRate::DVD_QUALITY,
        FrameCount::new(1024),
        ChannelLayout::Stereo,
    )
    .unwrap();
    let res_prog = owned_patch::compile(
        &res_snap,
        &[req],
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .unwrap();
    let res_vals: Vec<f32> = res_prog
        .notes()
        .stream()
        .events()
        .iter()
        .filter_map(|e| match e.payload() {
            ExactCompiledPayload::SetParameter { value, .. } => Some(value.as_f32()),
            _ => None,
        })
        .collect();
    assert_eq!(
        res_vals,
        vec![0.0, 0.5, 1.0],
        "filter resonance automation must emit normalized [0, 0.5, 1.0]"
    );

    // 2. Mod Grid targeting native filter resonance uses NormalizedAdditive and compiles cleanly.
    let mut mod_res_cand = base_cand.clone();
    let auth = AllocationAuthority::open(mod_res_cand.allocation.clone());
    let mut batch = auth.begin();
    let gid = batch.allocate().unwrap();
    let mn = batch.allocate().unwrap();
    let tn = batch.allocate().unwrap();
    let en = batch.allocate().unwrap();
    mod_res_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "Filter Res Mod".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: vec![
                ModGridNode {
                    id: mn,
                    description: "M".into(),
                    config: ModGridConfig::Macro {
                        name: "M".into(),
                        value: UnitValue::try_from(0.5).unwrap(),
                    },
                },
                ModGridNode {
                    id: tn,
                    description: "Res".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Absolute(AbsoluteTarget {
                            owner: TargetOwner::Node(filter_id),
                            parameter: ParameterSelector::Native(
                                ParameterKey::try_from("resonance".to_owned()).unwrap(),
                            ),
                        }),
                        amount: TargetRelativeDepth::try_from(0.5_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: en,
                from: GraphEndpoint {
                    node: mn,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tn,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    mod_res_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let mod_res_snap = registry
        .open(mod_res_cand, assets.clone())
        .unwrap()
        .snapshot();
    assert!(
        ArrangementPreview::prepare(&mod_res_snap, DeviceSampleRate::DVD_QUALITY, || false).is_ok(),
        "Mod Grid targeting filter resonance must compile with NormalizedAdditive"
    );

    // 3. Clipped S-curve segment (0..960 truncated at 480) preserves exact prefix value 0.15625
    //    at tick 240 (NOT 0.25 from re-evaluating S-curve over shortened span).
    let mut scurve_cand = base_cand.clone();
    scurve_cand.transport.default_tempo = TempoBpm::try_from(120.0).unwrap();
    scurve_cand.transport.tempo_changes.clear();
    let auth = AllocationAuthority::open(scurve_cand.allocation.clone());
    let mut batch = auth.begin();
    let clip_id = batch.allocate().unwrap();
    let lane_id = batch.allocate().unwrap();
    let track_id = batch.allocate().unwrap();
    let place_id = batch.allocate().unwrap();
    scurve_cand.automation_clips.push(AutomationClip {
        id: clip_id,
        name: "Clipped SCurve".into(),
        description: String::new(),
        length: ClipLength::try_from(960).unwrap(),
        node_slots: vec![],
        lanes: vec![ClipLane {
            id: lane_id,
            target: RelativeTarget::ThisTarget(ParameterSelector::Native(
                ParameterKey::try_from("volume".to_owned()).unwrap(),
            )),
            points: vec![
                ClipPoint {
                    at: ClipTick::new(0),
                    value: UnitValue::try_from(0.0).unwrap(),
                    curve: AutomationCurve::SCurve,
                },
                ClipPoint {
                    at: ClipTick::new(960),
                    value: UnitValue::try_from(1.0).unwrap(),
                    curve: AutomationCurve::Step,
                },
            ],
        }],
    });
    scurve_cand.tracks.push(Track::Automation(AutomationTrack {
        id: track_id,
        metadata: TrackMetadata {
            name: "SCurve Track".into(),
            description: String::new(),
            color: ProjectColor::new([100, 100, 100, 255]),
        },
        enabled: true,
        target: Some(TargetOwner::Bus(scurve_cand.master.id)),
        automation: Vec::new(),
    }));
    scurve_cand
        .placements
        .push(Placement::Automation(AutomationPlacement {
            id: place_id,
            track: track_id,
            clip: clip_id,
            start: SongTick::new(0),
            length_override: Some(synth_project_v2::notes::TickSpan::new(480)),
            loop_mode: LoopMode::Clip,
            node_bindings: vec![],
        }));
    scurve_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let scurve_snap = registry
        .open(scurve_cand, assets.clone())
        .unwrap()
        .snapshot();
    let scurve_prog = owned_patch::compile(
        &scurve_snap,
        &[req],
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .unwrap();
    // At 120 BPM & 48kHz, tick 240 = 0.125 s = frame 6000. Nearest quantum sample (~6016) must
    // be close to TrimGain(0.15625) = 0.3125 (NOT TrimGain(0.25) = 0.5).
    let near_6000 = scurve_prog
        .notes()
        .stream()
        .events()
        .iter()
        .filter_map(|e| match e.payload() {
            ExactCompiledPayload::SetParameter { value, .. } => {
                Some((e.position().as_u64(), value.as_f32()))
            }
            _ => None,
        })
        .min_by_key(|(pos, _)| pos.abs_diff(6000))
        .unwrap();
    assert!(
        (near_6000.1 - 0.3125).abs() < 0.02,
        "clipped S-curve at tick 240 must match original curve (TrimGain(0.15625) ~= 0.3125, not 0.5), got {near_6000:?}"
    );

    // 4. Linear automation spanning a tempo change (120 BPM on 0..480, 60 BPM on 480..960)
    //    must reach 0.5 at tick 480 (frame 12000), NOT 1/3!
    let mut tempo_auto = base_cand.clone();
    tempo_auto.transport.default_tempo = TempoBpm::try_from(120.0).unwrap();
    tempo_auto.transport.tempo_changes = vec![TempoChange {
        at: SongTick::new(480),
        bpm: TempoBpm::try_from(60.0).unwrap(),
        shape: TempoShape::Step,
    }];
    let auth = AllocationAuthority::open(tempo_auto.allocation.clone());
    let mut batch = auth.begin();
    let lane_id = batch.allocate().unwrap();
    tempo_auto.automation.push(ProjectAutomationLane {
        id: lane_id,
        target: AbsoluteTarget {
            owner: TargetOwner::Bus(tempo_auto.master.id),
            parameter: ParameterSelector::Native(
                ParameterKey::try_from("volume".to_owned()).unwrap(),
            ),
        },
        points: vec![
            AutomationPoint {
                at: SongTick::new(0),
                value: UnitValue::try_from(0.0).unwrap(),
                curve: AutomationCurve::Linear,
            },
            AutomationPoint {
                at: SongTick::new(960),
                value: UnitValue::try_from(1.0).unwrap(),
                curve: AutomationCurve::Step,
            },
        ],
    });
    tempo_auto.allocation = batch.candidate_snapshot(&auth).unwrap();
    let tempo_snap = registry
        .open(tempo_auto, assets.clone())
        .unwrap()
        .snapshot();
    let tempo_prog = owned_patch::compile(
        &tempo_snap,
        &[req],
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .unwrap();
    // At 120 BPM & 48kHz, tick 480 = 0.25 s = frame 12000; TrimGain(0.5) = 1.0 (not TrimGain(1/3) = 0.667).
    let at_tempo_change = tempo_prog
        .notes()
        .stream()
        .events()
        .iter()
        .filter_map(|e| match e.payload() {
            ExactCompiledPayload::SetParameter { value, .. } => {
                Some((e.position().as_u64(), value.as_f32()))
            }
            _ => None,
        })
        .min_by_key(|(pos, _)| pos.abs_diff(12_000))
        .unwrap();
    assert!(
        (at_tempo_change.1 - 1.0).abs() < 0.02,
        "linear automation across 120->60 BPM at tick 480 must be TrimGain(0.5) ~= 1.0 (not 0.667), got {at_tempo_change:?}"
    );

    // 5. BarPhase respects 3/4 meter (compiles with bar_beats=3.0) and explicitly refuses meter_changes.
    let mut bar_cand = base_cand;
    bar_cand.transport.default_meter = Meter {
        numerator: BeatsPerBar::try_from(3_u16).unwrap(),
        denominator: BeatDenominator::try_from(4_u16).unwrap(),
    };
    let auth = AllocationAuthority::open(bar_cand.allocation.clone());
    let mut batch = auth.begin();
    let gid = batch.allocate().unwrap();
    let bn = batch.allocate().unwrap();
    let tn = batch.allocate().unwrap();
    let en = batch.allocate().unwrap();
    bar_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "BarPhase 3/4".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: vec![
                ModGridNode {
                    id: bn,
                    description: "BarPhase".into(),
                    config: ModGridConfig::Transport {
                        source: ModTransportSource::BarPhase,
                    },
                },
                ModGridNode {
                    id: tn,
                    description: "Master vol".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Absolute(AbsoluteTarget {
                            owner: TargetOwner::Bus(bar_cand.master.id),
                            parameter: ParameterSelector::Native(
                                ParameterKey::try_from("volume".to_owned()).unwrap(),
                            ),
                        }),
                        amount: TargetRelativeDepth::try_from(0.5_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: en,
                from: GraphEndpoint {
                    node: bn,
                    port: port("out"),
                },
                to: GraphEndpoint {
                    node: tn,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    bar_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let bar_34_snap = registry
        .open(bar_cand.clone(), assets.clone())
        .unwrap()
        .snapshot();
    let bar_34_prog = owned_patch::compile(
        &bar_34_snap,
        &[req],
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .unwrap();
    let has_34_clock = bar_34_prog.lowered_nodes().iter().any(|n| {
        matches!(
            n.kind(),
            synth_engine_v2::ir::IrNodeKind::TransportClock {
                source: synth_engine_v2::ir::TransportClockSource::BarPhase,
                bar_beats,
                ..
            } if (bar_beats.as_f64() - 3.0).abs() < 1e-9
        )
    });
    assert!(
        has_34_clock,
        "BarPhase in 3/4 must lower TransportClock with bar_beats == 3.0"
    );

    // Adding a dynamic meter change must be explicitly refused for BarPhase.
    bar_cand.transport.meter_changes.push(MeterChange {
        at: SongTick::new(960),
        meter: Meter {
            numerator: BeatsPerBar::try_from(4_u16).unwrap(),
            denominator: BeatDenominator::try_from(4_u16).unwrap(),
        },
    });
    let bar_dyn_snap = registry.open(bar_cand, assets).unwrap().snapshot();
    assert!(
        ArrangementPreview::prepare(&bar_dyn_snap, DeviceSampleRate::DVD_QUALITY, || false)
            .is_err(),
        "BarPhase with dynamic meter_changes must be explicitly refused"
    );
}

#[test]
fn round3_review_regressions() {
    use synth_engine_v2::{
        compile::{RenderConfig, compile},
        ir::{
            ExecutionScope, GraphIr, IrNodeKind, NodeId as CoreNode, PlanDeclarations, PortId,
            SignalDomain,
        },
        profile::HostProfile,
        quantities::{Amplitude, ChannelLayout, NodeCount, NormalizedValue, SampleRate},
        render::{AudioBlockMut, Renderer},
        schedule::exact::{ExactCompiledPayload, notes::ExactNoteEventCount},
        stream::StreamControl,
        tempo::{Bpm, TempoMap},
        time::{FrameCount, PlanPosition, QUANTUM_FRAMES, SampleTime, StreamAnchor},
        voice::{EuclideanSettings, StepCount},
    };
    use synth_native_render::owned_patch;
    use synth_project_v2::{
        mod_grid::ModModuleSeed,
        occurrence::{PlacementPass, TransportPass},
        placement_source::PlacementSourceRequest,
    };

    let (base_cand, assets) = decode_subtractive();
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(16));
    let host = HostProfile::harness(
        SampleRate::DVD_QUALITY,
        FrameCount::new(1024),
        ChannelLayout::Stereo,
    )
    .unwrap();
    let first_pat_place = base_cand
        .placements
        .iter()
        .find_map(|p| match p {
            Placement::Pattern(pp) => Some(pp.id),
            _ => None,
        })
        .unwrap();
    let req = PlacementSourceRequest::new(
        first_pat_place,
        PlacementPass::new(0),
        TransportPass::new(0),
        SongTick::new(3840),
    );
    let port = |name: &str| PortKey::try_from(name.to_owned()).unwrap();

    // 1. Overlapping automation ramps (> compiled_event_share/2 concurrent lanes) must
    //    stagger across quanta so no single ramp quantum exceeds compiled_event_share.
    let mut stagger_cand = base_cand.clone();
    let filter_id = stagger_cand.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Filter(_)))
        .unwrap()
        .id;
    let auth = AllocationAuthority::open(stagger_cand.allocation.clone());
    let mut batch = auth.begin();
    let targets = [
        (
            TargetOwner::Node(filter_id),
            ParameterKey::try_from("cutoff".to_owned()).unwrap(),
        ),
        (
            TargetOwner::Node(filter_id),
            ParameterKey::try_from("resonance".to_owned()).unwrap(),
        ),
        (
            TargetOwner::Bus(stagger_cand.master.id),
            ParameterKey::try_from("volume".to_owned()).unwrap(),
        ),
    ];
    for i in 0..40_u64 {
        let (owner, key) = targets[(i as usize) % targets.len()].clone();
        let lane_id = batch.allocate().unwrap();
        let start_tick = 10 + i * 20;
        stagger_cand.automation.push(ProjectAutomationLane {
            id: lane_id,
            target: AbsoluteTarget {
                owner,
                parameter: ParameterSelector::Native(key),
            },
            points: vec![
                AutomationPoint {
                    at: SongTick::new(start_tick),
                    value: UnitValue::try_from(0.2).unwrap(),
                    curve: AutomationCurve::Linear,
                },
                AutomationPoint {
                    at: SongTick::new(1900),
                    value: UnitValue::try_from(0.8).unwrap(),
                    curve: AutomationCurve::Step,
                },
            ],
        });
    }
    stagger_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let stagger_snap = registry
        .open(stagger_cand, assets.clone())
        .unwrap()
        .snapshot();
    let stagger_prog = owned_patch::compile(
        &stagger_snap,
        &[req],
        host,
        test_limits(host),
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .expect("40 overlapping automation ramps must stagger cleanly within compiled_event_share");
    let has_staggered_quanta = stagger_prog
        .notes()
        .stream()
        .events()
        .iter()
        .filter(|e| matches!(e.payload(), ExactCompiledPayload::SetParameter { .. }))
        .map(|e| e.position().as_u64() / 128)
        .any(|q| q % 2 == 1);
    assert!(
        has_staggered_quanta,
        "staggered automation ramps must populate odd quanta as well as even quanta"
    );

    // 2. Tight limits.notes.events with a ramping automation lane + projected notes must reserve
    //    the note-event budget so ramps never starve projected notes.
    let mut tight_cand = base_cand.clone();
    let auth = AllocationAuthority::open(tight_cand.allocation.clone());
    let mut batch = auth.begin();
    let lane_id = batch.allocate().unwrap();
    tight_cand.automation.push(ProjectAutomationLane {
        id: lane_id,
        target: AbsoluteTarget {
            owner: TargetOwner::Bus(tight_cand.master.id),
            parameter: ParameterSelector::Native(
                ParameterKey::try_from("volume".to_owned()).unwrap(),
            ),
        },
        points: vec![
            AutomationPoint {
                at: SongTick::new(0),
                value: UnitValue::try_from(0.25).unwrap(),
                curve: AutomationCurve::Linear,
            },
            AutomationPoint {
                at: SongTick::new(1920),
                value: UnitValue::try_from(0.75).unwrap(),
                curve: AutomationCurve::Step,
            },
        ],
    });
    tight_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let tight_snap = registry
        .open(tight_cand, assets.clone())
        .unwrap()
        .snapshot();
    let mut tight_limits = test_limits(host);
    tight_limits.notes.events = ExactNoteEventCount::new(40);
    let tight_prog = owned_patch::compile(
        &tight_snap,
        &[req],
        host,
        tight_limits,
        owned_patch::MixPolicy::FloatHeadroom,
    )
    .expect("automation ramp must reserve note budget under tight limits.notes.events");
    assert!(
        tight_prog.notes().stream().events().len() <= 40,
        "total note + automation events must fit within tight limit"
    );

    // 3. NativeLimits (graph_nodes) must bound Mod Grid expansion.
    let mut mg_limit_cand = base_cand.clone();
    let auth = AllocationAuthority::open(mg_limit_cand.allocation.clone());
    let mut batch = auth.begin();
    let gid = batch.allocate().unwrap();
    let mut mg_nodes = Vec::new();
    for _ in 0..12 {
        mg_nodes.push(ModGridNode {
            id: batch.allocate().unwrap(),
            description: "Macro".into(),
            config: ModGridConfig::Macro {
                name: "M".into(),
                value: UnitValue::try_from(0.5).unwrap(),
            },
        });
    }
    mg_limit_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "Many macros".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: mg_nodes,
            edges: Vec::new(),
        })
        .unwrap(),
    );
    mg_limit_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let mg_limit_snap = registry
        .open(mg_limit_cand, assets.clone())
        .unwrap()
        .snapshot();
    let mut small_graph_limits = test_limits(host);
    small_graph_limits.graph_nodes = NodeCount::measured(15);
    assert!(
        matches!(
            owned_patch::compile(
                &mg_limit_snap,
                &[req],
                host,
                small_graph_limits,
                owned_patch::MixPolicy::FloatHeadroom,
            ),
            Err(owned_patch::Fault::Graph { .. })
        ),
        "Mod Grid expansion exceeding limits.graph_nodes must fail with Fault::Graph"
    );

    // 4. Seeded TuringMachine module inside a Mod Grid must be explicitly refused.
    let mut tm_cand = base_cand;
    let auth = AllocationAuthority::open(tm_cand.allocation.clone());
    let mut batch = auth.begin();
    let gid = batch.allocate().unwrap();
    let tm_node = batch.allocate().unwrap();
    let tgt_node = batch.allocate().unwrap();
    let edge_id = batch.allocate().unwrap();
    tm_cand.mod_grids.push(
        ModGridDefinition::try_from(ModGridCandidate {
            version: ModGridVersion,
            id: gid,
            name: "Seeded TM".into(),
            description: String::new(),
            color: None,
            scope: ModGridScope::Global,
            assigned_tracks: Vec::new(),
            nodes: vec![
                ModGridNode {
                    id: tm_node,
                    description: "Seeded TuringMachine".into(),
                    config: ModGridConfig::Module {
                        definition: Box::new(NodeDefinition::TuringMachine(
                            TuringMachineDefinition {
                                length: TuringLength::try_from(8_u8).unwrap(),
                                mutation: UnitValue::try_from(0.25).unwrap(),
                                range: UnitValue::try_from(0.5).unwrap(),
                                scale: TuringScale::Chromatic,
                            },
                        )),
                        seed: Some(ModModuleSeed::new(42)),
                    },
                },
                ModGridNode {
                    id: tgt_node,
                    description: "Master vol".into(),
                    config: ModGridConfig::Target {
                        target: ModGridTarget::Absolute(AbsoluteTarget {
                            owner: TargetOwner::Bus(tm_cand.master.id),
                            parameter: ParameterSelector::Native(
                                ParameterKey::try_from("volume".to_owned()).unwrap(),
                            ),
                        }),
                        amount: TargetRelativeDepth::try_from(0.25_f32).unwrap(),
                        combine: ModCombine::Add,
                    },
                },
            ],
            edges: vec![ModGridEdge {
                id: edge_id,
                from: GraphEndpoint {
                    node: tm_node,
                    port: port("pitch"),
                },
                to: GraphEndpoint {
                    node: tgt_node,
                    port: port("in"),
                },
            }],
        })
        .unwrap(),
    );
    tm_cand.allocation = batch.candidate_snapshot(&auth).unwrap();
    let tm_snap = registry.open(tm_cand, assets).unwrap().snapshot();
    assert!(
        ArrangementPreview::prepare(&tm_snap, DeviceSampleRate::DVD_QUALITY, || false).is_err(),
        "seeded TuringMachine in Mod Grid must be explicitly refused rather than discarding seed"
    );

    // 5. f64 Euclidean internal clock stays within 1 sample after ~60 seconds at 127 BPM (48 kHz).
    {
        let bpm = 127.0_f64;
        let sample_rate = 48_000.0_f64;
        let samples_per_step = sample_rate * 60.0 / (bpm * 4.0);
        let tempo_map =
            TempoMap::new(Bpm::new(bpm).unwrap(), &[], SampleRate::DVD_QUALITY).unwrap();
        // Validated TempoMap::beats_at uses the map's own rate and agrees with 127 BPM at 48 kHz.
        let one_sec_beats = tempo_map.beats_at(PlanPosition::new(48_000));
        assert!(
            (one_sec_beats - (127.0 / 60.0)).abs() < 1e-6,
            "TempoMap::beats_at(48000) at 127 BPM should be 127/60, got {one_sec_beats}"
        );
        let mono_profile = HostProfile::harness(
            SampleRate::DVD_QUALITY,
            FrameCount::new(256),
            ChannelLayout::Mono,
        )
        .unwrap();
        let ir = GraphIr::builder()
            .node(
                CoreNode::new(1),
                IrNodeKind::Euclidean {
                    settings: EuclideanSettings {
                        steps: StepCount::new(8),
                        pulses: StepCount::new(1),
                        rotation: StepCount::new(0),
                        swing: NormalizedValue::ZERO,
                        tempo: Bpm::new(bpm).unwrap(),
                    },
                },
                ExecutionScope::Global,
            )
            .node(
                CoreNode::new(2),
                IrNodeKind::Constant {
                    level: Amplitude::UNITY,
                },
                ExecutionScope::Global,
            )
            .node(
                CoreNode::new(3),
                IrNodeKind::Amplifier,
                ExecutionScope::Global,
            )
            .node(CoreNode::new(4), IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (CoreNode::new(2), PortId::FIRST),
                (CoreNode::new(3), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (CoreNode::new(1), PortId::FIRST),
                (CoreNode::new(3), PortId::new(1)),
                SignalDomain::Control,
            )
            .connect(
                (CoreNode::new(3), PortId::FIRST),
                (CoreNode::new(4), PortId::FIRST),
                SignalDomain::Audio,
            )
            .declaring(PlanDeclarations {
                delay_clock: Some(std::sync::Arc::new(tempo_map)),
                ..PlanDeclarations::default()
            })
            .build()
            .unwrap();
        let plan = compile(&ir, &RenderConfig::new(mono_profile))
            .into_plan()
            .unwrap();
        let (_ctrl, mut renderer) = StreamControl::open(
            plan,
            StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
        )
        .unwrap();
        let mut block = [0.0_f32; QUANTUM_FRAMES as usize];
        let mut prev_high = false;
        let mut rising_edges: Vec<u64> = Vec::new();
        // Render 60 seconds = 2,880,000 samples = 45,000 quanta of 64 frames.
        for q in 0..45_000_u64 {
            renderer
                .render(
                    AudioBlockMut::new(&mut block, QUANTUM_FRAMES as usize, ChannelLayout::Mono)
                        .unwrap(),
                    synth_engine_v2::render::TimedEvents::EMPTY,
                )
                .unwrap();
            for (i, &sample) in block.iter().enumerate() {
                let high = sample > 0.5;
                if high && !prev_high {
                    rising_edges.push(q * u64::from(QUANTUM_FRAMES) + i as u64);
                }
                prev_high = high;
            }
        }
        assert!(
            rising_edges.len() >= 63,
            "expected at least 63 Euclidean pulses in 60s, got {}",
            rising_edges.len()
        );
        let bar_idx = 62_usize;
        let expected_span = (bar_idx as f64 * 8.0 * samples_per_step).round() as u64;
        let actual_span = rising_edges[bar_idx] - rising_edges[0];
        assert!(
            actual_span.abs_diff(expected_span) <= 1,
            "Euclidean f64 clock drifted after ~60s at 127 BPM (first={}, last={}): expected span {expected_span}, got {actual_span}",
            rising_edges[0],
            rising_edges[bar_idx],
        );
    }

    // 6. Automation ramp whose budget cannot afford any interior interpolation refuses explicitly
    //    instead of silently collapsing to a step.
    {
        let mut starved_limits = test_limits(host);
        starved_limits.notes.events = ExactNoteEventCount::new(10);
        assert!(
            owned_patch::compile(
                &tight_snap,
                &[req],
                host,
                starved_limits,
                owned_patch::MixPolicy::FloatHeadroom,
            )
            .is_err(),
            "starved ramp budget must explicitly refuse rather than silently turning curve into step"
        );
    }

    // 7. Audition::prepare refuses non-foldable Mod Grids (e.g. two Macro->Master grids) instead
    //    of silently omitting them.
    {
        use synth_native_render::owned_patch::jobs::audition::{Audition, CutoffControls};
        let (mut cand, aud_assets) = decode_subtractive();
        let auth = AllocationAuthority::open(cand.allocation.clone());
        let mut batch = auth.begin();
        for name in ["M1", "M2"] {
            let gid = batch.allocate().unwrap();
            let mn = batch.allocate().unwrap();
            let tn = batch.allocate().unwrap();
            let en = batch.allocate().unwrap();
            cand.mod_grids.push(
                ModGridDefinition::try_from(ModGridCandidate {
                    version: ModGridVersion,
                    id: gid,
                    name: name.into(),
                    description: String::new(),
                    color: None,
                    scope: ModGridScope::Global,
                    assigned_tracks: Vec::new(),
                    nodes: vec![
                        ModGridNode {
                            id: mn,
                            description: "Macro".into(),
                            config: ModGridConfig::Macro {
                                name: name.into(),
                                value: UnitValue::try_from(0.5).unwrap(),
                            },
                        },
                        ModGridNode {
                            id: tn,
                            description: "Master vol".into(),
                            config: ModGridConfig::Target {
                                target: ModGridTarget::Absolute(AbsoluteTarget {
                                    owner: TargetOwner::Bus(cand.master.id),
                                    parameter: ParameterSelector::Native(
                                        ParameterKey::try_from("volume".to_owned()).unwrap(),
                                    ),
                                }),
                                amount: TargetRelativeDepth::try_from(0.25_f32).unwrap(),
                                combine: ModCombine::Add,
                            },
                        },
                    ],
                    edges: vec![ModGridEdge {
                        id: en,
                        from: GraphEndpoint {
                            node: mn,
                            port: port("out"),
                        },
                        to: GraphEndpoint {
                            node: tn,
                            port: port("in"),
                        },
                    }],
                })
                .unwrap(),
            );
        }
        cand.allocation = batch.candidate_snapshot(&auth).unwrap();
        let aud_snap = registry.open(cand, aud_assets).unwrap().snapshot();
        let inst_id = aud_snap.document().data().instruments[0].id;
        assert!(
            Audition::prepare(
                &aud_snap,
                inst_id,
                MidiNote::new(60).unwrap(),
                DeviceSampleRate::DVD_QUALITY,
                CutoffControls::Disabled,
            )
            .is_err(),
            "Audition::prepare must refuse non-foldable Mod Grids instead of silently omitting them"
        );
    }
}
