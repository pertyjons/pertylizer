//! End-to-end verification for:
//! 1. Observer node compilation (`Oscilloscope`, `SignalMonitor`, `SpectrumAnalyzer`, `LevelMeter`)
//!    and Track/Return/Master tap resolution + live cross-thread telemetry in `ArrangementPlayback`
//!    and `Audition` (including running plan replacement handoff and ADR-0027 audio invariance).
//! 2. All 7 off-thread audio analyzers in `synth_native_render::analysis`.
//! 3. Renderer-agnostic 2D audio visualization scales, scene builders, and SVG export in
//!    `synth_native_render::viz`.

use std::collections::BTreeMap;
use std::f64::consts::TAU;
use synth_core_v2::{DeviceSampleRate, Gain, MidiNote, Seconds};
use synth_engine_v2::observe::{Decimation, DecimationFactor};
use synth_engine_v2::quantities::TapCount;
use synth_native_render::analysis::{
    AnalysisError, DecibelFloor, DisplayGain, FftSize, LevelMeterAnalyzer, LevelMeterConfig,
    OscilloscopeAnalyzer, OscilloscopeConfig, SmoothingFactor, SpectrogramAnalyzer,
    SpectrogramConfig, SpectrumAnalyzer, SpectrumConfig, TriggerLevel, TriggerMode, TunerAnalyzer,
    TunerConfig, VectorscopeAnalyzer, VectorscopeConfig, WaveformMipmap, WindowFunction,
};
use synth_native_render::owned_patch::jobs::audition::{Audition, CutoffControls};
use synth_native_render::owned_patch::jobs::{
    ArrangementPlayback, LiveObservationHub, ObservationTarget, ObserverNodeIntent,
    PreparedArrangementProgram, ReplaceAttempt, ReplacementStatus,
};
use synth_native_render::viz::{
    AxisScale, DecibelScale, LevelMeterViewSpec, LinearScale, LogFrequencyScale,
    OscilloscopeViewSpec, ResponseCurvePoint, ResponseCurveSpec, SpectrogramRows,
    SpectrogramViewSpec, SpectrumViewMode, SpectrumViewSpec, TimeScale, TimeUnit,
    VectorscopeViewSpec, VizError, VizPrimitive, VizScene, WaveformBucketCount, WaveformChannel,
    WaveformFrame, WaveformViewSpec, build_level_meter_scene, build_oscilloscope_scene,
    build_response_curve_scene, build_spectrogram_scene, build_spectrum_scene, build_tuner_scene,
    build_vectorscope_scene, build_waveform_overview_scene,
};
use synth_project_v2::archive::{self, ArchiveLimits, DecodedArchive};
use synth_project_v2::assets::CanonicalAssets;
use synth_project_v2::authoring::AllocationAuthority;
use synth_project_v2::authoring::revision::{
    OpenInstanceCount, OpenInstanceRegistry, ProjectSnapshot,
};
use synth_project_v2::document::{ProjectCandidate, ProjectDocument};
use synth_project_v2::graph::{GraphEdge, GraphEndpoint, GraphNode, NodeDefinition};
use synth_project_v2::identity::{EdgeId, NodeId};
use synth_project_v2::native::{
    AuthoredSeconds, LevelMeterDefinition, OscilloscopeDefinition, SignalMonitorDefinition,
    SpectrumAnalyzerDefinition,
};
use synth_project_v2::sampling::UnitValue;
use synth_project_v2::values::{LinearGain, PortKey};

const SUBTRACTIVE_PROJECT: &[u8] =
    include_bytes!("../../../corpus/v2-reference/native-projects/subtractive-voice.ptz.zip");

fn decode_fixture() -> (ProjectDocument, CanonicalAssets) {
    let DecodedArchive::Native {
        document, assets, ..
    } = archive::decode(
        &mut std::io::Cursor::new(SUBTRACTIVE_PROJECT),
        ArchiveLimits::DEFAULT,
    )
    .unwrap()
    else {
        panic!("expected native archive")
    };
    (*document, assets)
}

fn snapshot_from_candidate(
    candidate: ProjectCandidate,
    assets: CanonicalAssets,
) -> ProjectSnapshot {
    let mut registry = OpenInstanceRegistry::new(OpenInstanceCount::new(4));
    registry.open(candidate, assets).unwrap().snapshot()
}

fn sec(v: f32) -> AuthoredSeconds {
    AuthoredSeconds::try_from(Seconds::new(v).unwrap()).unwrap()
}

fn gain(v: f32) -> LinearGain {
    LinearGain::try_from(Gain::new(v).unwrap()).unwrap()
}

fn unit(v: f32) -> UnitValue {
    UnitValue::try_from(v).unwrap()
}

fn sine_mono(freq_hz: f64, sr: u32, frames: usize, amp: f32, phase_rad: f64) -> Vec<f32> {
    (0..frames)
        .map(|i| (TAU * freq_hz * i as f64 / f64::from(sr) + phase_rad).sin() as f32 * amp)
        .collect()
}

fn sine_stereo(freq_hz: f64, sr: u32, frames: usize, amp_l: f32, amp_r: f32) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let s = (TAU * freq_hz * i as f64 / f64::from(sr)).sin() as f32;
        out.push(s * amp_l);
        out.push(s * amp_r);
    }
    out
}

// ============================================================================
// 1. Observer node compilation, Track/Master taps, and live telemetry handoff
// ============================================================================

#[test]
fn observer_nodes_compile_passively_and_stream_live_telemetry_across_plan_replacement() {
    let (doc, assets) = decode_fixture();
    let base_snapshot = snapshot_from_candidate(doc.clone().into_candidate(), assets.clone());
    let rate = DeviceSampleRate::DVD_QUALITY;

    // Render baseline audio without observer nodes or telemetry.
    let mut base_playback = ArrangementPlayback::prepare(&base_snapshot, rate).unwrap();
    let mut base_pcm = vec![0.0_f32; 512 * 2];
    let _ = base_playback.render(&mut base_pcm, false).unwrap();
    base_playback.stop().unwrap();

    // Add all 4 persisted observer node types:
    // - SignalMonitor as a parallel side-branch off the voice oscillator
    // - Oscilloscope in the instrument channel insert chain
    // - SpectrumAnalyzer + LevelMeter in the master effect chain
    let mut candidate = doc.into_candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let sig_mon_id: NodeId = batch.allocate().unwrap();
    let scope_id: NodeId = batch.allocate().unwrap();
    let spec_id: NodeId = batch.allocate().unwrap();
    let meter_id: NodeId = batch.allocate().unwrap();
    let sig_edge_id: EdgeId = batch.allocate().unwrap();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();

    let osc_id = candidate.instruments[0]
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::Oscillator(_)))
        .unwrap()
        .id;
    candidate.instruments[0].patch.graph.nodes.push(GraphNode {
        id: sig_mon_id,
        description: "voice scope".to_owned(),
        definition: NodeDefinition::SignalMonitor(SignalMonitorDefinition {
            time_scale: sec(0.02),
            gain: gain(1.0),
            trigger_level: unit(0.5),
            initially_frozen: false,
        }),
    });
    candidate.instruments[0].patch.graph.edges.push(GraphEdge {
        id: sig_edge_id,
        from: GraphEndpoint {
            node: osc_id,
            port: PortKey::try_from("out".to_owned()).unwrap(),
        },
        to: GraphEndpoint {
            node: sig_mon_id,
            port: PortKey::try_from("in".to_owned()).unwrap(),
        },
    });

    candidate.instruments[0]
        .channel
        .inserts
        .nodes
        .push(GraphNode {
            id: scope_id,
            description: "channel scope".to_owned(),
            definition: NodeDefinition::Oscilloscope(OscilloscopeDefinition {
                time_scale: sec(0.015),
                gain: gain(1.0),
                trigger_level: unit(0.5),
                initially_frozen: false,
            }),
        });
    candidate.instruments[0].channel.insert_order.push(scope_id);

    candidate.master.effects.nodes.push(GraphNode {
        id: spec_id,
        description: "master spectrum".to_owned(),
        definition: NodeDefinition::SpectrumAnalyzer(SpectrumAnalyzerDefinition {
            gain: gain(1.0),
        }),
    });
    candidate.master.effect_order.push(spec_id);

    candidate.master.effects.nodes.push(GraphNode {
        id: meter_id,
        description: "master meter".to_owned(),
        definition: NodeDefinition::LevelMeter(LevelMeterDefinition {
            peak_hold: sec(1.5),
        }),
    });
    candidate.master.effect_order.push(meter_id);

    let track_id = candidate.tracks[0].id();
    let master_id = candidate.master.id;
    let observed_snapshot = snapshot_from_candidate(candidate.clone(), assets.clone());

    let mut playback = ArrangementPlayback::prepare(&observed_snapshot, rate).unwrap();
    let obs = playback.observation().clone();

    // Verify all 4 observer nodes + track channel + master bus resolved to valid taps.
    let sig_slot = obs
        .resolve(&ObservationTarget::ObserverNode { node: sig_mon_id })
        .expect("SignalMonitor tap");
    let scope_slot = obs
        .resolve(&ObservationTarget::ObserverNode { node: scope_id })
        .expect("Oscilloscope tap");
    let spec_slot = obs
        .resolve(&ObservationTarget::ObserverNode { node: spec_id })
        .expect("SpectrumAnalyzer tap");
    let meter_slot = obs
        .resolve(&ObservationTarget::ObserverNode { node: meter_id })
        .expect("LevelMeter tap");
    let track_slot = obs
        .resolve(&ObservationTarget::TrackChannel { track: track_id })
        .expect("TrackChannel tap");
    let master_slot = obs
        .resolve(&ObservationTarget::MasterBus { bus: master_id })
        .expect("MasterBus tap");

    assert!(matches!(
        obs.observer_intent(scope_id),
        Some(ObserverNodeIntent::Oscilloscope(_))
    ));
    assert!(matches!(
        obs.observer_intent(sig_mon_id),
        Some(ObserverNodeIntent::SignalMonitor(_))
    ));
    assert!(matches!(
        obs.observer_intent(spec_id),
        Some(ObserverNodeIntent::SpectrumAnalyzer(_))
    ));
    assert!(matches!(
        obs.observer_intent(meter_id),
        Some(ObserverNodeIntent::LevelMeter(_))
    ));

    // Arm lock-free telemetry and subscribe to all 6 targets concurrently.
    let mut consumer = playback
        .enable_telemetry(TapCount::limit(8).unwrap())
        .unwrap();
    let plan = playback.plan().clone();
    let h_sig = consumer
        .subscribe(&plan, sig_slot, Decimation::Raw)
        .unwrap();
    let h_scope = consumer
        .subscribe(&plan, scope_slot, Decimation::Raw)
        .unwrap();
    let _h_spec = consumer
        .subscribe(&plan, spec_slot, Decimation::Raw)
        .unwrap();
    let h_meter = consumer
        .subscribe(
            &plan,
            meter_slot,
            Decimation::PeakMagnitude(DecimationFactor::new(4).unwrap()),
        )
        .unwrap();
    let h_track = consumer
        .subscribe(&plan, track_slot, Decimation::Raw)
        .unwrap();
    let h_master = consumer
        .subscribe(&plan, master_slot, Decimation::Raw)
        .unwrap();

    // Render identical 512 frames and verify ADR-0027 bit-exact audio invariance!
    let mut observed_pcm = vec![0.0_f32; 512 * 2];
    let _ = playback.render(&mut observed_pcm, false).unwrap();
    assert_eq!(
        base_pcm, observed_pcm,
        "ADR-0027 clause 3: observer nodes and active telemetry must not alter any audio sample"
    );

    // Drain telemetry and feed directly into our analyzers + 2D scene runtime.
    let mut stereo_buf = vec![0.0_f32; 2048];
    let mut mono_buf = vec![0.0_f32; 1024];

    let r_sig = consumer.read(h_sig, &mut mono_buf).unwrap();
    assert!(r_sig.frames.as_u64() > 0, "SignalMonitor produced samples");
    let r_scope = consumer.read(h_scope, &mut stereo_buf).unwrap();
    assert!(r_scope.frames.as_u64() > 0, "Oscilloscope produced samples");
    let r_track = consumer.read(h_track, &mut stereo_buf).unwrap();
    assert!(r_track.frames.as_u64() > 0, "TrackChannel produced samples");
    let r_master = consumer.read(h_master, &mut stereo_buf).unwrap();
    assert!(r_master.frames.as_u64() > 0, "MasterBus produced samples");
    let r_meter = consumer.read(h_meter, &mut stereo_buf).unwrap();
    assert!(
        r_meter.frames.as_u64() > 0,
        "Decimated LevelMeter produced frames"
    );

    // Verify seamless telemetry handoff across a running structural edit!
    // Remove `spec_id` from master effects so `h_master` survives while `_h_spec` ends.
    let mut edited = candidate;
    edited.master.effect_order.retain(|id| *id != spec_id);
    edited.master.effects.nodes.retain(|n| n.id != spec_id);
    let edited_snapshot = snapshot_from_candidate(edited, assets);
    let compiled = PreparedArrangementProgram::compile(&edited_snapshot, rate).unwrap();
    assert!(
        compiled
            .observation()
            .resolve(&ObservationTarget::MasterBus { bus: master_id })
            .is_some()
    );

    let attempt = playback
        .replace_running(&edited_snapshot, &BTreeMap::new())
        .unwrap();
    assert_eq!(attempt, ReplaceAttempt::Queued);

    let mut installed = false;
    let mut chunk = vec![0.0_f32; 256 * 2];
    for _ in 0..8 {
        let progress = playback.render(&mut chunk, true).unwrap();
        if progress.replacement == Some(ReplacementStatus::Installed) {
            installed = true;
            break;
        }
    }
    assert!(installed, "running replacement should install cleanly");

    // Render post-swap audio and verify telemetry switched to the new plan seamlessly.
    let _ = playback.render(&mut chunk, true).unwrap();
    let new_plan_id = playback.plan().id();
    assert_ne!(new_plan_id, plan.id());

    let post_master = consumer.read(h_master, &mut stereo_buf).unwrap();
    assert_eq!(post_master.plan, new_plan_id);
    assert!(
        !post_master.ended,
        "MasterBus tap survived running plan swap"
    );
    assert!(post_master.frames.as_u64() > 0);

    let post_spec = consumer.read(_h_spec, &mut stereo_buf).unwrap();
    assert_eq!(post_spec.plan, new_plan_id);
    assert!(
        post_spec.ended,
        "removed SpectrumAnalyzer tap must report ended"
    );

    playback.stop().unwrap();
}

#[test]
fn audition_streams_observer_and_master_taps() {
    let (doc, assets) = decode_fixture();
    let snapshot = snapshot_from_candidate(doc.into_candidate(), assets);
    let inst_id = snapshot.document().data().instruments[0].id;
    let master_id = snapshot.document().data().master.id;
    let rate = DeviceSampleRate::DVD_QUALITY;

    let mut audition = Audition::prepare(
        &snapshot,
        inst_id,
        MidiNote::new(69).unwrap(),
        rate,
        CutoffControls::Available,
    )
    .unwrap();
    let master_slot = audition
        .observation()
        .resolve(&ObservationTarget::MasterBus { bus: master_id })
        .expect("Audition exposes MasterBus tap");
    let mut consumer = audition
        .enable_telemetry(TapCount::limit(4).unwrap())
        .unwrap();
    let plan = audition.plan().clone();
    let handle = consumer
        .subscribe(&plan, master_slot, Decimation::Raw)
        .unwrap();

    audition.press().unwrap();
    let mut pcm = vec![0.0_f32; 256 * 2];
    audition.render(&mut pcm).unwrap();
    audition.render(&mut pcm).unwrap();

    let mut tap_buf = vec![0.0_f32; 1024];
    let read = consumer.read(handle, &mut tap_buf).unwrap();
    assert!(read.frames.as_u64() >= 256);
    assert!(
        tap_buf[..read.frames.as_usize().unwrap() * 2]
            .iter()
            .any(|&s| s.abs() > 1e-4),
        "Audition MasterBus tap should carry audible samples"
    );
    audition.interrupt().unwrap();
}

// ============================================================================
// 2. DSP-exact verification of all 7 off-thread audio analyzers
// ============================================================================

#[test]
fn oscilloscope_triggers_with_subsample_alignment_and_respects_freeze() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let cfg = OscilloscopeConfig {
        sample_rate: sr,
        window_frames: 256,
        trigger: TriggerMode::RisingEdge(TriggerLevel::ZERO),
        hysteresis: 0.02,
        gain: DisplayGain::UNITY,
        initially_frozen: false,
    };
    let mut scope = OscilloscopeAnalyzer::new(cfg).unwrap();

    // Feed a phase-shifted 440 Hz sine wave.
    let signal = sine_mono(440.0, sr.as_u32(), 1024, 0.8, 1.23);
    scope.push_mono(&signal);
    let frame = scope.frame().clone();
    assert!(frame.triggered, "rising zero crossing should trigger");
    assert_eq!(frame.left.len(), 256);
    assert!(
        frame.left[0].abs() < 0.02,
        "sub-sample trigger alignment should place sample 0 at ~0.0, got {}",
        frame.left[0]
    );
    assert!(
        frame.left[1] > frame.left[0],
        "rising edge should ascend immediately after trigger"
    );

    // Freeze holds the captured frame even when silence arrives.
    scope.set_frozen(true);
    scope.push_mono(&vec![0.0; 1024]);
    assert_eq!(scope.frame().left, frame.left);
}

#[test]
fn spectrum_calibrates_0dbfs_tone_and_computes_exact_ab_delta() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let bin_freq = FftSize::N2048.bin_frequency_hz(sr, 43); // Exact bin ~1007.8 Hz
    let cfg = SpectrumConfig {
        sample_rate: sr,
        fft_size: FftSize::N2048,
        window: WindowFunction::BlackmanHarris,
        hop_size: 512,
        smoothing: SmoothingFactor::NONE,
        floor: DecibelFloor::STANDARD,
        gain: DisplayGain::UNITY,
        peak_decay_db_per_sec: 0.0,
    };
    let mut spec = SpectrumAnalyzer::new(cfg).unwrap();

    let full_scale = sine_mono(f64::from(bin_freq), sr.as_u32(), 4096, 1.0, 0.0);
    spec.push_mono(&full_scale);
    let peak_db = spec.magnitudes_db()[43];
    assert!(
        peak_db.abs() < 0.25,
        "0 dBFS bin-centered sine should read ~0.0 dBFS, got {peak_db:.3}"
    );
    // Blackman-Harris far sidelobe check.
    let far_bin_db = spec.magnitudes_db()[200];
    assert!(
        far_bin_db < -80.0,
        "Blackman-Harris sidelobe should stay < -80 dB, got {far_bin_db:.2}"
    );

    // Capture A/B reference, then feed a -6.02 dB (0.5 amplitude) tone and diff.
    let reference = spec.capture_reference();
    let half_scale = sine_mono(f64::from(bin_freq), sr.as_u32(), 4096, 0.5, 0.0);
    spec.push_mono(&half_scale);
    let mut delta = Vec::new();
    spec.diff_against(&reference, &mut delta).unwrap();
    let diff_at_peak = delta[43];
    assert!(
        (diff_at_peak - (-6.0206)).abs() < 0.15,
        "A/B delta for 0.5x amplitude must be ~-6.02 dB, got {diff_at_peak:.3}"
    );
    // Peak hold should retain the 0 dBFS peak since decay = 0.
    assert!(spec.peak_hold_db()[43].abs() < 0.25);
}

#[test]
fn spectrogram_tracks_frequency_sweep_and_incremental_slices() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let cfg = SpectrogramConfig::default_for(sr);
    let mut sg = SpectrogramAnalyzer::new(cfg).unwrap();

    let low = sine_mono(440.0, sr.as_u32(), 2048, 0.8, 0.0);
    sg.push_mono(&low);
    let rev1 = sg.slices_written();
    assert!(rev1 > 0);

    let high = sine_mono(3520.0, sr.as_u32(), 2048, 0.8, 0.0);
    sg.push_mono(&high);
    let rev2 = sg.slices_written();
    assert!(rev2 > rev1);

    let incremental: Vec<_> = sg.slices_since(rev1).collect();
    assert_eq!(incremental.len() as u64, rev2 - rev1);

    let argmax = |vals: &[f32]| -> usize {
        vals.iter()
            .enumerate()
            .max_by(|(_, a), (_, b)| a.total_cmp(b))
            .map_or(0, |(i, _)| i)
    };
    let low_bin = argmax(sg.slice(0).unwrap().magnitudes_db);
    let high_bin = argmax(sg.slice(sg.retained_slices() - 1).unwrap().magnitudes_db);
    assert!(
        high_bin > low_bin * 4,
        "peak bin should rise from {low_bin} to {high_bin}"
    );
}

#[test]
fn level_meter_measures_peak_rms_true_peak_and_bs1770_lufs() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let mut meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sr)).unwrap();

    // 1. Inter-sample peak detection: 4-sample period pattern [+0.707, +1.0, +1.0, -1.0, -1.0...]
    // Sample peak is 0.0 dBFS (1.0), while the band-limited reconstructed waveform peaks > +2 dBTP!
    let mut isp = Vec::with_capacity(1024 * 2);
    let pattern = [1.0_f32, 1.0, -1.0, -1.0];
    for i in 0..1024 {
        let s = pattern[i % 4];
        isp.push(s);
        isp.push(s);
    }
    meter.push_interleaved_stereo(&isp);
    let r_isp = meter.reading();
    assert!(r_isp.clipped[0] && r_isp.clipped[1]);
    assert!(
        r_isp.true_peak_db[0] > r_isp.peak_db[0] + 1.5,
        "4x true peak ({:.2} dBTP) must detect inter-sample overshoot above {:.2} dBFS",
        r_isp.true_peak_db[0],
        r_isp.peak_db[0]
    );

    // 2. ITU-R BS.1770 loudness calibration: stereo 1 kHz sine at -20 dBFS amplitude (0.1)
    // has exact RMS -23.01 dBFS per channel, summed stereo power = -20.0 dB -> ~ -20.0 LUFS!
    meter.reset();
    let amp = 0.1_f32; // -20 dBFS peak
    let tone = sine_stereo(1000.0, sr.as_u32(), sr.as_u32() as usize, amp, amp);
    meter.push_interleaved_stereo(&tone);
    let r = meter.reading();
    assert!(
        (r.peak_db[0] - (-20.0)).abs() < 0.1,
        "peak={}",
        r.peak_db[0]
    );
    assert!((r.rms_db[0] - (-23.01)).abs() < 0.15, "rms={}", r.rms_db[0]);
    assert!(
        (r.momentary_lufs - (-20.0)).abs() < 0.15,
        "momentary LUFS for -20 dBFS stereo 1 kHz sine should match BS.1770 (-20.00 ± 0.15), got {:.3}",
        r.momentary_lufs
    );
    assert!(
        (r.integrated_lufs - (-20.0)).abs() < 0.15,
        "integrated LUFS should match BS.1770 (-20.00 ± 0.15), got {:.3}",
        r.integrated_lufs
    );
}

#[test]
fn vectorscope_computes_correlation_width_balance_and_ms_axes() {
    let mut vs = VectorscopeAnalyzer::new(VectorscopeConfig::default()).unwrap();

    // Mono signal: correlation +1, width 0, balance 0, M/S points vertical (x == 0).
    let mono = sine_stereo(440.0, 48_000, 2048, 0.7, 0.7);
    vs.push_interleaved_stereo(&mono);
    let m = vs.metrics();
    assert!((m.correlation - 1.0).abs() < 1e-4);
    assert!(m.width < 1e-4);
    assert!(m.balance.abs() < 1e-4);
    let mut pts = Vec::new();
    vs.points(&mut pts);
    assert!(pts.iter().all(|p| p.x.abs() < 1e-5));

    // Anti-phase signal: correlation -1, width 1, M/S points horizontal (y == 0).
    vs.reset();
    let anti = sine_stereo(440.0, 48_000, 2048, 0.7, -0.7);
    vs.push_interleaved_stereo(&anti);
    let m = vs.metrics();
    assert!((m.correlation - (-1.0)).abs() < 1e-4);
    assert!((m.width - 1.0).abs() < 1e-4);
    vs.points(&mut pts);
    assert!(pts.iter().all(|p| p.y.abs() < 1e-5));

    // Hard-left signal: balance -1.
    vs.reset();
    let left = sine_stereo(440.0, 48_000, 2048, 0.8, 0.0);
    vs.push_interleaved_stereo(&left);
    assert!((vs.metrics().balance - (-1.0)).abs() < 1e-4);
}

#[test]
fn yin_tuner_tracks_exact_pitch_cents_and_silence() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let mut tuner = TunerAnalyzer::new(TunerConfig::default_for(sr)).unwrap();

    // Pure A4 (440.0 Hz).
    let a4 = sine_mono(440.0, sr.as_u32(), 4096, 0.5, 0.0);
    tuner.push_mono(&a4);
    let est = tuner.estimate().expect("A4 should lock");
    assert_eq!(est.midi_note, MidiNote::new(69).unwrap());
    assert_eq!(est.note_name(), "A4");
    assert!(
        (est.frequency.as_f32() - 440.0).abs() < 0.3,
        "A4 freq={}",
        est.frequency
    );
    assert!(est.cents.abs() < 1.5, "A4 cents={}", est.cents);
    assert!(est.confidence > 0.95);

    // Detuned C4 (+25 cents).
    tuner.reset();
    let c4_sharp = 261.625_565 * 2.0_f64.powf(25.0 / 1200.0);
    let sig = sine_mono(c4_sharp, sr.as_u32(), 4096, 0.5, 0.0);
    tuner.push_mono(&sig);
    let est2 = tuner.estimate().expect("detuned C4 should lock");
    assert_eq!(est2.note_name(), "C4");
    assert!(
        (est2.cents - 25.0).abs() < 2.0,
        "expected +25 cents, got {}",
        est2.cents
    );

    // Silence clears estimate.
    tuner.push_mono(&vec![0.0; 4096]);
    assert!(tuner.estimate().is_none());
}

#[test]
fn waveform_mipmap_preserves_isolated_transient_across_coarse_zoom() {
    let mut pcm = vec![0.0_f32; 100_000];
    pcm[50_000] = 0.95;
    pcm[50_001] = -0.85;
    let mipmap = WaveformMipmap::build(&pcm, 1).unwrap();
    assert!(mipmap.level_count() > 5);

    let mut buckets = Vec::new();
    mipmap
        .query_range(0, 0, 100_000, 100, &mut buckets)
        .unwrap();
    assert_eq!(buckets.len(), 100);
    assert!((buckets[50].max - 0.95).abs() < 1e-5);
    assert!((buckets[50].min - (-0.85)).abs() < 1e-5);
    assert_eq!(buckets[10].max, 0.0);

    // Invalid channel fails explicitly.
    assert!(matches!(
        mipmap.query_range(1, 0, 100, 10, &mut buckets),
        Err(AnalysisError::OutOfDomain { field: "channel" })
    ));
}

// ============================================================================
// 3. Renderer-agnostic 2D visualization runtime & SVG determinism
// ============================================================================

#[test]
fn viz_scales_roundtrip_and_all_scene_builders_emit_valid_deterministic_svg() {
    let freq = LogFrequencyScale::audio_default();
    let n440 = freq.hz_to_norm(440.0);
    assert!((freq.norm_to_hz(n440) - 440.0).abs() < 0.05);
    assert!(freq.format_readout(n440).contains("A4"));

    let db = DecibelScale::SPECTRUM;
    let n24 = db.db_to_norm(-24.0);
    assert!((db.norm_to_db(n24) - (-24.0)).abs() < 1e-3);

    let ts = TimeScale::new(0.0, 20.0, TimeUnit::Milliseconds).unwrap();
    assert!((ts.norm_to_time(ts.time_to_norm(12.5)) - 12.5).abs() < 1e-4);

    let sr = DeviceSampleRate::DVD_QUALITY;
    let sig_stereo = sine_stereo(440.0, sr.as_u32(), 4096, 0.7, 0.5);
    let sig_mono = sine_mono(440.0, sr.as_u32(), 4096, 0.7, 0.0);

    let mut scene = VizScene::default();
    let assert_valid_svg = |s: &VizScene, label: &str| {
        assert!(!s.primitives.is_empty(), "{label} emitted empty scene");
        let svg_a = s.to_svg(640, 360);
        let svg_b = s.to_svg(640, 360);
        assert_eq!(svg_a, svg_b, "{label} SVG must be deterministic");
        assert!(svg_a.starts_with("<svg ") && svg_a.ends_with("</svg>\n"));
        assert!(
            !svg_a.contains("NaN") && !svg_a.contains("inf"),
            "{label} non-finite SVG"
        );
    };

    // 1. Oscilloscope scene
    let mut scope = OscilloscopeAnalyzer::new(OscilloscopeConfig::default_for(sr)).unwrap();
    scope.push_interleaved_stereo(&sig_stereo);
    build_oscilloscope_scene(
        scope.frame(),
        &OscilloscopeViewSpec {
            trigger_overlay: Some(TriggerMode::RisingEdge(TriggerLevel::ZERO)),
            ..OscilloscopeViewSpec::default()
        },
        &mut scene,
    );
    assert_valid_svg(&scene, "oscilloscope");

    // 2. Spectrum (Magnitude + A/B Delta)
    let mut spec = SpectrumAnalyzer::new(SpectrumConfig::default_for(sr)).unwrap();
    spec.push_mono(&sig_mono);
    let reference = spec.capture_reference();
    build_spectrum_scene(
        &spec,
        Some(&reference),
        &SpectrumViewSpec::default(),
        &mut scene,
    );
    assert_valid_svg(&scene, "spectrum_magnitude");

    build_spectrum_scene(
        &spec,
        Some(&reference),
        &SpectrumViewSpec {
            mode: SpectrumViewMode::Delta,
            ..SpectrumViewSpec::default()
        },
        &mut scene,
    );
    assert_valid_svg(&scene, "spectrum_delta");

    // 3. Spectrogram
    let mut sg = SpectrogramAnalyzer::new(SpectrogramConfig::default_for(sr)).unwrap();
    sg.push_mono(&sig_mono);
    build_spectrogram_scene(&sg, &SpectrogramViewSpec::default(), &mut scene);
    assert!(
        scene
            .primitives
            .iter()
            .any(|p| matches!(p, VizPrimitive::Heatmap2D { width, height, .. } if *width > 0 && *height == 64))
    );
    assert_valid_svg(&scene, "spectrogram");

    // 4. Level meter
    let mut meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sr)).unwrap();
    meter.push_interleaved_stereo(&sig_stereo);
    build_level_meter_scene(&meter.reading(), &LevelMeterViewSpec::default(), &mut scene);
    assert_valid_svg(&scene, "level_meter");

    // 5. Vectorscope
    let mut vs = VectorscopeAnalyzer::new(VectorscopeConfig::default()).unwrap();
    vs.push_interleaved_stereo(&sig_stereo);
    build_vectorscope_scene(&vs, &VectorscopeViewSpec::default(), &mut scene);
    assert_valid_svg(&scene, "vectorscope");

    // 6. Tuner
    let mut tuner = TunerAnalyzer::new(TunerConfig::default_for(sr)).unwrap();
    tuner.push_mono(&sig_mono);
    build_tuner_scene(tuner.estimate(), &mut scene);
    assert_valid_svg(&scene, "tuner");

    // 7. Waveform overview
    let mipmap = WaveformMipmap::build(&sig_mono, 1).unwrap();
    build_waveform_overview_scene(
        &mipmap,
        &WaveformViewSpec {
            channel: WaveformChannel::LEFT,
            start_frame: WaveformFrame::ZERO,
            end_frame: WaveformFrame::new(sig_mono.len()),
            target_buckets: WaveformBucketCount::new(128).unwrap(),
            playhead_frame: Some(WaveformFrame::new(1024)),
            loop_range: Some((WaveformFrame::new(512), WaveformFrame::new(2048))),
        },
        &mut scene,
    );
    assert_valid_svg(&scene, "waveform_overview");

    // 8. Generic filter/ADSR response curve
    let curve = vec![
        ResponseCurvePoint {
            x_domain: 20.0,
            y_domain: 0.0,
        },
        ResponseCurvePoint {
            x_domain: 1000.0,
            y_domain: -3.0,
        },
        ResponseCurvePoint {
            x_domain: 10_000.0,
            y_domain: -24.0,
        },
    ];
    build_response_curve_scene(
        "Filter Response",
        &curve,
        &ResponseCurveSpec {
            x_scale: AxisScale::LogFrequency(LogFrequencyScale::audio_default()),
            y_scale: AxisScale::Decibel(DecibelScale::SPECTRUM),
            fill_under_curve: true,
        },
        &mut scene,
    );
    assert_valid_svg(&scene, "response_curve");
    assert_eq!(LinearScale::BIPOLAR.domain_to_norm(0.0), 0.5);
}

#[test]
fn stereo_output_resolves_as_voice_observer_and_channel_remap_survives_track_removal() {
    let (doc, assets) = decode_fixture();
    let base_candidate = doc.into_candidate();
    let rate = DeviceSampleRate::DVD_QUALITY;

    let inst = &base_candidate.instruments[0];
    let channel_id = inst.channel.id;
    let stereo_out_node = inst
        .patch
        .graph
        .nodes
        .iter()
        .find(|n| matches!(n.definition, NodeDefinition::StereoOutput(_)))
        .expect("fixture has StereoOutput")
        .id;

    let snap_a = snapshot_from_candidate(base_candidate.clone(), assets.clone());
    let prog_a = PreparedArrangementProgram::compile(&snap_a, rate).unwrap();

    // 1. StereoOutput resolves as VoiceObserverNode for voice 0.
    let voice_obs = prog_a
        .observation()
        .resolve(&ObservationTarget::VoiceObserverNode {
            node: stereo_out_node,
            instance: synth_engine_v2::plan::VoiceInstanceIndex::FIRST,
        });
    let voice_out = prog_a
        .observation()
        .resolve(&ObservationTarget::InstrumentVoiceOutput {
            instrument: inst.id,
            instance: synth_engine_v2::plan::VoiceInstanceIndex::FIRST,
        });
    assert!(
        voice_obs.is_some(),
        "StereoOutput must resolve as VoiceObserverNode"
    );
    assert_eq!(voice_obs, voice_out);

    // 2. Replacing the track with a new TrackId while keeping the same InstrumentChannel must
    // STILL remap the channel's TapSlot via its canonical InstrumentChannel owner (not the
    // TrackChannel alias)!
    let mut edited = base_candidate;
    let authority = AllocationAuthority::open(edited.allocation.clone());
    let mut batch = authority.begin();
    let new_track_id: synth_project_v2::identity::TrackId = batch.allocate().unwrap();
    edited.allocation = batch.candidate_snapshot(&authority).unwrap();
    let old_track_id = edited.tracks[0].id();
    if let synth_project_v2::document::Track::Instrument(track) = &mut edited.tracks[0] {
        track.id = new_track_id;
    }
    for placement in &mut edited.placements {
        match placement {
            synth_project_v2::timeline::Placement::Pattern(p) if p.track == old_track_id => {
                p.track = new_track_id;
            }
            synth_project_v2::timeline::Placement::Automation(p) if p.track == old_track_id => {
                p.track = new_track_id;
            }
            _ => {}
        }
    }
    let snap_b = snapshot_from_candidate(edited, assets);
    let prog_b = PreparedArrangementProgram::compile(&snap_b, rate).unwrap();

    let ch_slot_a = prog_a
        .observation()
        .resolve(&ObservationTarget::InstrumentChannel {
            channel: channel_id,
        })
        .expect("channel slot in plan A");
    let ch_slot_b = prog_b
        .observation()
        .resolve(&ObservationTarget::InstrumentChannel {
            channel: channel_id,
        })
        .expect("channel slot in plan B");
    assert!(
        prog_a
            .observation()
            .resolve(&ObservationTarget::TrackChannel {
                track: old_track_id
            })
            .is_some()
    );
    assert!(
        prog_b
            .observation()
            .resolve(&ObservationTarget::TrackChannel {
                track: old_track_id
            })
            .is_none()
    );

    assert_eq!(
        prog_a
            .observation()
            .remap_slot(ch_slot_a, prog_b.observation()),
        Some(ch_slot_b),
        "channel tap remap must follow canonical InstrumentChannel identity, not TrackChannel alias"
    );
}

#[test]
fn waveform_mipmap_excludes_out_of_range_spikes_and_computes_exact_weighted_rms() {
    // 1. Partial-boundary isolation: full-scale spike at frame 0 must NOT leak into [1, 16).
    let mut pcm = vec![0.0_f32; 64];
    pcm[0] = 1.0;
    pcm[16] = -1.0;
    let mipmap = WaveformMipmap::build(&pcm, 1).unwrap();
    let mut buckets = Vec::new();
    mipmap.query_range(0, 1, 16, 1, &mut buckets).unwrap();
    assert_eq!(buckets.len(), 1);
    assert_eq!(buckets[0].min, 0.0);
    assert_eq!(buckets[0].max, 0.0);
    assert_eq!(buckets[0].rms, 0.0);

    // 2. Exact frame-weighted RMS across unequal tail bucket:
    // 16 silent frames followed by 1 full-scale frame -> exact RMS = sqrt(1 / 17).
    let mut weighted = vec![0.0_f32; 17];
    weighted[16] = 1.0;
    let mipmap_w = WaveformMipmap::build(&weighted, 1).unwrap();
    mipmap_w.query_range(0, 0, 17, 1, &mut buckets).unwrap();
    let expected_rms = (1.0_f32 / 17.0_f32).sqrt();
    assert!(
        (buckets[0].rms - expected_rms).abs() < 1e-5,
        "expected exact frame-weighted RMS {expected_rms:.6}, got {:.6}",
        buckets[0].rms
    );
}

#[test]
fn level_meter_integrated_lufs_histogram_updates_continuously_without_freezing() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let mut meter = LevelMeterAnalyzer::new(LevelMeterConfig::default_for(sr)).unwrap();

    // Feed 1 second of -26 dBFS stereo 1 kHz sine (~ -26 LUFS).
    let quiet = sine_stereo(1000.0, sr.as_u32(), sr.as_u32() as usize, 0.05, 0.05);
    meter.push_interleaved_stereo(&quiet);
    let lufs_quiet = meter.reading().integrated_lufs;
    assert!(
        (lufs_quiet - (-26.0)).abs() < 1.0,
        "initial integrated LUFS should be ~-26.0, got {lufs_quiet:.2}"
    );

    // Feed 2 seconds of -10 dBFS stereo 1 kHz sine (~ -10 LUFS).
    // With two-stage BS.1770 gating (-10 LU relative gate), the quiet -26 LUFS blocks are
    // gated out once the ungated mean rises above -16 LUFS, so integrated LUFS converges near -10!
    let loud = sine_stereo(
        1000.0,
        sr.as_u32(),
        2 * sr.as_u32() as usize,
        0.3162,
        0.3162,
    );
    meter.push_interleaved_stereo(&loud);
    let lufs_loud = meter.reading().integrated_lufs;
    assert!(
        (lufs_loud - (-10.0)).abs() < 1.0,
        "integrated LUFS should converge to ~-10.0 after loud passage gates quiet blocks, got {lufs_loud:.2}"
    );
}

#[test]
fn spectrum_gain_preserves_digital_silence_floor_and_rejects_mismatched_reference_rate() {
    let sr_48 = DeviceSampleRate::DVD_QUALITY;
    let sr_44 = DeviceSampleRate::CD_QUALITY;
    let cfg = SpectrumConfig {
        sample_rate: sr_48,
        fft_size: FftSize::N2048,
        window: WindowFunction::Hann,
        hop_size: 512,
        smoothing: SmoothingFactor::NONE,
        floor: DecibelFloor::STANDARD, // -120 dBFS
        gain: DisplayGain::new(10.0).unwrap(),
        peak_decay_db_per_sec: 0.0,
    };
    let mut spec_48 = SpectrumAnalyzer::new(cfg).unwrap();
    spec_48.push_mono(&vec![0.0; 4096]);
    for &db in spec_48.magnitudes_db() {
        assert!(
            (db - DecibelFloor::STANDARD.as_f32()).abs() < 1e-4,
            "digital silence must remain at floor (-120 dBFS) even with 10x gain, got {db}"
        );
    }

    // Reference captured at 44.1 kHz with same FFT size must NOT render onto a 48 kHz scene.
    let mut spec_44 = SpectrumAnalyzer::new(SpectrumConfig::default_for(sr_44)).unwrap();
    spec_44.push_mono(&sine_mono(1000.0, sr_44.as_u32(), 4096, 0.5, 0.0));
    let ref_44 = spec_44.capture_reference();

    let mut scene = VizScene::default();
    build_spectrum_scene(
        &spec_48,
        Some(&ref_44),
        &SpectrumViewSpec::default(),
        &mut scene,
    );
    assert!(
        !scene.primitives.iter().any(|p| matches!(
            p,
            VizPrimitive::Polyline {
                role: synth_native_render::viz::VizRole::ReferenceTrace,
                ..
            }
        )),
        "incompatible sample-rate reference trace must not be plotted on live frequency axis"
    );
}

#[test]
fn level_meter_peak_hold_timing_is_independent_of_chunk_size() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    let total_frames = sr.as_u32() as usize * 3; // 3.0 seconds total
    let mut signal = vec![0.0_f32; total_frames];
    signal[0] = 1.0; // 0 dBFS impulse at frame 0, followed by 3.0s silence.

    let cfg = LevelMeterConfig::default_for(sr); // 1.5s hold, 18 dB/s decay
    let mut single_chunk = LevelMeterAnalyzer::new(cfg).unwrap();
    single_chunk.push_mono(&signal);

    let mut small_chunks = LevelMeterAnalyzer::new(cfg).unwrap();
    for chunk in signal.chunks(128) {
        small_chunks.push_mono(chunk);
    }

    let hold_single = single_chunk.reading().peak_hold_db[0];
    let hold_small = small_chunks.reading().peak_hold_db[0];
    assert!(
        (hold_single - hold_small).abs() < 1e-3,
        "peak-hold must be chunk-size independent: single={hold_single:.3} vs small={hold_small:.3}"
    );
    // After 1.5s hold + 1.5s decay at 18 dB/s, peak hold should sit at ~ -27.0 dBFS.
    assert!(
        (hold_single - (-27.0)).abs() < 0.2,
        "expected ~-27.0 dBFS after 1.5s hold + 1.5s decay, got {hold_single:.3}"
    );
}

#[test]
fn oscilloscope_triggers_at_exact_window_plus_one_and_spectrogram_revision_invalidates() {
    let sr = DeviceSampleRate::DVD_QUALITY;
    // 1. Oscilloscope with exactly `window_frames + 1` samples triggers on sample 0 -> 1 crossing.
    let cfg = OscilloscopeConfig {
        sample_rate: sr,
        window_frames: 16,
        trigger: TriggerMode::RisingEdge(TriggerLevel::ZERO),
        hysteresis: 0.0,
        gain: DisplayGain::UNITY,
        initially_frozen: false,
    };
    let mut scope = OscilloscopeAnalyzer::new(cfg).unwrap();
    let mut exact = vec![0.5_f32; 17];
    exact[0] = -0.5;
    scope.push_mono(&exact);
    assert!(
        scope.frame().triggered,
        "trigger at max_start = 0 must fire when exactly window_frames + 1 samples are present"
    );

    // 2. Spectrogram heatmap revision changes on view-mapping changes and after reset().
    let mut sg = SpectrogramAnalyzer::new(SpectrogramConfig::default_for(sr)).unwrap();
    let tone = sine_mono(1000.0, sr.as_u32(), 2048, 0.5, 0.0);
    sg.push_mono(&tone);

    let extract_rev = |scene: &VizScene| -> u64 {
        scene
            .primitives
            .iter()
            .find_map(|p| match p {
                VizPrimitive::Heatmap2D { revision, .. } => Some(*revision),
                _ => None,
            })
            .expect("heatmap primitive")
    };

    let mut scene = VizScene::default();
    let default_spec = SpectrogramViewSpec::default();
    build_spectrogram_scene(&sg, &default_spec, &mut scene);
    let rev_initial = extract_rev(&scene);

    // Zoomed frequency scale must produce a distinct revision.
    let zoomed_spec = SpectrogramViewSpec {
        freq_scale: LogFrequencyScale::new(100.0, 4000.0).unwrap(),
        vertical_rows: SpectrogramRows::DEFAULT,
    };
    build_spectrogram_scene(&sg, &zoomed_spec, &mut scene);
    let rev_zoomed = extract_rev(&scene);
    assert_ne!(rev_initial, rev_zoomed);

    // Different vertical resolution must produce a distinct revision; out-of-range refused.
    assert!(matches!(
        SpectrogramRows::new(0),
        Err(VizError::OutOfRange {
            field: "vertical_rows",
            ..
        })
    ));
    assert!(matches!(
        SpectrogramRows::new(10_000),
        Err(VizError::OutOfRange {
            field: "vertical_rows",
            ..
        })
    ));
    let tall_spec = SpectrogramViewSpec {
        vertical_rows: SpectrogramRows::new(128).unwrap(),
        ..default_spec
    };
    build_spectrogram_scene(&sg, &tall_spec, &mut scene);
    let rev_tall = extract_rev(&scene);
    assert_ne!(rev_initial, rev_tall);

    // Separate analyzer instance with identical settings/slice count gets a distinct revision.
    let mut sg_other = SpectrogramAnalyzer::new(SpectrogramConfig::default_for(sr)).unwrap();
    sg_other.push_mono(&vec![0.0; 2048]);
    build_spectrogram_scene(&sg_other, &default_spec, &mut scene);
    let rev_other = extract_rev(&scene);
    assert_ne!(rev_initial, rev_other);

    // Reset + identical slice count must produce a distinct revision from before reset.
    sg.reset();
    sg.push_mono(&tone);
    build_spectrogram_scene(&sg, &default_spec, &mut scene);
    let rev_post_reset = extract_rev(&scene);
    assert_ne!(rev_initial, rev_post_reset);

    // 3. WaveformMipmap hierarchical O(log N) query on unaligned range matches exact brute force.
    let len = 100_000usize;
    let pcm: Vec<f32> = (0..len)
        .map(|i| ((i as f64 * 0.037).sin() * 0.6) as f32)
        .collect();
    let mipmap = WaveformMipmap::build(&pcm, 1).unwrap();
    let mut got = Vec::new();
    mipmap.query_range(0, 1, len - 1, 7, &mut got).unwrap();
    assert_eq!(got.len(), 7);
    let span = (len - 1) - 1;
    for (b, bucket) in got.iter().enumerate() {
        let f0 = 1 + (span * b) / 7;
        let f1 = (1 + (span * (b + 1)) / 7).max(f0 + 1).min(len - 1);
        let mut min = f32::INFINITY;
        let mut max = f32::NEG_INFINITY;
        let mut sum_sq = 0.0_f64;
        for &s in &pcm[f0..f1] {
            min = min.min(s);
            max = max.max(s);
            sum_sq += f64::from(s) * f64::from(s);
        }
        let rms = (sum_sq / (f1 - f0) as f64).sqrt() as f32;
        assert!((bucket.min - min).abs() < 1e-6);
        assert!((bucket.max - max).abs() < 1e-6);
        assert!((bucket.rms - rms).abs() < 1e-5);
    }
}

#[test]
fn stopping_observed_arrangement_mid_crossfade_succeeds_and_advertises_successor_during_fade() {
    let (doc, assets) = decode_fixture();
    let master_id = doc.data().master.id;
    let snap_a = snapshot_from_candidate(doc.clone().into_candidate(), assets.clone());
    let rate = DeviceSampleRate::DVD_QUALITY;

    let mut playback = ArrangementPlayback::prepare(&snap_a, rate).unwrap();
    let plan_a_id = playback.plan().id();
    let master_slot_a = playback
        .observation()
        .resolve(&ObservationTarget::MasterBus { bus: master_id })
        .unwrap();
    let mut consumer = playback
        .enable_telemetry(TapCount::limit(4).unwrap())
        .unwrap();
    let h_master = consumer
        .subscribe(playback.plan(), master_slot_a, Decimation::Raw)
        .unwrap();

    // Prime playback, then queue a running replacement with an added master observer node.
    let mut chunk = vec![0.0_f32; 128 * 2];
    let _ = playback.render(&mut chunk, true).unwrap();

    let mut edited = doc.into_candidate();
    let authority = AllocationAuthority::open(edited.allocation.clone());
    let mut batch = authority.begin();
    let meter_id: NodeId = batch.allocate().unwrap();
    edited.allocation = batch.candidate_snapshot(&authority).unwrap();
    edited.master.effects.nodes.push(GraphNode {
        id: meter_id,
        description: "added meter".to_owned(),
        definition: NodeDefinition::LevelMeter(LevelMeterDefinition {
            peak_hold: sec(1.0),
        }),
    });
    edited.master.effect_order.push(meter_id);
    let snap_b = snapshot_from_candidate(edited, assets);

    assert_eq!(
        playback.replace_running(&snap_b, &BTreeMap::new()).unwrap(),
        ReplaceAttempt::Queued
    );

    // Render tiny 16-frame slices until the crossfade has started (plan switches to successor)
    // but NOT yet completed (< 64 frames into the fade).
    let mut small = vec![0.0_f32; 16 * 2];
    let mut caught_mid_fade = false;
    for _ in 0..32 {
        let progress = playback.render(&mut small, true).unwrap();
        if progress.replacement.is_none() && playback.plan().id() != plan_a_id {
            caught_mid_fade = true;
            // During the fade, `plan()` and `observation()` must expose the successor plan
            // so subscribing to the newly added observer node succeeds immediately!
            let new_meter_slot = playback
                .observation()
                .resolve(&ObservationTarget::ObserverNode { node: meter_id })
                .expect("successor observation map must be active during fade");
            let h_new = consumer
                .subscribe(playback.plan(), new_meter_slot, Decimation::Raw)
                .expect("subscribing to successor during fade must not fail with ForeignPlan");
            assert!(consumer.unsubscribe(h_new));
            break;
        }
    }
    assert!(
        caught_mid_fade,
        "should observe active crossfade before completion with 16-frame renders"
    );

    // Stopping partway through the observed crossfade must succeed cleanly and end telemetry!
    playback
        .stop()
        .expect("orderly stop() partway through observed crossfade must succeed");
    let mut buf = vec![0.0_f32; 256];
    let read = consumer.read(h_master, &mut buf).unwrap();
    assert!(read.ended, "stopping playback must mark telemetry ended");
}

#[test]
fn namespace_fences_remap_cloned_spectrogram_gets_fresh_id_flush_no_decay_and_freerun_exact_window()
{
    let sr = DeviceSampleRate::DVD_QUALITY;

    // 1. Cross-namespace remap refusal: two projects with identical local IDs but different
    // ProjectNamespace MUST NOT remap taps across each other.
    let (doc, assets) = decode_fixture();
    let cand_a = doc.into_candidate();
    let mut cand_b = cand_a.clone();
    let other_ns = synth_project_v2::identity::ProjectNamespace::from_bytes([0x5A; 16]);
    let other_authority =
        AllocationAuthority::open(synth_project_v2::identity::AllocationState::new(other_ns));
    let mut other_batch = other_authority.begin();
    for _ in 0..cand_a.allocation.high_water().as_u64() {
        let _: NodeId = other_batch.allocate().unwrap();
    }
    cand_b.allocation = other_batch.candidate_snapshot(&other_authority).unwrap();
    let snap_a = snapshot_from_candidate(cand_a, assets.clone());
    let snap_b = snapshot_from_candidate(cand_b, assets);
    let prog_a = PreparedArrangementProgram::compile(&snap_a, sr).unwrap();
    let prog_b = PreparedArrangementProgram::compile(&snap_b, sr).unwrap();
    let master_id = snap_a.document().data().master.id;
    let slot_a = prog_a
        .observation()
        .resolve(&ObservationTarget::MasterBus { bus: master_id })
        .unwrap();
    assert_eq!(
        prog_a
            .observation()
            .remap_slot(slot_a, prog_b.observation()),
        None,
        "remap_slot must refuse remapping across distinct ProjectNamespaces (ADR-0084)"
    );

    // 2. Cloned SpectrogramAnalyzer gets a distinct instance_id and heatmap revision.
    let mut sg = SpectrogramAnalyzer::new(SpectrogramConfig::default_for(sr)).unwrap();
    sg.push_mono(&sine_mono(1000.0, sr.as_u32(), 2048, 0.5, 0.0));
    let sg_clone = sg.clone();
    assert_ne!(sg.instance_id(), sg_clone.instance_id());
    let mut scene_a = VizScene::default();
    let mut scene_b = VizScene::default();
    build_spectrogram_scene(&sg, &SpectrogramViewSpec::default(), &mut scene_a);
    build_spectrogram_scene(&sg_clone, &SpectrogramViewSpec::default(), &mut scene_b);
    let rev = |s: &VizScene| {
        s.primitives
            .iter()
            .find_map(|p| match p {
                VizPrimitive::Heatmap2D { revision, .. } => Some(*revision),
                _ => None,
            })
            .unwrap()
    };
    assert_ne!(rev(&scene_a), rev(&scene_b));

    // 3. Repeated SpectrumAnalyzer::flush() with 0 new frames causes zero peak decay.
    let bin_freq = FftSize::N2048.bin_frequency_hz(sr, 43);
    let mut spec = SpectrumAnalyzer::new(SpectrumConfig {
        sample_rate: sr,
        fft_size: FftSize::N2048,
        window: WindowFunction::Hann,
        hop_size: 512,
        smoothing: SmoothingFactor::NONE,
        floor: DecibelFloor::STANDARD,
        gain: DisplayGain::UNITY,
        peak_decay_db_per_sec: 24.0,
    })
    .unwrap();
    spec.push_mono(&sine_mono(f64::from(bin_freq), sr.as_u32(), 2048, 1.0, 0.0));
    let peak_before = spec.peak_hold_db()[43];
    for _ in 0..10 {
        spec.flush();
    }
    assert!(
        (spec.peak_hold_db()[43] - peak_before).abs() < 1e-5,
        "flushing without advancing audio frames must not decay peak hold"
    );

    // 4. Free-running oscilloscope displays complete window immediately at `window_frames`.
    let mut free_scope = OscilloscopeAnalyzer::new(OscilloscopeConfig {
        sample_rate: sr,
        window_frames: 16,
        trigger: TriggerMode::FreeRun,
        hysteresis: 0.0,
        gain: DisplayGain::UNITY,
        initially_frozen: false,
    })
    .unwrap();
    let samples = vec![0.42_f32; 16];
    free_scope.push_mono(&samples);
    assert_eq!(free_scope.frame().left, samples);

    // 5. Oscilloscope trigger marker applies frame display gain.
    let trig = TriggerMode::RisingEdge(TriggerLevel::new(0.25).unwrap());
    let mut gained_scope = OscilloscopeAnalyzer::new(OscilloscopeConfig {
        sample_rate: sr,
        window_frames: 16,
        trigger: trig,
        hysteresis: 0.0,
        gain: DisplayGain::new(2.0).unwrap(),
        initially_frozen: false,
    })
    .unwrap();
    let mut ramp = vec![0.4_f32; 17];
    ramp[0] = 0.0;
    gained_scope.push_mono(&ramp);
    let mut scope_scene = VizScene::default();
    build_oscilloscope_scene(
        gained_scope.frame(),
        &OscilloscopeViewSpec {
            trigger_overlay: Some(trig),
            ..OscilloscopeViewSpec::default()
        },
        &mut scope_scene,
    );
    let trig_y = scope_scene
        .primitives
        .iter()
        .find_map(|p| match p {
            VizPrimitive::MarkerLine {
                horizontal: true,
                pos,
                role: synth_native_render::viz::VizRole::MarkerTrigger,
                ..
            } => Some(*pos),
            _ => None,
        })
        .expect("trigger marker line");
    // Level 0.25 * gain 2.0 = +0.5 on [-1, +1] -> norm 0.75 -> y = 1.0 - 0.75 = 0.25!
    assert!(
        (trig_y - 0.25).abs() < 1e-4,
        "expected gain-scaled trigger marker at y=0.25, got {trig_y}"
    );

    // 6. Waveform overview past recording end aligns buckets with playhead and bounds query size.
    let pcm_short = vec![0.5_f32; 1000];
    let mm = WaveformMipmap::build(&pcm_short, 1).unwrap();
    let mut dummy = Vec::new();
    assert!(matches!(
        mm.query_range(0, 0, 1000, usize::MAX, &mut dummy),
        Err(AnalysisError::InvalidSize {
            field: "target_buckets"
        })
    ));
    let mut wf_scene = VizScene::default();
    assert!(matches!(
        WaveformBucketCount::new(1),
        Err(VizError::OutOfRange {
            field: "target_buckets",
            ..
        })
    ));
    build_waveform_overview_scene(
        &mm,
        &WaveformViewSpec {
            channel: WaveformChannel::LEFT,
            start_frame: WaveformFrame::ZERO,
            end_frame: WaveformFrame::new(2000),
            target_buckets: WaveformBucketCount::new(64).unwrap(),
            playhead_frame: Some(WaveformFrame::new(1000)),
            loop_range: None,
        },
        &mut wf_scene,
    );
    let max_x = wf_scene
        .primitives
        .iter()
        .find_map(|p| match p {
            VizPrimitive::MinMaxBand { xs, .. } => xs.last().copied(),
            _ => None,
        })
        .expect("waveform band");
    assert!(
        (max_x - 0.5).abs() < 1e-4,
        "1000-frame waveform in [0..2000) viewport must end at x=0.5, got {max_x}"
    );

    // 7. Spectrogram rows above Nyquist remain 0.0, and narrow-band tones between row centers
    // (bin 210 = 9843.75 Hz at 48 kHz / 1024 FFT / 64 rows) are preserved via max-pooling.
    let sr_low = DeviceSampleRate::new(32_000).unwrap(); // Nyquist = 16 kHz
    let mut sg_low = SpectrogramAnalyzer::new(SpectrogramConfig::default_for(sr_low)).unwrap();
    // Feed a 15.5 kHz sine near Nyquist.
    sg_low.push_mono(&sine_mono(15_500.0, 32_000, 2048, 0.9, 0.0));
    let mut sg_scene = VizScene::default();
    build_spectrogram_scene(&sg_low, &SpectrogramViewSpec::default(), &mut sg_scene);
    let (width, values) = sg_scene
        .primitives
        .iter()
        .find_map(|p| match p {
            VizPrimitive::Heatmap2D { width, values, .. } => Some((*width, values)),
            _ => None,
        })
        .expect("heatmap");
    // Top row is 20 kHz > 16 kHz Nyquist -> must be strictly 0.0!
    assert!(
        values[..width].iter().all(|&v| v == 0.0),
        "spectrogram rows above Nyquist must stay empty (0.0)"
    );

    let mut sg_mid = SpectrogramAnalyzer::new(SpectrogramConfig::default_for(sr)).unwrap();
    let bin_210_hz = f64::from(FftSize::N1024.bin_frequency_hz(sr, 210));
    sg_mid.push_mono(&sine_mono(bin_210_hz, sr.as_u32(), 2048, 0.9, 0.0));
    build_spectrogram_scene(&sg_mid, &SpectrogramViewSpec::default(), &mut sg_scene);
    let max_cell = sg_scene
        .primitives
        .iter()
        .find_map(|p| match p {
            VizPrimitive::Heatmap2D { values, .. } => values.iter().copied().max_by(f32::total_cmp),
            _ => None,
        })
        .unwrap_or(0.0);
    assert!(
        max_cell > 0.9,
        "bin-210 tone between log-frequency row centers must not vanish, got max={max_cell}"
    );

    // 8. Tuner rejects pitches outside representable MIDI 0..=127 range instead of clamping,
    // and includes `max_lag` so narrow high-frequency bands (4000..4100 Hz at 48 kHz) lock.
    let mut high_tuner = TunerAnalyzer::new(TunerConfig {
        sample_rate: sr,
        min_frequency: synth_core_v2::Hertz::new(100.0).unwrap(),
        max_frequency: synth_core_v2::Hertz::new(10_000.0).unwrap(),
        reference_a4: synth_core_v2::Hertz::new(220.0).unwrap(),
        yin_threshold: 0.15,
        min_rms: 1e-3,
    })
    .unwrap();
    // 8 kHz relative to A4 = 220 Hz is MIDI ~131.2 > 127 -> must return None.
    high_tuner.push_mono(&sine_mono(8000.0, sr.as_u32(), 4096, 0.5, 0.0));
    assert!(
        high_tuner.estimate().is_none(),
        "pitch above MIDI 127 must be rejected rather than clamped"
    );

    let mut narrow_tuner = TunerAnalyzer::new(TunerConfig {
        sample_rate: sr,
        min_frequency: synth_core_v2::Hertz::new(4000.0).unwrap(),
        max_frequency: synth_core_v2::Hertz::new(4100.0).unwrap(),
        reference_a4: synth_core_v2::Hertz::A4,
        yin_threshold: 0.15,
        min_rms: 1e-3,
    })
    .unwrap();
    narrow_tuner.push_mono(&sine_mono(4050.0, sr.as_u32(), 512, 0.5, 0.0));
    let narrow_est = narrow_tuner
        .estimate()
        .expect("4050 Hz tone in [4000, 4100] Hz range must lock using max_lag");
    assert!(
        (narrow_est.frequency.as_f32() - 4050.0).abs() < 15.0,
        "expected ~4050 Hz, got {}",
        narrow_est.frequency
    );
}

// ============================================================================
// Slice 3: LiveObservationHub per-track / return / master metering & handoff
// ============================================================================

#[test]
fn live_observation_hub_meters_mixer_buses_deduplicates_aliases_survives_plan_swap_and_preserves_audio()
 {
    use synth_project_v2::document::{
        InstrumentTrack, ReturnBus, Track, TrackMetadata, TrackPerformanceMix, TrackSendBinding,
    };
    use synth_project_v2::graph::GraphDefinition;
    use synth_project_v2::identity::{BusId, GraphId, TrackId};
    use synth_project_v2::values::{Pan, ProjectColor};

    let (doc, assets) = decode_fixture();
    let mut candidate = doc.into_candidate();
    let authority = AllocationAuthority::open(candidate.allocation.clone());
    let mut batch = authority.begin();
    let second_track_id: TrackId = batch.allocate().unwrap();
    let return_bus_id: BusId = batch.allocate().unwrap();
    let return_graph_id: GraphId = batch.allocate().unwrap();
    candidate.allocation = batch.candidate_snapshot(&authority).unwrap();

    let inst_id = candidate.instruments[0].id;
    let first_track_id = candidate.tracks[0].id();
    let master_id = candidate.master.id;
    let track_color = ProjectColor::new([80, 140, 220, 255]);

    // Add a return bus and route a post-fader send from track 0 to it.
    candidate.returns.push(ReturnBus {
        id: return_bus_id,
        metadata: TrackMetadata {
            name: "Hall".to_owned(),
            description: String::new(),
            color: track_color,
        },
        mix: TrackPerformanceMix {
            volume: unit(0.8),
            pan: Pan::CENTER,
            mute: false,
        },
        effects: GraphDefinition {
            id: return_graph_id,
            nodes: Vec::new(),
            edges: Vec::new(),
            output: None,
        },
        effect_order: Vec::new(),
        sends: Vec::new(),
    });
    let send_binding = TrackSendBinding {
        target: return_bus_id,
        level: unit(0.5),
        pre_fader: false,
        enabled: true,
    };
    let shared_mix = if let Track::Instrument(it) = &mut candidate.tracks[0] {
        it.sends.push(send_binding.clone());
        it.mix.clone()
    } else {
        TrackPerformanceMix {
            volume: unit(1.0),
            pan: Pan::CENTER,
            mute: false,
        }
    };

    // Add a second instrument track aliased to the SAME instrument to verify TapSlot deduplication.
    candidate.tracks.push(Track::Instrument(InstrumentTrack {
        id: second_track_id,
        metadata: TrackMetadata {
            name: "Alias Track".to_owned(),
            description: String::new(),
            color: track_color,
        },
        instrument: Some(inst_id),
        mix: shared_mix,
        sends: vec![send_binding],
        automation: Vec::new(),
    }));

    let snap = snapshot_from_candidate(candidate.clone(), assets.clone());
    let rate = DeviceSampleRate::DVD_QUALITY;

    // Unobserved baseline audio for strict P05-R002 bit-for-bit audio invariance check.
    let mut baseline = ArrangementPlayback::prepare(&snap, rate).unwrap();
    let mut baseline_pcm = vec![0.0_f32; 1024 * 2];
    let _ = baseline.render(&mut baseline_pcm, false).unwrap();
    baseline.stop().unwrap();

    let mut playback = ArrangementPlayback::prepare(&snap, rate).unwrap();
    let consumer = playback
        .enable_telemetry(TapCount::limit(8).unwrap())
        .unwrap();
    let plan1 = playback.plan().clone();
    let map1 = playback.observation().clone();
    let mut hub =
        LiveObservationHub::new(consumer, &plan1, map1, LevelMeterConfig::default_for(rate))
            .unwrap();

    let report = hub.subscribe_mixer_buses(&plan1, Decimation::Raw).unwrap();
    assert!(report.skipped_capacity.is_empty());
    // 2 TrackChannels (aliased to 1 ChannelMix slot) + 1 ReturnBus + 1 MasterBus = 4 targets on 3 slots!
    assert_eq!(report.subscribed.len(), 4);
    assert_eq!(
        hub.active_slot_count(),
        3,
        "aliased tracks must share a single underlying TelemetryHandle slot"
    );

    let mut observed_pcm = vec![0.0_f32; 1024 * 2];
    let _ = playback.render(&mut observed_pcm, false).unwrap();
    assert_eq!(
        baseline_pcm, observed_pcm,
        "P05-R002: LiveObservationHub metering must not alter a single audio sample"
    );

    let meters = hub.poll_meters();
    assert_eq!(meters.len(), 4);
    let find_meter = |target: &ObservationTarget| {
        meters
            .iter()
            .find(|m| &m.target == target)
            .expect("subscribed meter present")
            .clone()
    };
    let m_t1 = find_meter(&ObservationTarget::TrackChannel {
        track: first_track_id,
    });
    let m_t2 = find_meter(&ObservationTarget::TrackChannel {
        track: second_track_id,
    });
    let m_ret = find_meter(&ObservationTarget::ReturnBus { bus: return_bus_id });
    let m_master = find_meter(&ObservationTarget::MasterBus { bus: master_id });

    assert!(m_t1.reading.peak_linear[0] > 0.001);
    assert_eq!(
        m_t1.reading.peak_linear, m_t2.reading.peak_linear,
        "aliased tracks must receive identical metered samples"
    );
    assert!(m_ret.reading.peak_linear[0] > 0.0005);
    assert!(m_master.reading.peak_linear[0] > 0.001);
    assert_eq!(m_master.status.dropped_frames.as_u64(), 0);
    assert!(!m_master.status.ended);

    // Structural plan swap: remove the return bus so ReturnBus tap ends while Track & Master survive!
    let mut next_candidate = candidate;
    for track in &mut next_candidate.tracks {
        if let Track::Instrument(it) = track {
            it.sends.clear();
        }
    }
    next_candidate.returns.clear();
    let next_snap = snapshot_from_candidate(next_candidate, assets);
    assert_eq!(
        playback
            .replace_running(&next_snap, &BTreeMap::new())
            .unwrap(),
        ReplaceAttempt::Queued
    );
    let mut swap_buf = vec![0.0_f32; 256 * 2];
    let prog = playback.render(&mut swap_buf, false).unwrap();
    assert_eq!(prog.replacement, Some(ReplacementStatus::Installed));

    let plan2 = playback.plan().clone();
    let map2 = playback.observation().clone();
    let sync = hub.sync_plan(&plan2, map2, Some(Decimation::Raw)).unwrap();
    assert_eq!(sync.plan, plan2.id());
    assert!(
        sync.ended
            .contains(&ObservationTarget::ReturnBus { bus: return_bus_id }),
        "removed return bus must be explicitly marked ended on sync_plan"
    );
    assert!(
        sync.retained
            .contains(&ObservationTarget::MasterBus { bus: master_id })
    );
    assert_eq!(
        hub.active_slot_count(),
        2,
        "freed return bus slot must be unsubscribed"
    );

    // Seek to bar 1 on the post-swap plan so fresh notes fire on plan2, then verify
    // poll_target_samples feeds OscilloscopeAnalyzer directly through the handed-off handle.
    playback
        .seek(synth_project_v2::automation::SongTick::new(0))
        .unwrap();
    let mut post_buf = vec![0.0_f32; 1536 * 2];
    let _ = playback.render(&mut post_buf, false).unwrap();
    let mut scope_buf = vec![0.0_f32; 2048 * 2];
    let sample_read = hub
        .poll_target_samples(
            &ObservationTarget::MasterBus { bus: master_id },
            &mut scope_buf,
        )
        .expect("master bus sample read");
    assert_eq!(sample_read.plan, plan2.id());
    assert!(!sample_read.ended);
    assert!(sample_read.frames.as_u64() > 0);

    let mut scope = OscilloscopeAnalyzer::new(OscilloscopeConfig::default_for(rate)).unwrap();
    scope.push_interleaved_stereo(&scope_buf[..sample_read.frames.as_u64() as usize * 2]);
    let frame = scope.frame();
    assert!(frame.left.iter().any(|s| s.abs() > 0.001));

    // Saturate the telemetry ring without polling and confirm dropped_frames is surfaced (HOST-INV-019).
    let mut sat_buf = vec![0.0_f32; 256 * 2];
    for _ in 0..80 {
        let _ = playback.render(&mut sat_buf, true).unwrap();
    }
    let after_sat = hub.poll_meters();
    let master_after_sat = after_sat
        .iter()
        .find(|m| m.target == ObservationTarget::MasterBus { bus: master_id })
        .unwrap();
    assert!(
        master_after_sat.status.dropped_frames.as_u64() > 0,
        "HOST-INV-019: ring saturation must report dropped frames explicitly"
    );

    playback.stop().unwrap();
}

#[test]
fn live_observation_hub_reports_pool_capacity_limits_explicitly() {
    let (doc, assets) = decode_fixture();
    let snap = snapshot_from_candidate(doc.into_candidate(), assets);
    let rate = DeviceSampleRate::DVD_QUALITY;

    let mut playback = ArrangementPlayback::prepare(&snap, rate).unwrap();
    // Only 1 slot available, while the project has TrackChannel + MasterBus (2 distinct slots).
    let consumer = playback
        .enable_telemetry(TapCount::limit(1).unwrap())
        .unwrap();
    let plan = playback.plan().clone();
    let map = playback.observation().clone();
    let mut hub =
        LiveObservationHub::new(consumer, &plan, map, LevelMeterConfig::default_for(rate)).unwrap();

    let report = hub.subscribe_mixer_buses(&plan, Decimation::Raw).unwrap();
    assert_eq!(report.subscribed.len(), 1);
    assert_eq!(report.skipped_capacity.len(), 1);
    assert_eq!(hub.active_slot_count(), 1);
    playback.stop().unwrap();
}
