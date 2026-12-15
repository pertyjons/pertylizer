//! Phase 3 falsifier suite (A3.1–A3.15):
//! Verifies every V1-inherited DSP bug fix directly against its falsifiable
//! mathematical/acoustic criterion from `plans/v2-engine-audit-and-roadmap.md`.

use synth_engine_v2::compile::{RenderConfig, compile};
use synth_engine_v2::controller::BipolarValue;
use synth_engine_v2::dynamics::{CompressorDetector, CompressorSettings};
use synth_engine_v2::inserts::{
    BbdDelaySettings, ConvolverDecay, ConvolverSettings, FftSizeOption, FlangerSettings,
    FrequencyShifterSettings, GranularFxSettings, ImpulseResponse, PhaseVocoderSettings,
    ReverseGateMode, ReverseGateReverbSettings, ReverseGateTrigger, ShimmerReverbSettings,
    VocoderSettings, WaveshaperCurve, WaveshaperSettings,
};
use synth_engine_v2::ir::{ExecutionScope, GraphIr, IrNodeKind, NodeId, PortId, SignalDomain};
use synth_engine_v2::node::kernels::{
    self, ControlIndex, InputBuffer, MAX_INPUTS, NodeIo, NodeState, PreparedNode, TimedControl,
};
use synth_engine_v2::node::{initialize_history, timing_of};
use synth_engine_v2::output::OutputLimiting;
use synth_engine_v2::profile::HostProfile;
use synth_engine_v2::quantities::{
    ChannelLayout, Decibels, Gain, Hertz, Milliseconds, NormalizedValue, ParameterValue, Ratio,
    SampleRate, Seconds, Semitones,
};
use synth_engine_v2::tempo::Bpm;
use synth_engine_v2::time::{FrameCount, QuantumOffset, QuantumTimeline};
use synth_engine_v2::voice::{
    AmFormantSettings, BeatDetectorSettings, BodyResonanceSettings, EasingCurve, EuclideanSettings,
    FooglersSettings, FormantFilterSettings, KineticLoopMode, KineticModulatorSettings, MathAlgo,
    MathOscillatorSettings, MechanicalNoiseSettings, MechanicalNoiseType, NoiseColor,
    NoiseSettings, PadSynthSettings, PitchTrackerSettings, RingModSettings, SidClock,
    SidFrequencyMask, SidFrequencyRegister, SidModel, SidNoiseSeed, SidOscillatorSettings,
    SidPulseWidthRegister, SidQuality, SidSequenceLength, SidSequenceRate, SidWaveformMask,
    SpatialPannerSettings, StepCount, TuringMachineSettings, TuringScale, VocalTractSettings,
    VoiceNoiseSeed, VoiceSynthSettings, Waveform,
};

const NODE: NodeId = NodeId::new(1);
const OUT: NodeId = NodeId::new(2);

fn norm(v: f32) -> NormalizedValue {
    NormalizedValue::new(v).expect("normalized")
}

fn bip(v: f32) -> BipolarValue {
    BipolarValue::new(v).expect("bipolar")
}

fn hz(v: f32) -> Hertz {
    Hertz::new(v).expect("hz")
}

fn ms(v: f32) -> Milliseconds {
    Milliseconds::new(v).expect("ms")
}

fn sec(v: f32) -> Seconds {
    Seconds::new(v).expect("seconds")
}

fn gain(v: f32) -> Gain {
    Gain::new(v).expect("gain")
}

/// Prepare a single node inside a minimal valid plan at `rate` so tests exercise the
/// exact production `prepare` + `initialize_history` + `NodeState::initial` path.
fn prepare_node(
    kind: IrNodeKind,
    rate: SampleRate,
    scope: ExecutionScope,
    layout: ChannelLayout,
) -> (PreparedNode, NodeState, Vec<f32>) {
    let mut b = GraphIr::builder();
    let src = NodeId::new(10);
    let src_kind = match layout {
        ChannelLayout::Mono => IrNodeKind::Silence,
        ChannelLayout::Stereo => IrNodeKind::Silence,
    };
    b = b.node(src, src_kind, scope).node(NODE, kind, scope).node(
        OUT,
        IrNodeKind::Output,
        ExecutionScope::Global,
    );
    // Connect a dummy source to any input ports only where needed; here we just need
    // `NODE` present in a valid graph or use `prepare` via a single-node plan.
    // Because voice/insert graphs vary in required inputs, compile with a minimal valid
    // connection to `OUT` when global, or drive directly via `NodeDeclaration::prepare`.
    let _ = b;
    // Build a minimal single-insert or single-voice plan via a tiny helper graph.
    let plan = match scope {
        ExecutionScope::Global => {
            let ir = GraphIr::builder()
                .node(src, IrNodeKind::Silence, ExecutionScope::Global)
                .node(NODE, kind, ExecutionScope::Global)
                .node(OUT, IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (src, PortId::FIRST),
                    (NODE, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (NODE, PortId::FIRST),
                    (OUT, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .build()
                .expect("global ir");
            let prof = HostProfile::harness(rate, FrameCount::new(64), layout).expect("profile");
            compile(&ir, &RenderConfig::new(prof))
                .into_plan()
                .expect("compile global")
        }
        ExecutionScope::Voice => {
            let vout = NodeId::new(3);
            let sum = NodeId::new(4);
            let ir = GraphIr::builder()
                .node(NODE, kind, ExecutionScope::Voice)
                .node(
                    vout,
                    IrNodeKind::VoiceOutput {
                        master: NormalizedValue::FULL,
                        pan: BipolarValue::CENTER,
                        muted: false,
                        limiting: OutputLimiting::Unbounded,
                        dither: false,
                    },
                    ExecutionScope::Voice,
                )
                .node(sum, IrNodeKind::Mix, ExecutionScope::Global)
                .node(OUT, IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (NODE, PortId::FIRST),
                    (vout, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (vout, PortId::FIRST),
                    (sum, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (sum, PortId::FIRST),
                    (OUT, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .build()
                .expect("voice ir");
            let prof = HostProfile::harness(rate, FrameCount::new(64), ChannelLayout::Stereo)
                .expect("profile");
            compile(&ir, &RenderConfig::new(prof))
                .into_plan()
                .expect("compile voice")
        }
        _ => unreachable!(),
    };
    let prepared = *plan
        .prepared_nodes()
        .iter()
        .find(|p| {
            !matches!(
                p,
                PreparedNode::Silence
                    | PreparedNode::VoiceOutput { .. }
                    | PreparedNode::Mix
                    | PreparedNode::Copy
                    | PreparedNode::Gain { .. }
            )
        })
        .expect("prepared target node");
    let state = NodeState::initial(&prepared);
    let frames = kernels::history_frames(&prepared);
    let mul = if layout == ChannelLayout::Stereo && scope == ExecutionScope::Global {
        2
    } else {
        1
    };
    let mut history = vec![0.0_f32; frames * mul];
    assert!(initialize_history(&prepared, &mut history));
    (prepared, state, history)
}

fn prepare_voice_control_node(
    kind: IrNodeKind,
    rate: SampleRate,
) -> (PreparedNode, NodeState, Vec<f32>) {
    let amp = NodeId::new(5);
    let osc = NodeId::new(6);
    let vout = NodeId::new(3);
    let sum = NodeId::new(4);
    let ir = GraphIr::builder()
        .node(osc, IrNodeKind::Silence, ExecutionScope::Voice)
        .node(NODE, kind, ExecutionScope::Voice)
        .node(amp, IrNodeKind::Amplifier, ExecutionScope::Voice)
        .node(
            vout,
            IrNodeKind::VoiceOutput {
                master: NormalizedValue::FULL,
                pan: BipolarValue::CENTER,
                muted: false,
                limiting: OutputLimiting::Unbounded,
                dither: false,
            },
            ExecutionScope::Voice,
        )
        .node(sum, IrNodeKind::Mix, ExecutionScope::Global)
        .node(OUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (osc, PortId::FIRST),
            (amp, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (NODE, PortId::FIRST),
            (amp, PortId::new(1)),
            SignalDomain::Control,
        )
        .connect(
            (amp, PortId::FIRST),
            (vout, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (vout, PortId::FIRST),
            (sum, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (sum, PortId::FIRST),
            (OUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("voice control ir");
    let prof =
        HostProfile::harness(rate, FrameCount::new(64), ChannelLayout::Stereo).expect("profile");
    let plan = compile(&ir, &RenderConfig::new(prof))
        .into_plan()
        .expect("compile voice control");
    let prepared = *plan
        .prepared_nodes()
        .iter()
        .find(|p| {
            !matches!(
                p,
                PreparedNode::Silence
                    | PreparedNode::Amplifier
                    | PreparedNode::VoiceOutput { .. }
                    | PreparedNode::Mix
                    | PreparedNode::Copy
                    | PreparedNode::Gain { .. }
            )
        })
        .expect("prepared control node");
    let state = NodeState::initial(&prepared);
    let mut history = vec![0.0_f32; kernels::history_frames(&prepared)];
    assert!(initialize_history(&prepared, &mut history));
    (prepared, state, history)
}

fn dft_mag_hann(samples: &[f32], freq_hz: f64, sr_hz: f64) -> f64 {
    let n = samples.len();
    let mut re = 0.0_f64;
    let mut im = 0.0_f64;
    for (i, &s) in samples.iter().enumerate() {
        let w = 0.5 * (1.0 - (std::f64::consts::TAU * i as f64 / n as f64).cos());
        let ang = std::f64::consts::TAU * freq_hz * i as f64 / sr_hz;
        re += f64::from(s) * w * ang.cos();
        im += f64::from(s) * w * ang.sin();
    }
    re.hypot(im)
}

fn find_peak_hz(samples: &[f32], lo_hz: f64, hi_hz: f64, step_hz: f64, sr_hz: f64) -> f64 {
    let mut best_f = lo_hz;
    let mut best_m = -1.0_f64;
    let mut f = lo_hz;
    while f <= hi_hz {
        let m = dft_mag_hann(samples, f, sr_hz);
        if m > best_m {
            best_m = m;
            best_f = f;
        }
        f += step_hz;
    }
    // Fine search around peak
    let fine_lo = (best_f - step_hz).max(lo_hz);
    let fine_hi = (best_f + step_hz).min(hi_hz);
    let fine_step = step_hz * 0.05;
    f = fine_lo;
    while f <= fine_hi {
        let m = dft_mag_hann(samples, f, sr_hz);
        if m > best_m {
            best_m = m;
            best_f = f;
        }
        f += fine_step;
    }
    best_f
}

// ============================================================================
// Falsifier 1 (A3.1): PadSynth exact A4 pitch across 44.1 / 48 / 96 / 192 kHz
// ============================================================================
#[test]
fn a3_1_pad_synth_plays_exact_440hz_across_sample_rates() {
    for sr in [44_100.0_f32, 48_000.0, 96_000.0, 192_000.0] {
        let rate = SampleRate::new(sr).unwrap();
        let settings = PadSynthSettings {
            bandwidth: norm(0.1),
            tilt: norm(0.8),
            detune: norm(0.0),
            base_freq: hz(261.63),
            level: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PadSynth { settings },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        // Capture ~0.25 s so frequency resolution is <= 4 Hz at every sample rate.
        let total = ((0.25 * sr) as usize).next_multiple_of(64);
        let mut out = vec![0.0_f32; total];
        let trigger = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(440.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        for (block_idx, chunk) in out.chunks_mut(64).enumerate() {
            let mut io = NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: if block_idx == 0 { &trigger } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            };
            kernels::pad_synth(&prepared, &mut state, &mut io);
        }
        let steady = &out[total / 4..];
        let peak = find_peak_hz(steady, 400.0, 480.0, 1.0, f64::from(sr));
        let err_pct = ((peak - 440.0) / 440.0).abs() * 100.0;
        assert!(
            err_pct < 0.2,
            "PadSynth at {sr} Hz: fundamental peak {peak:.2} Hz deviates {err_pct:.3}% from 440 Hz"
        );
        // Ensure energy at 440 Hz strongly dominates the old ~9.8 kHz buggy fundamental.
        let mag_440 = dft_mag_hann(steady, 440.0, f64::from(sr));
        let mag_buggy = dft_mag_hann(
            steady,
            440.0 * (261.63 * 4096.0 / f64::from(sr)),
            f64::from(sr),
        );
        assert!(
            mag_440 > mag_buggy * 5.0,
            "PadSynth at {sr} Hz: 440 Hz ({mag_440}) must dominate unscaled harmonic ({mag_buggy})"
        );
    }

    // base_freq = 0.0 is an accepted native value and must keep the prepared table silent.
    let zero_pad = PadSynthSettings {
        bandwidth: norm(0.1),
        tilt: norm(0.8),
        detune: norm(0.0),
        base_freq: hz(0.0),
        level: norm(1.0),
    };
    let (p_zero, mut s_zero, mut h_zero) = prepare_node(
        IrNodeKind::PadSynth { settings: zero_pad },
        SampleRate::DVD_QUALITY,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut zero_out = [99.0_f32; 64];
    let trig_zero = [
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(440.0).unwrap(),
        ),
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_TRIGGER,
            ParameterValue::ONE,
        ),
    ];
    kernels::pad_synth(
        &p_zero,
        &mut s_zero,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut zero_out,
            inputs: [InputBuffer::Unpatched; MAX_INPUTS],
            channels: ChannelLayout::Mono,
            history: &mut h_zero,
            timeline: QuantumTimeline::linear(None),
            controls: &trig_zero,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    assert!(
        zero_out.iter().all(|&v| v == 0.0),
        "PadSynth base_freq=0.0 must stay silent (got {:?})",
        &zero_out[..4]
    );

    // High base_freq near Nyquist (23,990 Hz @ 48 kHz) with detune=1.0 must keep harmonic 1
    // in-band instead of silencing the entire prepared table.
    let hi_pad = PadSynthSettings {
        bandwidth: norm(0.1),
        tilt: norm(0.8),
        detune: norm(1.0),
        base_freq: hz(23_990.0),
        level: norm(1.0),
    };
    let (p_hi, mut s_hi, mut h_hi) = prepare_node(
        IrNodeKind::PadSynth { settings: hi_pad },
        SampleRate::DVD_QUALITY,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let table_peak = h_hi[..4096].iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        table_peak > 0.99,
        "PadSynth near-Nyquist base_freq=23990 Hz with detune=1.0 must populate and normalize table (table_peak={table_peak})"
    );
    let mut hi_out = [0.0_f32; 4096];
    for (b, chunk) in hi_out.chunks_mut(64).enumerate() {
        kernels::pad_synth(
            &p_hi,
            &mut s_hi,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut h_hi,
                timeline: QuantumTimeline::linear(None),
                controls: if b == 0 { &trig_zero } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let hi_peak = hi_out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        hi_peak > 1e-3,
        "PadSynth near-Nyquist base_freq=23990 Hz with detune=1.0 must produce non-silent output (peak={hi_peak})"
    );

    // Extended [-8, +8] octave pitch CV must advance phase at the un-clamped tuned frequency:
    // 1) 440 Hz + 6 octaves = 28,160 Hz at 96 kHz (above 20 kHz, below 48 kHz Nyquist).
    // 2) 110 Hz - 8 octaves = 0.4296875 Hz at 48 kHz (below 1 Hz).
    {
        let pad_cv = PadSynthSettings {
            bandwidth: norm(0.05),
            tilt: norm(0.8),
            detune: norm(0.0),
            base_freq: hz(261.63),
            level: norm(1.0),
        };
        let (p_hi96, mut s_hi96, mut h_hi96) = prepare_node(
            IrNodeKind::PadSynth { settings: pad_cv },
            SampleRate::new(96_000.0).unwrap(),
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig_hi96 = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(440.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let cv_pos6 = [6.0_f32; 64];
        let mut out_hi96 = vec![0.0_f32; 96_000 / 8];
        for (b, chunk) in out_hi96.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_pos6);
            kernels::pad_synth(
                &p_hi96,
                &mut s_hi96,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_hi96,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig_hi96 } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let mag_28160 = dft_mag_hann(&out_hi96, 28_160.0, 96_000.0);
        let mag_20000 = dft_mag_hann(&out_hi96, 20_000.0, 96_000.0);
        assert!(
            mag_28160 > mag_20000 * 10.0,
            "PadSynth 440 Hz +6 oct @ 96 kHz must advance at 28,160 Hz, not clamped 20 kHz (28160={mag_28160}, 20000={mag_20000})"
        );

        let (p_sub, mut s_sub, mut h_sub) = prepare_node(
            IrNodeKind::PadSynth { settings: pad_cv },
            SampleRate::DVD_QUALITY,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig_sub = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(110.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let cv_neg8 = [-8.0_f32; 64];
        let mut out_sub = vec![0.0_f32; 16_384];
        for (b, chunk) in out_sub.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_neg8);
            kernels::pad_synth(
                &p_sub,
                &mut s_sub,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_sub,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig_sub } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let PreparedNode::PadSynth { base_bin, .. } = p_sub else {
            panic!("expected PadSynth");
        };
        let table_len = h_sub.len() / 2;
        let mut max_err_unclamped = 0.0_f32;
        let mut max_err_clamped_1hz = 0.0_f32;
        for (i, &sample) in out_sub.iter().enumerate() {
            let expected_phase =
                (i as f64 * (110.0_f64 / 256.0) / (base_bin * 48_000.0)).rem_euclid(1.0);
            let pos = expected_phase * table_len as f64;
            let idx = pos as usize;
            let frac = (pos - idx as f64) as f32;
            let expected =
                h_sub[idx % table_len] * (1.0 - frac) + h_sub[(idx + 1) % table_len] * frac;
            max_err_unclamped = max_err_unclamped.max((sample - expected).abs());

            let clamped_phase = (i as f64 * 1.0_f64 / (base_bin * 48_000.0)).rem_euclid(1.0);
            let cpos = clamped_phase * table_len as f64;
            let cidx = cpos as usize;
            let cfrac = (cpos - cidx as f64) as f32;
            let clamped =
                h_sub[cidx % table_len] * (1.0 - cfrac) + h_sub[(cidx + 1) % table_len] * cfrac;
            max_err_clamped_1hz = max_err_clamped_1hz.max((sample - clamped).abs());
        }
        assert!(
            max_err_unclamped < 1e-5 && max_err_clamped_1hz > 1e-2,
            "PadSynth 110 Hz -8 oct must advance phase at ~0.4297 Hz, not clamped 1 Hz (unclamped_err={max_err_unclamped}, clamped_1hz_err={max_err_clamped_1hz})"
        );
    }
}

// ============================================================================
// Falsifier 2 (A3.2): BeatDetector one-pole filter direction and step response
// ============================================================================
#[test]
fn a3_2_beat_detector_step_response_scales_monotonically_with_filter_freq() {
    let rate = SampleRate::DVD_QUALITY;
    let run_step = |cutoff: f32| -> Vec<f32> {
        let settings = BeatDetectorSettings {
            sensitivity: norm(0.5),
            filter_freq: hz(cutoff),
            hold_time: ms(50.0),
        };
        let (prepared, mut state, mut history) =
            prepare_voice_control_node(IrNodeKind::BeatDetector { settings }, rate);
        let input = [1.0_f32; 64];
        let mut out = [0.0_f32; 64];
        let mut gate = [0.0_f32; 64];
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&input);
        let mut io = NodeIo {
            assignments: Default::default(),
            auxiliary: [Some(&mut gate), None, None],
            out: &mut out,
            inputs,
            channels: ChannelLayout::Mono,
            history: &mut history,
            timeline: QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        };
        kernels::beat_detector(&prepared, &mut state, &mut io);
        out.to_vec()
    };
    let fast = run_step(150.0);
    let slow = run_step(50.0);
    assert!(
        fast[0] < 0.05,
        "BeatDetector at 150 Hz / 48 kHz must not jump >50% in 1 sample (got {})",
        fast[0]
    );
    assert!(
        slow[16] < fast[16],
        "Lower filter_freq (50 Hz -> {}) must rise slower than higher filter_freq (150 Hz -> {})",
        slow[16],
        fast[16]
    );
}

// ============================================================================
// Falsifier 3 (A3.3): PitchTracker pure 440 Hz lock, default sensitivity,
// silence gate-off, and smoothing=1.0 first-lock snap
// ============================================================================
#[test]
fn a3_3_pitch_tracker_locks_440hz_at_default_sensitivity_snaps_and_closes_on_silence() {
    for rate in [
        SampleRate::CD_QUALITY,
        SampleRate::DVD_QUALITY,
        SampleRate::new(192_000.0).unwrap(),
    ] {
        let settings = PitchTrackerSettings {
            sensitivity: norm(0.5),
            min_freq: hz(50.0),
            max_freq: hz(2000.0),
            smoothing: norm(1.0),
        };
        let (prepared, mut state, mut history) =
            prepare_voice_control_node(IrNodeKind::PitchTracker { settings }, rate);
        let sr = f64::from(rate.as_f32());
        let mut locked_cv = 0.0_f32;
        let mut ever_opened = false;
        // Feed 4096 frames of pure 440 Hz sine.
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                input[i] = (std::f64::consts::TAU * 440.0 * n as f64 / sr).sin() as f32 * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            let mut io = NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut gate), None, None],
                out: &mut cv,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            };
            kernels::pitch_tracker(&prepared, &mut state, &mut io);
            if b == 63 {
                ever_opened = gate[63] > 0.5;
                locked_cv = cv[63];
            }
        }
        assert!(
            ever_opened,
            "PitchTracker gate must open on a pure 440 Hz sine at default sensitivity=0.5 (rate={} Hz)",
            rate.as_f32()
        );
        let tracked_hz = 261.63 * 2.0_f32.powf(locked_cv);
        let err_pct = ((tracked_hz - 440.0) / 440.0).abs() * 100.0;
        assert!(
            err_pct < 1.0,
            "PitchTracker with smoothing=1.0 must snap and track 440 Hz within 1% at {} Hz (got {tracked_hz:.2} Hz)",
            rate.as_f32()
        );

        // Now feed 4096 frames of digital silence: gate must close cleanly.
        let silence = [0.0_f32; 64];
        let mut final_gate = 1.0_f32;
        for b in 0..64 {
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&silence);
            let mut io = NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut gate), None, None],
                out: &mut cv,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            };
            kernels::pitch_tracker(&prepared, &mut state, &mut io);
            if b == 63 {
                final_gate = gate[63];
            }
        }
        assert_eq!(
            final_gate,
            0.0,
            "PitchTracker gate must close after input drops to silence (rate={} Hz)",
            rate.as_f32()
        );
    }

    // Boundary-lag tone: 1976.5625 Hz at 48 kHz (period 24.285 -> integer peak at minimum=24).
    // Parabolic interpolation at boundary lag must track 1976.5625 Hz and keep gate open.
    let rate = SampleRate::DVD_QUALITY;
    let settings = PitchTrackerSettings {
        sensitivity: norm(0.5),
        min_freq: hz(50.0),
        max_freq: hz(2000.0),
        smoothing: norm(1.0),
    };
    let (prepared, mut state, mut history) =
        prepare_voice_control_node(IrNodeKind::PitchTracker { settings }, rate);
    let mut boundary_gate = 0.0_f32;
    let mut boundary_cv = 0.0_f32;
    for b in 0..64 {
        let mut input = [0.0_f32; 64];
        for i in 0..64 {
            let n = b * 64 + i;
            input[i] = (std::f64::consts::TAU * 1976.5625 * n as f64 / 48_000.0).sin() as f32 * 0.5;
        }
        let mut cv = [0.0_f32; 64];
        let mut gate = [0.0_f32; 64];
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&input);
        kernels::pitch_tracker(
            &prepared,
            &mut state,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut gate), None, None],
                out: &mut cv,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        if b == 63 {
            boundary_gate = gate[63];
            boundary_cv = cv[63];
        }
    }
    assert!(
        boundary_gate > 0.5,
        "PitchTracker must open gate on 1976.5625 Hz tone at minimum lag boundary"
    );
    let boundary_hz = 261.63 * 2.0_f32.powf(boundary_cv);
    assert!(
        ((boundary_hz - 1976.5625) / 1976.5625).abs() < 0.01,
        "PitchTracker boundary interpolation must track 1976.5625 Hz within 1% (got {boundary_hz:.2} Hz)"
    );

    // Short fractional periods (within max_freq=8000 Hz):
    // 6785 Hz & 7600 Hz at 44.1 kHz, plus 7500 Hz at 32 kHz (4.27-sample period).
    let hi_settings = PitchTrackerSettings {
        sensitivity: norm(0.5),
        min_freq: hz(50.0),
        max_freq: hz(8000.0),
        smoothing: norm(1.0),
    };
    for (sr_f32, target_hz) in [
        (44_100.0_f32, 6785.0_f64),
        (44_100.0_f32, 7600.0_f64),
        (32_000.0_f32, 7500.0_f64),
    ] {
        let rate_hi = SampleRate::new(sr_f32).unwrap();
        let (p_hi, mut s_hi, mut h_hi) = prepare_voice_control_node(
            IrNodeKind::PitchTracker {
                settings: hi_settings,
            },
            rate_hi,
        );
        let mut hi_gate = 0.0_f32;
        let mut hi_cv = 0.0_f32;
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                input[i] = (std::f64::consts::TAU * target_hz * n as f64 / f64::from(sr_f32)).sin()
                    as f32
                    * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            kernels::pitch_tracker(
                &p_hi,
                &mut s_hi,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_hi,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 63 {
                hi_gate = gate[63];
                hi_cv = cv[63];
            }
        }
        assert!(
            hi_gate > 0.5,
            "PitchTracker must open gate on {target_hz} Hz at {sr_f32} Hz"
        );
        let hi_hz = 261.63 * 2.0_f32.powf(hi_cv);
        assert!(
            ((f64::from(hi_hz) - target_hz) / target_hz).abs() < 0.015,
            "PitchTracker must track {target_hz} Hz fundamental at {sr_f32} Hz (got {hi_hz:.1} Hz)"
        );
    }

    // Low-frequency tone with smoothing=1.0 must wait for a full 2048-sample analysis window
    // instead of latching a biased partial-window frequency on the first 512-sample hop.
    {
        let low_settings = PitchTrackerSettings {
            sensitivity: norm(0.5),
            min_freq: hz(50.0),
            max_freq: hz(200.0),
            smoothing: norm(1.0),
        };
        let rate_48k = SampleRate::DVD_QUALITY;
        let (p_lo, mut s_lo, mut h_lo) = prepare_voice_control_node(
            IrNodeKind::PitchTracker {
                settings: low_settings,
            },
            rate_48k,
        );
        let mut lo_gate = 0.0_f32;
        let mut lo_cv = 0.0_f32;
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                input[i] = (std::f64::consts::TAU * 130.0 * n as f64 / 48_000.0).sin() as f32 * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            kernels::pitch_tracker(
                &p_lo,
                &mut s_lo,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_lo,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 63 {
                lo_gate = gate[63];
                lo_cv = cv[63];
            }
        }
        assert!(
            lo_gate > 0.5,
            "PitchTracker must open gate on 130 Hz at 48 kHz"
        );
        let lo_hz = 261.63 * 2.0_f32.powf(lo_cv);
        assert!(
            ((f64::from(lo_hz) - 130.0) / 130.0).abs() < 0.01,
            "PitchTracker must lock 130 Hz within 1% even with smoothing=1.0 (got {lo_hz:.2} Hz)"
        );
    }

    // Unsupported low frequency whose true period exceeds the 1024-sample autocorrelation
    // lag ceiling (e.g. 160 Hz at 192 kHz, period 1200) must keep the gate closed instead
    // of locking onto the 1024-sample search boundary (187.5 Hz).
    {
        let out_of_range = PitchTrackerSettings {
            sensitivity: norm(0.5),
            min_freq: hz(50.0),
            max_freq: hz(200.0),
            smoothing: norm(0.0),
        };
        let rate_192k = SampleRate::new(192_000.0).unwrap();
        let (p_oob, mut s_oob, mut h_oob) = prepare_voice_control_node(
            IrNodeKind::PitchTracker {
                settings: out_of_range,
            },
            rate_192k,
        );
        let mut max_gate = 0.0_f32;
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                input[i] =
                    (std::f64::consts::TAU * 160.0 * n as f64 / 192_000.0).sin() as f32 * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            kernels::pitch_tracker(
                &p_oob,
                &mut s_oob,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_oob,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            for &g in &gate {
                max_gate = max_gate.max(g);
            }
        }
        assert!(
            max_gate < 0.5,
            "PitchTracker must keep gate closed when true period exceeds lag ceiling (160 Hz @ 192 kHz)"
        );
    }

    // In-range tone just above min_freq whose fractional period rounds up past `floor(sr/min_freq)`
    // (401.1 Hz @ 48 kHz, period 119.67 -> integer peak at lag 120, min_freq = 401 Hz) must still
    // open the gate and track accurately.
    {
        let edge_low = PitchTrackerSettings {
            sensitivity: norm(0.5),
            min_freq: hz(401.0),
            max_freq: hz(2000.0),
            smoothing: norm(0.0),
        };
        let rate_48k = SampleRate::DVD_QUALITY;
        let (p_el, mut s_el, mut h_el) =
            prepare_voice_control_node(IrNodeKind::PitchTracker { settings: edge_low }, rate_48k);
        let mut edge_gate = 0.0_f32;
        let mut edge_cv = 0.0_f32;
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                input[i] = (std::f64::consts::TAU * 401.1 * n as f64 / 48_000.0).sin() as f32 * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            kernels::pitch_tracker(
                &p_el,
                &mut s_el,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_el,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 63 {
                edge_gate = gate[63];
                edge_cv = cv[63];
            }
        }
        assert!(
            edge_gate > 0.5,
            "PitchTracker must open gate for in-range 401.1 Hz tone near min_freq=401 Hz"
        );
        let edge_hz = 261.63 * 2.0_f32.powf(edge_cv);
        assert!(
            ((f64::from(edge_hz) - 401.1) / 401.1).abs() < 0.01,
            "PitchTracker must track 401.1 Hz within 1% (got {edge_hz:.2} Hz)"
        );
    }

    // Out-of-range high tones whose 2x subharmonic falls inside [min_freq, max_freq]
    // (375 Hz @ 192 kHz, sensitivity=0.5/0.3/0.05; 470 Hz @ 192 kHz, sensitivity=0.3;
    // AND 400 Hz @ 192 kHz with max_freq=399.5 where the fundamental peaks right at
    // lag = minimum = 480) must keep the gate closed instead of locking onto a subharmonic.
    for (target_hz, max_freq_hz, sensitivity) in [
        (375.0_f64, 350.0_f32, 0.5_f32),
        (375.0_f64, 350.0_f32, 0.3_f32),
        (375.0_f64, 350.0_f32, 0.05_f32),
        (470.0_f64, 350.0_f32, 0.3_f32),
        (400.0_f64, 399.5_f32, 0.05_f32),
    ] {
        let upper_oob = PitchTrackerSettings {
            sensitivity: norm(sensitivity),
            min_freq: hz(50.0),
            max_freq: hz(max_freq_hz),
            smoothing: norm(0.0),
        };
        let rate_192k = SampleRate::new(192_000.0).unwrap();
        let (p_hi_oob, mut s_hi_oob, mut h_hi_oob) = prepare_voice_control_node(
            IrNodeKind::PitchTracker {
                settings: upper_oob,
            },
            rate_192k,
        );
        let mut max_gate = 0.0_f32;
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                input[i] =
                    (std::f64::consts::TAU * target_hz * n as f64 / 192_000.0).sin() as f32 * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            kernels::pitch_tracker(
                &p_hi_oob,
                &mut s_hi_oob,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_hi_oob,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            for &g in &gate {
                max_gate = max_gate.max(g);
            }
        }
        assert!(
            max_gate < 0.5,
            "PitchTracker must keep gate closed when {target_hz} Hz > max_freq={max_freq_hz} Hz at 192 kHz (sensitivity={sensitivity})"
        );
    }

    // Valid fundamental with a 5x or 10x stronger 2nd harmonic (375 Hz + k*750 Hz at 48 kHz,
    // sensitivity=0.3) must open the gate and lock 375 Hz both when 750 Hz is above
    // max_freq (600 Hz) and when 750 Hz is inside the default range (2000 Hz).
    for (harmonic_gain, max_freq_hz) in [
        (5.0_f64, 600.0_f32),
        (5.0_f64, 2000.0_f32),
        (10.0_f64, 600.0_f32),
        (10.0_f64, 2000.0_f32),
    ] {
        let harm_settings = PitchTrackerSettings {
            sensitivity: norm(0.3),
            min_freq: hz(50.0),
            max_freq: hz(max_freq_hz),
            smoothing: norm(0.0),
        };
        let (p_hm, mut s_hm, mut h_hm) = prepare_voice_control_node(
            IrNodeKind::PitchTracker {
                settings: harm_settings,
            },
            SampleRate::DVD_QUALITY,
        );
        let mut hm_gate = 0.0_f32;
        let mut hm_cv = 0.0_f32;
        for b in 0..64 {
            let mut input = [0.0_f32; 64];
            for i in 0..64 {
                let n = b * 64 + i;
                let s1 = (std::f64::consts::TAU * 375.0 * n as f64 / 48_000.0).sin();
                let s2 = (std::f64::consts::TAU * 750.0 * n as f64 / 48_000.0).sin();
                input[i] = ((s1 + harmonic_gain * s2) / (1.0 + harmonic_gain)) as f32 * 0.5;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&input);
            kernels::pitch_tracker(
                &p_hm,
                &mut s_hm,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_hm,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 63 {
                hm_gate = gate[63];
                hm_cv = cv[63];
            }
        }
        assert!(
            hm_gate > 0.5,
            "PitchTracker must open gate for 375 Hz fundamental even with {harmonic_gain}x stronger 750 Hz harmonic (max_freq={max_freq_hz})"
        );
        let hm_hz = 261.63 * 2.0_f32.powf(hm_cv);
        assert!(
            ((f64::from(hm_hz) - 375.0) / 375.0).abs() < 0.01,
            "PitchTracker must track 375 Hz fundamental beneath {harmonic_gain}x 750 Hz harmonic (max_freq={max_freq_hz}, got {hm_hz:.2} Hz)"
        );
    }
}

// ============================================================================
// Falsifier 4 (A3.4): FrequencyShifter >20 dB SSB image rejection
// ============================================================================
#[test]
fn a3_4_frequency_shifter_achieves_strong_ssb_image_rejection() {
    let rate = SampleRate::DVD_QUALITY;
    let sr = f64::from(rate.as_f32());
    for (mode, wanted_hz, image_hz) in [(0.0_f32, 1100.0, 900.0), (0.5_f32, 900.0, 1100.0)] {
        let settings = FrequencyShifterSettings {
            shift: hz(100.0),
            mix: norm(1.0),
            mode: norm(mode),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::FrequencyShifter { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let frames = 8192;
        let mut audio = vec![0.0_f32; frames * 2];
        for i in 0..frames {
            let s = (std::f64::consts::TAU * 1000.0 * i as f64 / sr).sin() as f32;
            audio[i * 2] = s;
            audio[i * 2 + 1] = s;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            let mut io = NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            };
            kernels::frequency_shifter(&prepared, &mut state, &mut io);
        }
        let left: Vec<f32> = audio[4096 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let wanted = dft_mag_hann(&left, wanted_hz, sr);
        let image = dft_mag_hann(&left, image_hz, sr);
        let rejection_db = 20.0 * (wanted / image.max(1e-12)).log10();
        assert!(
            rejection_db > 30.0,
            "FrequencyShifter mode={mode}: SSB rejection {rejection_db:.2} dB must exceed 30 dB (wanted={wanted}, image={image})"
        );
    }
}

// ============================================================================
// Falsifier 5 (A3.5): PhaseVocoder non-bin-centered ratio=1, ratio=0.5, freeze
// ============================================================================
#[test]
fn a3_5_phase_vocoder_preserves_fractional_bins_collisions_and_frozen_bins() {
    let rate = SampleRate::DVD_QUALITY;
    let sr = f64::from(rate.as_f32());
    let n = 512.0;
    let in_bin = 10.37_f64;
    let in_hz = in_bin * sr / n;

    // 1. ratio = 1.0 (0 st) and ratio = 0.5 (-12 st) on a non-bin-centered tone
    for (semi, expected_bin) in [(0.0_f32, in_bin), (-12.0_f32, in_bin * 0.5)] {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(semi).unwrap(),
            freeze: false,
            fft_size: FftSizeOption::Fft512,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let frames = 4096;
        let mut audio = vec![0.0_f32; frames * 2];
        for i in 0..frames {
            let s = (std::f64::consts::TAU * in_hz * i as f64 / sr).sin() as f32;
            audio[i * 2] = s;
            audio[i * 2 + 1] = s;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            let mut io = NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            };
            kernels::phase_vocoder(&prepared, &mut state, &mut io);
        }
        let steady: Vec<f32> = audio[2048 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let expected_hz = expected_bin * sr / n;
        let peak_hz = find_peak_hz(&steady, expected_hz - 200.0, expected_hz + 200.0, 2.0, sr);
        let measured_bin = peak_hz * n / sr;
        assert!(
            (measured_bin - expected_bin).abs() < 0.1,
            "PhaseVocoder semi={semi}: measured bin {measured_bin:.3} drifted from {expected_bin:.3}"
        );
    }

    // 1b. Unity ratio (0 semitones) on sub-bin low frequency (bin 0.5 = 46.875 Hz at FFT 512 / 48 kHz)
    // must preserve 46.875 Hz rather than shifting to 23.4375 Hz.
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(0.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: false,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let frames = 16_384;
        let mut audio = vec![0.0_f32; frames * 2];
        for i in 0..frames {
            let v = (std::f64::consts::TAU * 46.875 * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let steady: Vec<f32> = audio[4096 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let wanted = dft_mag_hann(&steady, 46.875, sr);
        let shifted = dft_mag_hann(&steady, 23.4375, sr);
        assert!(
            wanted > 0.2 && wanted > shifted * 10.0,
            "PhaseVocoder unity ratio must preserve 46.875 Hz (bin 0.5): wanted={wanted}, shifted={shifted}"
        );
    }

    // 2. freeze=true must sustain bins k % 4 != 0 (k = 5, 6, 7) equally with k = 8.
    let mut rms_by_bin = Vec::new();
    for k in [5_usize, 6, 7, 8] {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(0.0).unwrap(),
            freeze: true,
            fft_size: FftSizeOption::Fft512,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let frames = 4096;
        let mut audio = vec![0.0_f32; frames * 2];
        let f_hz = k as f64 * sr / n;
        for i in 0..1024 {
            let s = (std::f64::consts::TAU * f_hz * i as f64 / sr).sin() as f32;
            audio[i * 2] = s;
            audio[i * 2 + 1] = s;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            let mut io = NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            };
            kernels::phase_vocoder(&prepared, &mut state, &mut io);
        }
        let frozen_tail: Vec<f32> = audio[2048 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let rms = (frozen_tail
            .iter()
            .map(|s| f64::from(*s).powi(2))
            .sum::<f64>()
            / frozen_tail.len() as f64)
            .sqrt();
        rms_by_bin.push((k, rms));
    }
    let ref_rms = rms_by_bin[3].1;
    assert!(ref_rms > 0.2, "frozen reference bin 8 must sustain loudly");
    for (k, rms) in rms_by_bin {
        let ratio_db = 20.0 * (rms / ref_rms).log10();
        assert!(
            ratio_db.abs() < 1.0,
            "PhaseVocoder frozen bin {k} RMS {rms:.4} diverged {ratio_db:.2} dB from bin 8 ({ref_rms:.4})"
        );
    }

    // 3. Frozen bin 8 must sustain a pure tone without Hann-sidelobe AM modulation sidebands
    // (bins 7 and 9 must stay phase-locked to bin 8, suppressing +/-93.75 Hz sidebands >30 dB).
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(0.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: true,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let f_carrier = 8.0 * sr / n; // 750 Hz
        let bin_hz = sr / n; // 93.75 Hz
        let mut audio = vec![0.0_f32; 8192 * 2];
        for i in 0..1024 {
            let v = (std::f64::consts::TAU * f_carrier * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let tail: Vec<f32> = audio[2048 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let carrier = dft_mag_hann(&tail, f_carrier, sr);
        let sb_lo = dft_mag_hann(&tail, f_carrier - bin_hz, sr);
        let sb_hi = dft_mag_hann(&tail, f_carrier + bin_hz, sr);
        let sideband_db = 20.0 * (carrier / sb_lo.max(sb_hi).max(1e-12)).log10();
        assert!(
            carrier > 0.2 && sideband_db > 30.0,
            "PhaseVocoder frozen tone must not AM-modulate at bin spacing (carrier={carrier:.4}, sideband_rej={sideband_db:.1} dB)"
        );
    }

    // 4. Short initial burst confined to the first hop (0..128 samples) followed by silence
    // with freeze=true must capture and sustain the burst rather than freezing silence.
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(0.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: true,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let mut audio = vec![0.0_f32; 4096 * 2];
        for i in 0..128 {
            let v = (std::f64::consts::TAU * 750.0 * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let burst_tail_peak = audio[2048 * 2..]
            .iter()
            .fold(0.0_f32, |m, v| m.max(v.abs()));
        // Also verify pre-freeze hops after the captured burst sustain continuously without
        // dipping to silence before `state.frozen` latches at frame 512.
        let pre_freeze_mid_peak = audio[640 * 2..1024 * 2]
            .iter()
            .fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(
            burst_tail_peak > 0.05 && pre_freeze_mid_peak > 0.05,
            "PhaseVocoder freeze=true must sustain an initial first-hop burst continuously without a pre-freeze dip (tail={burst_tail_peak}, mid={pre_freeze_mid_peak})"
        );
    }

    // 5. Tone arriving only on hop 4 after 3 silent hops with freeze=true must not anchor
    // its frozen phase increment to silent zero phases (opposite-polarity stereo channels
    // must freeze at the exact same frequency and magnitude).
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(0.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: true,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let mut audio = vec![0.0_f32; 4096 * 2];
        for i in 384..512 {
            let v = (std::f64::consts::TAU * 750.0 * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = -v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let tail_l: Vec<f32> = audio[2048 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let tail_r: Vec<f32> = audio[2048 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[1])
            .collect();
        let max_asym = tail_l
            .iter()
            .zip(tail_r.iter())
            .map(|(l, r)| (l + r).abs())
            .fold(0.0_f32, f32::max);
        let peak_l = tail_l.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(
            peak_l > 0.05 && max_asym < 1e-4,
            "PhaseVocoder hop-4 freeze after silence must be polarity-invariant (peak_l={peak_l}, max_asym={max_asym})"
        );
    }

    // 6. Non-unity pitch shifts must preserve stereo phase/polarity (R = -L stays anti-phase),
    // including exact half-bin destinations (1781.25 Hz = bin 19 @ 48 kHz/512 shifted -12 st -> 9.5).
    for (shift_st, freq_hz) in [(7.0_f32, 750.0_f64), (-12.0_f32, 1781.25_f64)] {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(shift_st).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: false,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let mut audio = vec![0.0_f32; 4096 * 2];
        for i in 0..4096 {
            let v = (std::f64::consts::TAU * freq_hz * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = -v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let steady = audio[1024 * 2..].as_chunks::<2>().0;
        let peak_l = steady.iter().fold(0.0_f32, |m, f| m.max(f[0].abs()));
        let max_sum = steady
            .iter()
            .fold(0.0_f32, |m, f| m.max((f[0] + f[1]).abs()));
        assert!(
            peak_l > 0.2 && max_sum < 1e-4,
            "PhaseVocoder non-unity shift {shift_st} st at {freq_hz} Hz must preserve anti-phase stereo polarity (peak_l={peak_l}, max_sum={max_sum})"
        );
    }

    // 7. Steady 440 Hz tone from frame 0 with freeze=true must lock phase increments across two
    // complete FFT windows (hops 4 and 5) so adjacent bins advance at exact 440 Hz without
    // close-frequency beating (~432 Hz vs ~442 Hz from comparing against a partial window).
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(0.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: true,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let mut audio = vec![0.0_f32; 16_384 * 2];
        for i in 0..1024 {
            let v = (std::f64::consts::TAU * 440.0 * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let tail: Vec<f32> = audio[4096 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let peak_hz = find_peak_hz(&tail, 420.0, 460.0, 0.5, sr);
        assert!(
            (peak_hz - 440.0).abs() < 1.0,
            "PhaseVocoder frozen 440 Hz tone must lock within 1 Hz without partial-window detuning (got {peak_hz:.2} Hz)"
        );
        let main = dft_mag_hann(&tail, 440.0, sr);
        let beat_lo = dft_mag_hann(&tail, 432.0, sr);
        let beat_hi = dft_mag_hann(&tail, 448.0, sr);
        let beat_rej_db = 20.0 * (main / beat_lo.max(beat_hi).max(1e-12)).log10();
        assert!(
            beat_rej_db > 25.0,
            "PhaseVocoder frozen 440 Hz tone must suppress close-frequency beating (rej={beat_rej_db:.1} dB)"
        );
    }

    // 8. Large upward shift (+24 semitones, 4x) on bin 10 (937.5 Hz @ 48 kHz/512 -> 3750 Hz, bin 40)
    // must collapse Hann sidelobes onto bin 40 rather than emitting sideband images at bins 36/44.
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(24.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: false,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let f_in = 10.0 * sr / n; // 937.5 Hz
        let f_out = 4.0 * f_in; // 3750 Hz (bin 40)
        let img_lo = 36.0 * sr / n; // 3375 Hz (bin 36)
        let img_hi = 44.0 * sr / n; // 4125 Hz (bin 44)
        let mut audio = vec![0.0_f32; 8192 * 2];
        for i in 0..8192 {
            let v = (std::f64::consts::TAU * f_in * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let steady: Vec<f32> = audio[2048 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let wanted = dft_mag_hann(&steady, f_out, sr);
        let img = dft_mag_hann(&steady, img_lo, sr).max(dft_mag_hann(&steady, img_hi, sr));
        let img_rej_db = 20.0 * (wanted / img.max(1e-12)).log10();
        assert!(
            wanted > 0.2 && img_rej_db > 25.0,
            "PhaseVocoder +24 st shift must reject bin 36/44 sideband images (wanted={wanted:.4}, rej={img_rej_db:.1} dB)"
        );
    }

    // 9. Large downward shift (-24 semitones, 0.25x) on bin 1 (93.75 Hz @ 48 kHz/512 -> 23.4375 Hz)
    // must preserve the positive sub-bin output energy rather than discarding destination bin 0.
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(-24.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: false,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let f_in = sr / n; // 93.75 Hz (bin 1)
        let f_out = f_in * 0.25; // 23.4375 Hz
        let mut audio = vec![0.0_f32; 16_384 * 2];
        for i in 0..16_384 {
            let v = (std::f64::consts::TAU * f_in * i as f64 / sr).sin() as f32 * 0.5;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let steady: Vec<f32> = audio[4096 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let low_mag = dft_mag_hann(&steady, f_out, sr);
        assert!(
            low_mag > 0.1,
            "PhaseVocoder -24 st shift on bin 1 must preserve 23.4375 Hz output energy (mag={low_mag:.4})"
        );
    }

    // 9b. Octave-down shift (-12 semitones) on bin 1 (93.75 Hz @ 48 kHz/512 -> 46.875 Hz) must
    // not let real-only DC-bin sign flips corrupt bin 1's phase increment.
    {
        let settings = PhaseVocoderSettings {
            pitch_shift: Semitones::new(-12.0).unwrap(),
            fft_size: FftSizeOption::Fft512,
            freeze: false,
            mix: norm(1.0),
        };
        let (prepared, mut state, mut history) = prepare_node(
            IrNodeKind::PhaseVocoder { settings },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let f_in = sr / n; // 93.75 Hz (bin 1)
        let f_out = f_in * 0.5; // 46.875 Hz
        let mut audio = vec![0.0_f32; 16_384 * 2];
        for i in 0..16_384 {
            let v = (std::f64::consts::TAU * f_in * i as f64 / sr).sin() as f32;
            audio[i * 2] = v;
            audio[i * 2 + 1] = v;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::phase_vocoder(
                &prepared,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut history,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let steady: Vec<f32> = audio[4096 * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f[0])
            .collect();
        let amp_46_875 = dft_mag_hann(&steady, f_out, sr) * 4.0 / steady.len() as f64;
        assert!(
            amp_46_875 > 0.6,
            "PhaseVocoder -12 st shift on bin 1 must produce strong 46.875 Hz tone rather than DC-corrupted detuning (amp={amp_46_875:.4})"
        );
    }

    // 10. Gain continuity around unity pitch: a steady bin-centered sinusoid at 0 st, +0.25 st,
    // and -0.25 st must keep matching RMS within 0.5 dB (no 4/3 = +2.5 dB jump off unity).
    {
        let mut rms_vals = Vec::new();
        for shift_st in [0.0_f32, 0.25_f32, -0.25_f32] {
            let settings = PhaseVocoderSettings {
                pitch_shift: Semitones::new(shift_st).unwrap(),
                fft_size: FftSizeOption::Fft512,
                freeze: false,
                mix: norm(1.0),
            };
            let (prepared, mut state, mut history) = prepare_node(
                IrNodeKind::PhaseVocoder { settings },
                rate,
                ExecutionScope::Global,
                ChannelLayout::Stereo,
            );
            let f_in = 8.0 * sr / n; // 750 Hz (bin 8)
            let mut audio = vec![0.0_f32; 8192 * 2];
            for i in 0..8192 {
                let v = (std::f64::consts::TAU * f_in * i as f64 / sr).sin() as f32 * 0.5;
                audio[i * 2] = v;
                audio[i * 2 + 1] = v;
            }
            for chunk in audio.chunks_mut(128) {
                let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
                inputs[0] = InputBuffer::InPlace;
                kernels::phase_vocoder(
                    &prepared,
                    &mut state,
                    &mut NodeIo {
                        assignments: Default::default(),
                        auxiliary: [None, None, None],
                        out: chunk,
                        inputs,
                        channels: ChannelLayout::Stereo,
                        history: &mut history,
                        timeline: QuantumTimeline::linear(None),
                        controls: &[],
                        ramps: &[],
                        samples: &[],
                        scripts: Default::default(),
                        sampler_maps: Default::default(),
                    },
                );
            }
            let steady: Vec<f32> = audio[2048 * 2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|f| f[0])
                .collect();
            let rms = (steady.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>()
                / steady.len() as f64)
                .sqrt();
            rms_vals.push((shift_st, rms));
        }
        let unity_rms = rms_vals[0].1;
        for (shift_st, rms) in rms_vals {
            let diff_db = 20.0 * (rms / unity_rms).log10();
            assert!(
                diff_db.abs() < 0.5,
                "PhaseVocoder steady-tone gain at {shift_st} st ({rms:.4}) diverged {diff_db:.2} dB from unity ({unity_rms:.4})"
            );
        }
    }

    // 11. Odd-bin octave-down shift (bin 17 @ 48 kHz/512, -12 st -> 8.5) must produce stable,
    // starting-phase-invariant RMS without hop-to-hop bin ping-ponging.
    {
        let mut phase_rms = Vec::new();
        for start_phase in [0.0_f64, 0.3, 0.7, 1.3] {
            let settings = PhaseVocoderSettings {
                pitch_shift: Semitones::new(-12.0).unwrap(),
                fft_size: FftSizeOption::Fft512,
                freeze: false,
                mix: norm(1.0),
            };
            let (prepared, mut state, mut history) = prepare_node(
                IrNodeKind::PhaseVocoder { settings },
                rate,
                ExecutionScope::Global,
                ChannelLayout::Stereo,
            );
            let f_in = 17.0 * sr / n;
            let mut audio = vec![0.0_f32; 8192 * 2];
            for i in 0..8192 {
                let v =
                    (std::f64::consts::TAU * f_in * i as f64 / sr + start_phase).sin() as f32 * 0.5;
                audio[i * 2] = v;
                audio[i * 2 + 1] = v;
            }
            for chunk in audio.chunks_mut(128) {
                let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
                inputs[0] = InputBuffer::InPlace;
                kernels::phase_vocoder(
                    &prepared,
                    &mut state,
                    &mut NodeIo {
                        assignments: Default::default(),
                        auxiliary: [None, None, None],
                        out: chunk,
                        inputs,
                        channels: ChannelLayout::Stereo,
                        history: &mut history,
                        timeline: QuantumTimeline::linear(None),
                        controls: &[],
                        ramps: &[],
                        samples: &[],
                        scripts: Default::default(),
                        sampler_maps: Default::default(),
                    },
                );
            }
            let steady: Vec<f32> = audio[2048 * 2..]
                .as_chunks::<2>()
                .0
                .iter()
                .map(|f| f[0])
                .collect();
            let rms = (steady.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>()
                / steady.len() as f64)
                .sqrt();
            phase_rms.push((start_phase, rms));
        }
        let ref_rms = phase_rms[0].1;
        for (start_phase, rms) in phase_rms {
            let diff_db = 20.0 * (rms / ref_rms).log10();
            assert!(
                diff_db.abs() < 0.25,
                "PhaseVocoder bin-17 -12 st RMS must be starting-phase-invariant (phase={start_phase}, rms={rms:.4}, ref={ref_rms:.4}, diff={diff_db:.2} dB)"
            );
        }
    }
}

// ============================================================================
// Falsifier 6 (A3.6): FormantFilter vowel_cv stability + formant -3 dB BW
// ============================================================================
#[test]
fn a3_6_formant_filter_vowel_cv_is_stable_and_bandwidth_matches_spec() {
    let rate = SampleRate::DVD_QUALITY;
    let sr = f64::from(rate.as_f32());

    // 1. Constant vowel_cv=0.2 on vowel=0.2 must equal static vowel=0.3 across 4 quanta.
    let settings_cv = FormantFilterSettings {
        vowel: norm(0.2),
        resonance: norm(0.0),
        cutoff: hz(1000.0),
        mix: norm(1.0),
    };
    let settings_static = FormantFilterSettings {
        vowel: norm(0.3),
        ..settings_cv
    };
    let (p_cv, mut s_cv, mut h_cv) = prepare_node(
        IrNodeKind::FormantFilter {
            settings: settings_cv,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let (p_st, mut s_st, mut h_st) = prepare_node(
        IrNodeKind::FormantFilter {
            settings: settings_static,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let cv_buf = [0.2_f32; 64];
    for b in 0..4 {
        let mut inp = [0.0_f32; 64];
        for i in 0..64 {
            inp[i] = ((b * 64 + i) as f32 * 0.13).sin();
        }
        let mut out_cv = [0.0_f32; 64];
        let mut out_st = [0.0_f32; 64];
        let mut in_cv = [InputBuffer::Unpatched; MAX_INPUTS];
        in_cv[0] = InputBuffer::Patched(&inp);
        in_cv[1] = InputBuffer::Patched(&cv_buf);
        let mut in_st = [InputBuffer::Unpatched; MAX_INPUTS];
        in_st[0] = InputBuffer::Patched(&inp);
        kernels::formant_filter(
            &p_cv,
            &mut s_cv,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out_cv,
                inputs: in_cv,
                channels: ChannelLayout::Mono,
                history: &mut h_cv,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        kernels::formant_filter(
            &p_st,
            &mut s_st,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out_st,
                inputs: in_st,
                channels: ChannelLayout::Mono,
                history: &mut h_st,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        for i in 0..64 {
            assert!(
                (out_cv[i] - out_st[i]).abs() < 1e-5,
                "FormantFilter vowel_cv drifted at block {b} frame {i}: {} vs {}",
                out_cv[i],
                out_st[i]
            );
        }
    }

    // 2. Measure -3 dB bandwidth of FormantFilter around /i/ F1 (vowel = 0.5 -> F1 = 270 Hz, bw = 60 Hz).
    let settings_i = FormantFilterSettings {
        vowel: norm(0.5),
        resonance: norm(0.0),
        cutoff: hz(1000.0),
        mix: norm(1.0),
    };
    let (p_i, _, _) = prepare_node(
        IrNodeKind::FormantFilter {
            settings: settings_i,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let probe_gain = |freq_hz: f64| -> f64 {
        let mut st = NodeState::initial(&p_i);
        let mut out = vec![0.0_f32; 4096];
        for (b, chunk) in out.chunks_mut(64).enumerate() {
            let mut inp = [0.0_f32; 64];
            for i in 0..64 {
                inp[i] = (std::f64::consts::TAU * freq_hz * (b * 64 + i) as f64 / sr).sin() as f32;
            }
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&inp);
            kernels::formant_filter(
                &p_i,
                &mut st,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut [],
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let tail = &out[2048..];
        (tail.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / tail.len() as f64).sqrt()
    };
    let peak = probe_gain(270.0);
    let target = peak * std::f64::consts::FRAC_1_SQRT_2;
    let mut lo = 270.0;
    while lo > 150.0 && probe_gain(lo) > target {
        lo -= 2.0;
    }
    let mut hi = 270.0;
    while hi < 400.0 && probe_gain(hi) > target {
        hi += 2.0;
    }
    let measured_bw = hi - lo;
    assert!(
        (measured_bw - 60.0).abs() <= 15.0,
        "FormantFilter /i/ F1 -3 dB bandwidth {measured_bw:.1} Hz must be within 25% of 60 Hz (lo={lo}, hi={hi})"
    );

    // 3. Also verify VoiceSynth /i/ F1 energy spread (wider than the buggy ~2 Hz sin(w) filter).
    // VoiceSynth: vowel=0.5 (/i/, F1 = 270 Hz, BW1 = 60 Hz, F2 = 2140 Hz) driven at f0 = 10 Hz
    // produces harmonics every 10 Hz across F1 so we can measure the true -3 dB formant bandwidth.
    let vs = VoiceSynthSettings {
        vowel: norm(0.5),
        formant_shift: norm(0.5),
        breathiness: norm(0.0),
        open_quotient: norm(0.5),
        tilt: norm(0.0),
        vibrato_rate: hz(0.0),
        vibrato_depth: synth_engine_v2::quantities::PitchCents::new(0.0).unwrap(),
        unison_voices: norm(0.0),
        unison_detune: synth_engine_v2::quantities::PitchCents::new(0.0).unwrap(),
        unison_spread: norm(0.0),
        level: norm(1.0),
    };
    let (p_vs, mut s_vs, mut h_vs) = prepare_node(
        IrNodeKind::VoiceSynth { settings: vs },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut vs_out = vec![0.0_f32; 14_400]; // 300 ms = 3 full cycles at 10 Hz
    let trig = [
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(10.0).unwrap(),
        ),
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_TRIGGER,
            ParameterValue::ONE,
        ),
    ];
    for (b, chunk) in vs_out.chunks_mut(64).enumerate() {
        kernels::voice_synth(
            &p_vs,
            &mut s_vs,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut h_vs,
                timeline: QuantumTimeline::linear(None),
                controls: if b == 0 { &trig } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert!(vs_out.iter().all(|v| v.is_finite()));
    let steady_vs = &vs_out[4800..];
    let vs_peak = dft_mag_hann(steady_vs, 270.0, sr);
    assert!(vs_peak > 1e-4, "VoiceSynth F1 peak at 270 Hz too weak");
    let vs_half = vs_peak * std::f64::consts::FRAC_1_SQRT_2;
    let freqs: Vec<f64> = (18..=36).map(|k| k as f64 * 10.0).collect();
    let mags: Vec<f64> = freqs
        .iter()
        .map(|&f| dft_mag_hann(steady_vs, f, sr))
        .collect();
    // Linearly interpolate lower and upper -3 dB crossings around 270 Hz (index 9).
    let mut low_3db = freqs[0];
    for idx in (0..9).rev() {
        if mags[idx] <= vs_half {
            let frac = (vs_half - mags[idx]) / (mags[idx + 1] - mags[idx]).max(1e-12);
            low_3db = freqs[idx] + frac * (freqs[idx + 1] - freqs[idx]);
            break;
        }
    }
    let mut high_3db = freqs[freqs.len() - 1];
    for idx in 9..(freqs.len() - 1) {
        if mags[idx + 1] <= vs_half {
            let frac = (mags[idx] - vs_half) / (mags[idx] - mags[idx + 1]).max(1e-12);
            high_3db = freqs[idx] + frac * (freqs[idx + 1] - freqs[idx]);
            break;
        }
    }
    let vs_bw = high_3db - low_3db;
    assert!(
        (45.0..=75.0).contains(&vs_bw),
        "VoiceSynth F1 -3 dB bandwidth must be within 25% of 60 Hz (got {vs_bw:.1} Hz: [{low_3db:.1}, {high_3db:.1}])"
    );

    // FormantFilter sub-0.001 vowel CV transition (0.2 -> 0.201) must be invariant to
    // render block partitioning (one 64-sample block vs two 32-sample blocks).
    let ff_settings = FormantFilterSettings {
        vowel: norm(0.2),
        resonance: norm(0.7),
        cutoff: hz(1000.0),
        mix: norm(1.0),
    };
    let (p_ff64, mut s_ff64, mut h_ff64) = prepare_node(
        IrNodeKind::FormantFilter {
            settings: ff_settings,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let (p_ff32, mut s_ff32, mut h_ff32) = prepare_node(
        IrNodeKind::FormantFilter {
            settings: ff_settings,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut audio_in = [0.0_f32; 64];
    let mut cv_in = [0.2_f32; 64];
    for i in 0..64 {
        audio_in[i] = (i as f32 * 0.17).sin() * 0.5;
        if i >= 32 {
            cv_in[i] = 0.201;
        }
    }
    let mut out_64 = [0.0_f32; 64];
    let mut inputs64 = [InputBuffer::Unpatched; MAX_INPUTS];
    inputs64[0] = InputBuffer::Patched(&audio_in);
    inputs64[1] = InputBuffer::Patched(&cv_in);
    kernels::formant_filter(
        &p_ff64,
        &mut s_ff64,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut out_64,
            inputs: inputs64,
            channels: ChannelLayout::Mono,
            history: &mut h_ff64,
            timeline: QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    let mut out_32 = [0.0_f32; 64];
    for half in 0..2 {
        let range = half * 32..(half + 1) * 32;
        let mut inputs32 = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs32[0] = InputBuffer::Patched(&audio_in[range.clone()]);
        inputs32[1] = InputBuffer::Patched(&cv_in[range.clone()]);
        kernels::formant_filter(
            &p_ff32,
            &mut s_ff32,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out_32[range],
                inputs: inputs32,
                channels: ChannelLayout::Mono,
                history: &mut h_ff32,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert_eq!(
        out_64, out_32,
        "FormantFilter vowel CV modulation must be invariant to render block partitioning"
    );

    // Rapid periodic vowel_cv alternation (0.1 <-> 1.0 every 24 samples at 48 kHz) after a
    // single unit impulse must decay passively rather than pumping Direct Form I states to >1e7.
    let stab_settings = FormantFilterSettings {
        vowel: norm(0.0),
        resonance: norm(0.0),
        cutoff: hz(1000.0),
        mix: norm(1.0),
    };
    let (p_st, mut s_st, mut h_st) = prepare_node(
        IrNodeKind::FormantFilter {
            settings: stab_settings,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut stab_out = vec![0.0_f32; 2048];
    for b in 0..32 {
        let mut inp = [0.0_f32; 64];
        let mut cv = [0.0_f32; 64];
        if b == 0 {
            inp[0] = 1.0;
        }
        for i in 0..64 {
            let n = b * 64 + i;
            cv[i] = if (n / 24) % 2 == 0 { 0.1 } else { 1.0 };
        }
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&inp);
        inputs[1] = InputBuffer::Patched(&cv);
        kernels::formant_filter(
            &p_st,
            &mut s_st,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut stab_out[b * 64..(b + 1) * 64],
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_st,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let max_abs = stab_out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    let tail_abs = stab_out[1536..].iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        stab_out.iter().all(|v| v.is_finite()) && max_abs < 2.0 && tail_abs < 0.05,
        "FormantFilter must remain passive and decay under rapid alternating vowel_cv (max={max_abs}, tail={tail_abs})"
    );
}

// ============================================================================
// Falsifier 7 (A3.7): Fooglers trigger excitation and damping=1.0 LP attenuation
// ============================================================================
#[test]
fn a3_7_fooglers_rings_on_trigger_with_zero_input_and_damps_highs_at_max() {
    let rate = SampleRate::DVD_QUALITY;
    let settings = FooglersSettings {
        tap1: norm(0.1),
        tap2: norm(0.3),
        feedback: norm(0.85),
        damping: norm(0.2),
        level: norm(1.0),
    };
    let (prepared, mut state, mut history) = prepare_node(
        IrNodeKind::Fooglers { settings },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut out = vec![0.0_f32; 512];
    let trig = [TimedControl::parameter(
        QuantumOffset::ZERO,
        kernels::SAMPLER_TRIGGER,
        ParameterValue::ONE,
    )];
    for (b, chunk) in out.chunks_mut(64).enumerate() {
        kernels::fooglers(
            &prepared,
            &mut state,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: if b == 0 { &trig } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let peak = out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        peak > 0.05,
        "Fooglers trigger with zero audio input must excite the resonator (peak={peak})"
    );

    // Compare Nyquist transmission at damping=0.0 vs damping=1.0
    let nyquist_rms = |damp: f32| -> f64 {
        let s = FooglersSettings {
            tap1: norm(0.05),
            tap2: norm(0.05),
            feedback: norm(0.0),
            damping: norm(damp),
            level: norm(1.0),
        };
        let (p, mut st, mut h) = prepare_node(
            IrNodeKind::Fooglers { settings: s },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let mut buf = vec![0.0_f32; 1024];
        for (b, chunk) in buf.chunks_mut(64).enumerate() {
            let mut inp = [0.0_f32; 64];
            for i in 0..64 {
                inp[i] = if (b * 64 + i) % 2 == 0 { 1.0 } else { -1.0 };
            }
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&inp);
            kernels::fooglers(
                &p,
                &mut st,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        (buf[512..]
            .iter()
            .map(|v| f64::from(*v).powi(2))
            .sum::<f64>()
            / 512.0)
            .sqrt()
    };
    let undamped = nyquist_rms(0.0);
    let damped = nyquist_rms(1.0);
    let atten_db = 20.0 * (undamped / damped.max(1e-12)).log10();
    assert!(
        atten_db > 15.0,
        "Fooglers damping=1.0 must strongly attenuate Nyquist (got {atten_db:.1} dB; undamped={undamped}, damped={damped})"
    );
}

// ============================================================================
// Falsifier 8 (A3.8): Euclidean step 0 + external gate & TuringMachine 2-oct CV
// ============================================================================
#[test]
fn a3_8_euclidean_and_turing_machine_external_clock_step0_and_full_two_octave_cv() {
    let rate = SampleRate::DVD_QUALITY;
    // Euclidean: steps=4, pulses=1, rotation=1 -> Bjorklund pattern = [true, false, false, false]
    let euc = EuclideanSettings {
        tempo: Bpm::new(600.0).unwrap(), // samples_per_step = 1200 -> 50% gate = 600 samples
        steps: StepCount::new(4),
        pulses: StepCount::new(1),
        rotation: StepCount::new(1),
        swing: norm(0.0),
    };
    let (p_euc, mut s_euc, mut h_euc) =
        prepare_voice_control_node(IrNodeKind::Euclidean { settings: euc }, rate);
    // Drive external clock with rising edges at frames 0 and 2048.
    let mut gate_out = vec![0.0_f32; 2560];
    let mut accent_out = vec![0.0_f32; 2560];
    for b in 0..40 {
        let mut clk = [0.0_f32; 64];
        if b == 0 || b == 32 {
            clk[0] = 1.0;
        }
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&clk);
        kernels::euclidean(
            &p_euc,
            &mut s_euc,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut accent_out[b * 64..(b + 1) * 64]), None, None],
                out: &mut gate_out[b * 64..(b + 1) * 64],
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_euc,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert_eq!(
        gate_out[0], 1.0,
        "Euclidean must play step 0 on the first clock edge after reset"
    );
    assert_eq!(
        accent_out[0], 1.0,
        "Euclidean step 0 must carry downbeat accent 1.0"
    );
    assert_eq!(
        gate_out[1000], 0.0,
        "Euclidean external-clock gate must drop low after 50% pulse width rather than latching"
    );
    assert_eq!(
        gate_out[2048], 0.0,
        "Euclidean step 1 must be a rest in (4, 1)"
    );

    // TuringMachine: range=1.0, mutation=1.0, external clock every 2048 samples -> gate drops low,
    // and pitch CV spans upper octave > 1.5 (not clipped at 1.0).
    let tm = TuringMachineSettings {
        tempo: Bpm::new(600.0).unwrap(),
        mutation: norm(1.0),
        range: norm(1.0),
        scale: TuringScale::Chromatic,
        length: StepCount::new(8),
    };
    let (p_tm, mut s_tm, mut h_tm) =
        prepare_voice_control_node(IrNodeKind::TuringMachine { settings: tm }, rate);
    let mut max_cv = 0.0_f32;
    let mut saw_gate_high = false;
    let mut saw_gate_low_between_pulses = false;
    for step in 0..64 {
        for sub in 0..32 {
            let mut clk = [0.0_f32; 64];
            if sub == 0 {
                clk[0] = 1.0;
            }
            let mut cv = [0.0_f32; 64];
            let mut gate = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&clk);
            kernels::turing_machine(
                &p_tm,
                &mut s_tm,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut gate), None, None],
                    out: &mut cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_tm,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            for &v in &cv {
                max_cv = max_cv.max(v);
            }
            if step == 0 && sub == 0 && gate[0] > 0.5 {
                saw_gate_high = true;
            }
            if step == 0 && sub == 20 && gate[0] < 0.5 {
                saw_gate_low_between_pulses = true;
            }
        }
    }
    assert!(saw_gate_high, "TuringMachine gate must rise on clock edge");
    assert!(
        saw_gate_low_between_pulses,
        "TuringMachine external-clock gate must drop low rather than latching permanently"
    );
    assert!(
        max_cv > 1.5,
        "TuringMachine range=1.0 must reach upper octave >1.5 V (got max_cv={max_cv})"
    );
    // Downstream 1V/oct consumer (PadSynth) must follow TuringMachine's second-octave CV (> 1.0 V)
    // rather than clamping to +1 octave (880 Hz).
    let pad = PadSynthSettings {
        bandwidth: norm(0.1),
        tilt: norm(0.8),
        detune: norm(0.0),
        base_freq: hz(261.63),
        level: norm(1.0),
    };
    let (p_pad, mut s_pad, mut h_pad) = prepare_node(
        IrNodeKind::PadSynth { settings: pad },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let cv_high = [max_cv; 64];
    let pad_trig = [
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(440.0).unwrap(),
        ),
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_TRIGGER,
            ParameterValue::ONE,
        ),
    ];
    let mut pad_out = vec![0.0_f32; 4096];
    for (b, chunk) in pad_out.chunks_mut(64).enumerate() {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&cv_high);
        kernels::pad_synth(
            &p_pad,
            &mut s_pad,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_pad,
                timeline: QuantumTimeline::linear(None),
                controls: if b == 0 { &pad_trig } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let expected_hz = 440.0 * 2.0_f64.powf(f64::from(max_cv));
    let measured_hz = find_peak_hz(
        &pad_out[1024..],
        expected_hz - 100.0,
        expected_hz + 100.0,
        2.0,
        48_000.0,
    );
    assert!(
        (measured_hz - expected_hz).abs() < 15.0 && measured_hz > 1100.0,
        "PadSynth must track TuringMachine CV={max_cv:.3} (>1 oct) to ~{expected_hz:.1} Hz (got {measured_hz:.1} Hz)"
    );

    // Fast external clock (every 2000 samples at 48 kHz while internal tempo is 120 BPM / 3000-sample half-step):
    // consecutive pulses on both Euclidean (4/4) and TuringMachine must stay cleanly separated (no latching/merging).
    let euc_fast = EuclideanSettings {
        tempo: Bpm::new(120.0).unwrap(),
        steps: StepCount::new(4),
        pulses: StepCount::new(4),
        rotation: StepCount::new(0),
        swing: norm(0.0),
    };
    let (p_ef, mut s_ef, mut h_ef) =
        prepare_voice_control_node(IrNodeKind::Euclidean { settings: euc_fast }, rate);
    let tm_fast = TuringMachineSettings {
        tempo: Bpm::new(120.0).unwrap(),
        mutation: norm(0.0),
        range: norm(1.0),
        scale: TuringScale::Chromatic,
        length: StepCount::new(8),
    };
    let (p_tf, mut s_tf, mut h_tf) =
        prepare_voice_control_node(IrNodeKind::TuringMachine { settings: tm_fast }, rate);
    let total_fast = 8_000usize; // 4 external edges at 0, 2000, 4000, 6000
    let mut euc_gates = vec![0.0_f32; total_fast];
    let mut tm_gates = vec![0.0_f32; total_fast];
    for chunk_idx in 0..(total_fast / 64) {
        let base = chunk_idx * 64;
        let mut clk = [0.0_f32; 64];
        for i in 0..64 {
            if (base + i).is_multiple_of(2000) {
                clk[i] = 1.0;
            }
        }
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&clk);
        let mut dummy_acc = [0.0_f32; 64];
        kernels::euclidean(
            &p_ef,
            &mut s_ef,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut dummy_acc), None, None],
                out: &mut euc_gates[base..base + 64],
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_ef,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        let mut dummy_cv = [0.0_f32; 64];
        kernels::turing_machine(
            &p_tf,
            &mut s_tf,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut tm_gates[base..base + 64]), None, None],
                out: &mut dummy_cv,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_tf,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    for edge in 0..4 {
        let start = edge * 2000;
        assert_eq!(
            euc_gates[start], 1.0,
            "Euclidean fast external pulse {edge} must rise"
        );
        assert!(
            euc_gates[start..start + 2000].contains(&0.0),
            "Euclidean fast external pulse {edge} must drop low before next edge"
        );
        assert_eq!(
            tm_gates[start], 1.0,
            "TuringMachine fast external pulse {edge} must rise"
        );
        assert!(
            tm_gates[start..start + 2000].contains(&0.0),
            "TuringMachine fast external pulse {edge} must drop low before next edge"
        );
    }

    // Sub-10ms fast external clock from the very first two pulses (edges at 0, 240, 480, 720)
    // AND sudden mid-stream tempo jump (0, 2000, 2240, 2480): every clock edge must produce a
    // distinct rising edge on both Euclidean and TuringMachine.
    for edges in [
        &[0usize, 240, 480, 720][..],
        &[0usize, 2000, 2240, 2480][..],
    ] {
        let (p_e2, mut s_e2, mut h_e2) =
            prepare_voice_control_node(IrNodeKind::Euclidean { settings: euc_fast }, rate);
        let (p_t2, mut s_t2, mut h_t2) =
            prepare_voice_control_node(IrNodeKind::TuringMachine { settings: tm_fast }, rate);
        let total = (edges[edges.len() - 1] + 512).next_multiple_of(64);
        let mut eg = vec![0.0_f32; total];
        let mut tg = vec![0.0_f32; total];
        for chunk_idx in 0..(total / 64) {
            let base = chunk_idx * 64;
            let mut clk = [0.0_f32; 64];
            for i in 0..64 {
                if edges.contains(&(base + i)) {
                    clk[i] = 1.0;
                }
            }
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&clk);
            let mut dummy_acc = [0.0_f32; 64];
            kernels::euclidean(
                &p_e2,
                &mut s_e2,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut dummy_acc), None, None],
                    out: &mut eg[base..base + 64],
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_e2,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            let mut dummy_cv = [0.0_f32; 64];
            kernels::turing_machine(
                &p_t2,
                &mut s_t2,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut tg[base..base + 64]), None, None],
                    out: &mut dummy_cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_t2,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let count_edges = |sig: &[f32]| -> usize {
            let mut prev = 0.0_f32;
            let mut n = 0usize;
            for &v in sig {
                if v > 0.5 && prev <= 0.5 {
                    n += 1;
                }
                prev = v;
            }
            n
        };
        assert_eq!(
            count_edges(&eg),
            edges.len(),
            "Euclidean must emit one distinct rising edge per clock trigger for {edges:?}"
        );
        assert_eq!(
            count_edges(&tg),
            edges.len(),
            "TuringMachine must emit one distinct rising edge per clock trigger for {edges:?}"
        );
    }

    // Simultaneous SAMPLER_TRIGGER + external clock rising edge while prior measured gate
    // is still high (edges at 0, 2000, 2240 with note retrigger at 2240): both Euclidean and
    // TuringMachine must insert a 1-sample low break so all 3 steps produce distinct rising edges.
    {
        let (p_er, mut s_er, mut h_er) =
            prepare_voice_control_node(IrNodeKind::Euclidean { settings: euc_fast }, rate);
        let (p_tr, mut s_tr, mut h_tr) =
            prepare_voice_control_node(IrNodeKind::TuringMachine { settings: tm_fast }, rate);
        let edges = [0usize, 2000, 2240];
        let total = 3072usize;
        let mut eg = vec![0.0_f32; total];
        let mut tg = vec![0.0_f32; total];
        for chunk_idx in 0..(total / 64) {
            let base = chunk_idx * 64;
            let mut clk = [0.0_f32; 64];
            for i in 0..64 {
                if edges.contains(&(base + i)) {
                    clk[i] = 1.0;
                }
            }
            let retrigger = [TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            )];
            let controls = if base == 2240 { &retrigger[..] } else { &[] };
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&clk);
            let mut dummy_acc = [0.0_f32; 64];
            kernels::euclidean(
                &p_er,
                &mut s_er,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut dummy_acc), None, None],
                    out: &mut eg[base..base + 64],
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_er,
                    timeline: QuantumTimeline::linear(None),
                    controls,
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            let mut dummy_cv = [0.0_f32; 64];
            kernels::turing_machine(
                &p_tr,
                &mut s_tr,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut tg[base..base + 64]), None, None],
                    out: &mut dummy_cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_tr,
                    timeline: QuantumTimeline::linear(None),
                    controls,
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let count_edges = |sig: &[f32]| -> usize {
            let mut prev = 0.0_f32;
            let mut n = 0usize;
            for &v in sig {
                if v > 0.5 && prev <= 0.5 {
                    n += 1;
                }
                prev = v;
            }
            n
        };
        assert_eq!(
            count_edges(&eg),
            3,
            "Euclidean must preserve gate separation when SAMPLER_TRIGGER coincides with external clock edge"
        );
        assert_eq!(
            count_edges(&tg),
            3,
            "TuringMachine must preserve gate separation when SAMPLER_TRIGGER coincides with external clock edge"
        );
    }

    // Slow external clock (period = 24,000 samples @ 48 kHz with 120 BPM internal tempo = 6,000
    // samples/step): once measured on the 2nd pulse, gate width must follow ~50% of the measured
    // external period (12,000 samples), not be capped at half the internal step (3,000 samples).
    {
        let (p_es, mut s_es, mut h_es) =
            prepare_voice_control_node(IrNodeKind::Euclidean { settings: euc_fast }, rate);
        let (p_ts, mut s_ts, mut h_ts) =
            prepare_voice_control_node(IrNodeKind::TuringMachine { settings: tm_fast }, rate);
        let total = 48_000usize; // edges at 0 and 24,000
        let mut eg = vec![0.0_f32; total];
        let mut tg = vec![0.0_f32; total];
        for chunk_idx in 0..(total / 64) {
            let base = chunk_idx * 64;
            let mut clk = [0.0_f32; 64];
            for i in 0..64 {
                if (base + i) == 0 || (base + i) == 24_000 {
                    clk[i] = 1.0;
                }
            }
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&clk);
            let mut dummy_acc = [0.0_f32; 64];
            kernels::euclidean(
                &p_es,
                &mut s_es,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut dummy_acc), None, None],
                    out: &mut eg[base..base + 64],
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_es,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            let mut dummy_cv = [0.0_f32; 64];
            kernels::turing_machine(
                &p_ts,
                &mut s_ts,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut tg[base..base + 64]), None, None],
                    out: &mut dummy_cv,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_ts,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let euc_high = eg[24_000..48_000].iter().filter(|&&v| v > 0.5).count();
        let tm_high = tg[24_000..48_000].iter().filter(|&&v| v > 0.5).count();
        assert_eq!(
            euc_high, 12_000,
            "Euclidean measured external clock gate width must be 50% of 24,000-sample period (got {euc_high})"
        );
        assert_eq!(
            tm_high, 12_000,
            "TuringMachine measured external clock gate width must be 50% of 24,000-sample period (got {tm_high})"
        );
    }

    // Sustained-high external clock with a single rising edge and no second edge must drop low
    // after the fallback half-step duration rather than latching indefinitely.
    let (p_es, mut s_es, mut h_es) =
        prepare_voice_control_node(IrNodeKind::Euclidean { settings: euc_fast }, rate);
    let (p_ts, mut s_ts, mut h_ts) =
        prepare_voice_control_node(IrNodeKind::TuringMachine { settings: tm_fast }, rate);
    let high_clk = [1.0_f32; 64];
    let mut es_tail = 1.0_f32;
    let mut ts_tail = 1.0_f32;
    for b in 0..80 {
        // 80 * 64 = 5120 frames > 3000-sample fallback half-step at 120 BPM / 48 kHz
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&high_clk);
        let mut eg = [0.0_f32; 64];
        let mut ea = [0.0_f32; 64];
        kernels::euclidean(
            &p_es,
            &mut s_es,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut ea), None, None],
                out: &mut eg,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_es,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        let mut tc = [0.0_f32; 64];
        let mut tg = [0.0_f32; 64];
        kernels::turing_machine(
            &p_ts,
            &mut s_ts,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut tg), None, None],
                out: &mut tc,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_ts,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        if b == 79 {
            es_tail = eg[63];
            ts_tail = tg[63];
        }
    }
    assert_eq!(
        es_tail, 0.0,
        "Euclidean sustained-high external clock must drop low rather than latching"
    );
    assert_eq!(
        ts_tail, 0.0,
        "TuringMachine sustained-high external clock must drop low rather than latching"
    );
}

// ============================================================================
// Falsifier 9 (A3.9): BodyResonance RBJ bandpass Nyquist zero
// ============================================================================
#[test]
fn a3_9_body_resonance_attenuates_nyquist_to_zero() {
    let rate = SampleRate::DVD_QUALITY;
    let settings = BodyResonanceSettings {
        freq: hz(400.0),
        size: norm(0.4),
        bright: norm(0.5),
        resonance: norm(0.6),
        mix: norm(1.0),
    };
    let (prepared, mut state, mut history) = prepare_node(
        IrNodeKind::BodyResonance { settings },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut out = vec![0.0_f32; 2048];
    for (b, chunk) in out.chunks_mut(64).enumerate() {
        let mut inp = [0.0_f32; 64];
        for i in 0..64 {
            inp[i] = if (b * 64 + i) % 2 == 0 { 1.0 } else { -1.0 };
        }
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&inp);
        kernels::body_resonance(
            &prepared,
            &mut state,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let tail_peak = out[1024..].iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        tail_peak < 1e-4,
        "BodyResonance RBJ bandpass must have a zero at Nyquist (tail_peak={tail_peak})"
    );
}

// ============================================================================
// Falsifier 10 (A3.10): Compressor silence-floor init/reset (-120 dBFS)
// ============================================================================
#[test]
fn a3_10_compressor_has_zero_gain_reduction_on_quiet_audio_after_startup_and_reset() {
    let rate = SampleRate::DVD_QUALITY;
    let settings = CompressorSettings::new(
        Decibels::new(-20.0).unwrap(),
        Ratio::new(10.0).unwrap(),
        ms(1.0),
        ms(200.0),
        Decibels::new(0.0).unwrap(),
        norm(1.0),
        CompressorDetector::Internal,
    )
    .unwrap();
    let (prepared, mut state, mut history) = prepare_node(
        IrNodeKind::Compressor { settings },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    // -40 dBFS quiet signal (0.01) well below -20 dB threshold.
    let quiet = [0.01_f32; 128];
    let mut out = [0.0_f32; 128];
    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
    inputs[0] = InputBuffer::Patched(&quiet);
    kernels::compressor(
        &prepared,
        &mut state,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut out,
            inputs,
            channels: ChannelLayout::Stereo,
            history: &mut history,
            timeline: QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    for (i, (&a, &b)) in out.iter().zip(&quiet).enumerate() {
        assert!(
            (a - b).abs() < 1e-6,
            "Compressor applied false startup gain reduction at sample {i}: {a} vs {b}"
        );
    }

    // Drive loud audio to push envelope up, then RESET at frame 0 and feed -40 dBFS again.
    let loud = [1.0_f32; 128];
    inputs[0] = InputBuffer::Patched(&loud);
    for _ in 0..20 {
        kernels::compressor(
            &prepared,
            &mut state,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut history,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let reset = [TimedControl::parameter(
        QuantumOffset::ZERO,
        ControlIndex::RESET,
        ParameterValue::ZERO,
    )];
    inputs[0] = InputBuffer::Patched(&quiet);
    kernels::compressor(
        &prepared,
        &mut state,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut out,
            inputs,
            channels: ChannelLayout::Stereo,
            history: &mut history,
            timeline: QuantumTimeline::linear(None),
            controls: &reset,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    for (i, (&a, &b)) in out.iter().zip(&quiet).enumerate() {
        assert!(
            (a - b).abs() < 1e-6,
            "Compressor applied false post-RESET gain reduction at sample {i}: {a} vs {b}"
        );
    }
}

// ============================================================================
// Falsifier 11 (A3.11–A3.15): ShimmerReverb, GranularFx, BbdDelay, MathOsc,
// SidOscillator, Flanger, Waveshaper::Chebyshev, Foldback, Convolver stereo RMS
// ============================================================================
#[test]
fn a3_11_to_a3_15_core_dsp_fixes_hold() {
    let rate = SampleRate::DVD_QUALITY;
    let sr = f64::from(rate.as_f32());

    // 1. GranularFx position=0.5 emits audible wet output within 0.25 s + exact RESET determinism.
    let gfx = GranularFxSettings {
        buffer: sec(4.0),
        grain_size: ms(40.0),
        density: norm(0.9),
        position: norm(0.5),
        pos_spread: norm(0.0),
        pitch_spread: norm(0.2),
        pan_spread: norm(0.5),
        freeze: false,
        mix: norm(1.0),
    };
    let (p_gfx, mut s_gfx, mut h_gfx) = prepare_node(
        IrNodeKind::GranularFx { settings: gfx },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let frames = 12_000; // 0.25 s (vs old 2.0 s startup silence)
    let mut audio = vec![0.0_f32; frames * 2];
    for i in 0..frames {
        let v = (std::f64::consts::TAU * 440.0 * i as f64 / sr).sin() as f32 * 0.5;
        audio[i * 2] = v;
        audio[i * 2 + 1] = v;
    }
    let dry_gfx = audio.clone();
    for chunk in audio.chunks_mut(128) {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::granular_fx(
            &p_gfx,
            &mut s_gfx,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_gfx,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert!(
        audio.iter().any(|v| v.abs() > 0.05),
        "GranularFx position=0.5 must emit live audio well before 0.25 s"
    );
    // RESET determinism
    let mut audio_reset = dry_gfx.clone();
    let reset = [TimedControl::parameter(
        QuantumOffset::ZERO,
        ControlIndex::RESET,
        ParameterValue::ZERO,
    )];
    for (idx, chunk) in audio_reset.chunks_mut(128).enumerate() {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::granular_fx(
            &p_gfx,
            &mut s_gfx,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_gfx,
                timeline: QuantumTimeline::linear(None),
                controls: if idx == 0 { &reset } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert_eq!(
        audio, audio_reset,
        "GranularFx must be bit-exact after RESET"
    );
    // Slow grains at position=0.0 (oldest end of buffer) must never be overtaken by the write cursor.
    let gfx_slow = GranularFxSettings {
        buffer: sec(0.5), // 24,000 frames at 48 kHz
        grain_size: ms(120.0),
        density: norm(1.0),
        position: norm(0.0),
        pos_spread: norm(0.0),
        pitch_spread: norm(1.0), // speeds down to 0.5x
        pan_spread: norm(0.0),
        freeze: false,
        mix: norm(1.0),
    };
    let (p_gs, mut s_gs, mut h_gs) = prepare_node(
        IrNodeKind::GranularFx { settings: gfx_slow },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let fill_frames = 24_000usize;
    let probe_frames = 4_800usize; // 100 ms after polarity flip
    let mut gs_audio = vec![0.5_f32; (fill_frames + probe_frames) * 2];
    gs_audio[fill_frames * 2..].fill(-1.0);
    for chunk in gs_audio.chunks_mut(128) {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::granular_fx(
            &p_gs,
            &mut s_gs,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_gs,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let min_probe = gs_audio[fill_frames * 2..]
        .iter()
        .copied()
        .fold(f32::INFINITY, f32::min);
    let max_probe = gs_audio[fill_frames * 2..]
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_probe > 0.1 && min_probe >= -1e-6,
        "GranularFx slow grain at position=1.0 must emit old +0.5 audio without write-cursor overtake (min={min_probe}, max={max_probe})"
    );
    // Runtime freeze after only 50 ms of live audio with 100 ms grains must keep sustaining audio.
    let gfx_short_freeze = GranularFxSettings {
        buffer: sec(1.0),
        grain_size: ms(100.0),
        density: norm(0.9),
        position: norm(0.5),
        pos_spread: norm(0.0),
        pitch_spread: norm(0.0),
        pan_spread: norm(0.0),
        freeze: false,
        mix: norm(1.0),
    };
    let (p_gf, mut s_gf, mut h_gf) = prepare_node(
        IrNodeKind::GranularFx {
            settings: gfx_short_freeze,
        },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let live_frames = 2_432usize; // ~50.7 ms (< 100 ms grain_size)
    let frozen_frames = 9_600usize; // 200 ms after runtime freeze
    let mut gf_audio = vec![0.0_f32; (live_frames + frozen_frames) * 2];
    for i in 0..live_frames {
        let v = (std::f64::consts::TAU * 440.0 * i as f64 / sr).sin() as f32 * 0.5;
        gf_audio[i * 2] = v;
        gf_audio[i * 2 + 1] = v;
    }
    let freeze_ramp = [1.0_f32; 64];
    let live_quanta = live_frames / 64;
    for (q, chunk) in gf_audio.chunks_mut(128).enumerate() {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::granular_fx(
            &p_gf,
            &mut s_gf,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_gf,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: if q >= live_quanta { &freeze_ramp } else { &[] },
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let late_frozen_peak = gf_audio[(live_frames + 6_400) * 2..]
        .iter()
        .fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        late_frozen_peak > 0.05,
        "GranularFx runtime freeze after 50 ms capture with 100 ms grains must sustain audible output (late peak={late_frozen_peak})"
    );
    // Freeze transition at position=1.0 (newest end) on a full buffer: previously-live grains riding
    // right behind `*cursor` must NOT cross the now-stationary cursor into oldest (-1.0) audio.
    let gfx_seam = GranularFxSettings {
        buffer: sec(1.0),
        grain_size: ms(20.0),
        density: norm(0.9),
        position: norm(1.0),
        pos_spread: norm(0.0),
        pitch_spread: norm(0.0),
        pan_spread: norm(0.0),
        freeze: false,
        mix: norm(1.0),
    };
    let (p_gm, mut s_gm, mut h_gm) = prepare_node(
        IrNodeKind::GranularFx { settings: gfx_seam },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let old_frames = 45_632usize; // ~950 ms of -1.0 (oldest audio right ahead of cursor)
    let fresh_frames = 2_432usize; // ~50 ms of +0.5 (newest audio right behind cursor)
    let after_frames = 2_432usize; // ~50 ms frozen transition window
    let mut gm_audio = vec![0.0_f32; (old_frames + fresh_frames + after_frames) * 2];
    gm_audio[..old_frames * 2].fill(-1.0);
    gm_audio[old_frames * 2..(old_frames + fresh_frames) * 2].fill(0.5);
    let freeze_at_q = (old_frames + fresh_frames) / 64;
    for (q, chunk) in gm_audio.chunks_mut(128).enumerate() {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::granular_fx(
            &p_gm,
            &mut s_gm,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_gm,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: if q >= freeze_at_q { &freeze_ramp } else { &[] },
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let trans_slice = &gm_audio[(old_frames + fresh_frames) * 2..];
    let min_trans = trans_slice.iter().copied().fold(f32::INFINITY, f32::min);
    let max_trans = trans_slice
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_trans > 0.1 && min_trans >= -1e-6,
        "GranularFx freeze transition at position=0.0 must not cross cursor into oldest -1.0 audio (min={min_trans}, max={max_trans})"
    );
    // Verify smooth click-free transition at the exact freeze boundary (no abrupt drop from Hann peak to 0).
    let boundary_idx = (old_frames + fresh_frames) * 2;
    let max_step = gm_audio[boundary_idx - 16..boundary_idx + 128]
        .as_chunks::<2>()
        .0
        .windows(2)
        .map(|w| (w[1][0] - w[0][0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        max_step < 0.15,
        "GranularFx freeze transition at position=0.0 must fade smoothly rather than clicking (max_step={max_step})"
    );
    // Same freeze transition with pitch_spread=1.0 (fast grains up to 2.0x speed crossing cursor
    // in a single step): fast grains must still retreat from newest +0.5 audio, never oldest -1.0.
    let gfx_fast_seam = GranularFxSettings {
        pitch_spread: norm(1.0),
        ..gfx_seam
    };
    let (p_gf2, mut s_gf2, mut h_gf2) = prepare_node(
        IrNodeKind::GranularFx {
            settings: gfx_fast_seam,
        },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let mut gf2_audio = vec![0.0_f32; (old_frames + fresh_frames + after_frames) * 2];
    gf2_audio[..old_frames * 2].fill(-1.0);
    gf2_audio[old_frames * 2..(old_frames + fresh_frames) * 2].fill(0.5);
    for (q, chunk) in gf2_audio.chunks_mut(128).enumerate() {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::granular_fx(
            &p_gf2,
            &mut s_gf2,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_gf2,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: if q >= freeze_at_q { &freeze_ramp } else { &[] },
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let fast_min = gf2_audio[boundary_idx..boundary_idx + 256]
        .iter()
        .copied()
        .fold(f32::INFINITY, f32::min);
    assert!(
        fast_min >= -1e-6,
        "GranularFx fast grain (pitch_spread=1.0) freeze transition must retreat into newest +0.5 audio (min={fast_min})"
    );
    // Full-buffer frozen playback at position=0.0 (oldest end) must stay audible (must not alias
    // onto cursor), AND releasing freeze (unfreeze) with slow grains near position=0.0 must not
    // read newly overwritten -1.0 audio mid-grain.
    let gfx_pos1 = GranularFxSettings {
        buffer: sec(0.5),
        grain_size: ms(120.0),
        density: norm(1.0),
        position: norm(0.0),
        pos_spread: norm(0.0),
        pitch_spread: norm(1.0),
        pan_spread: norm(0.0),
        freeze: false,
        mix: norm(1.0),
    };
    let (p_g1, mut s_g1, mut h_g1) = prepare_node(
        IrNodeKind::GranularFx { settings: gfx_pos1 },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let fill_q = 24_000usize / 64; // 500 ms live +0.5 fills buffer completely
    let frozen_q = 12_032usize / 64; // ~250 ms frozen at position=1.0
    let unfreeze_q = 4_800usize / 64; // 100 ms resumed live capture with -1.0 input
    let total_g1_frames = (fill_q + frozen_q + unfreeze_q) * 64;
    let mut g1_audio = vec![0.5_f32; total_g1_frames * 2];
    g1_audio[(fill_q + frozen_q) * 64 * 2..].fill(-1.0);
    for (q, chunk) in g1_audio.chunks_mut(128).enumerate() {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        let is_frozen = q >= fill_q && q < fill_q + frozen_q;
        kernels::granular_fx(
            &p_g1,
            &mut s_g1,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_g1,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: if is_frozen { &freeze_ramp } else { &[] },
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let frozen_tail = &g1_audio[(fill_q + frozen_q / 2) * 64 * 2..(fill_q + frozen_q) * 64 * 2];
    let frozen_pos1_peak = frozen_tail.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        frozen_pos1_peak > 0.1,
        "GranularFx frozen at position=1.0 on full buffer must stay audible (peak={frozen_pos1_peak})"
    );
    let unfreeze_slice = &g1_audio[(fill_q + frozen_q) * 64 * 2..];
    let unfreeze_min = unfreeze_slice.iter().copied().fold(f32::INFINITY, f32::min);
    assert!(
        unfreeze_min >= -1e-6,
        "GranularFx unfreeze near position=1.0 must retire slow grains before cursor overwrites them (min={unfreeze_min})"
    );

    // 2. BbdDelay RESET determinism with clock_noise=1.0 + +0.5 ms headroom at time=1.0 s.
    let bbd_max = BbdDelaySettings {
        time: sec(1.0),
        feedback: norm(0.5),
        tone: norm(0.5),
        wow_flutter: norm(1.0),
        clock_noise: norm(1.0),
        mix: norm(1.0),
    };
    let (p_bbd_max, _, _) = prepare_node(
        IrNodeKind::BbdDelay { settings: bbd_max },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    assert!(
        kernels::history_frames(&p_bbd_max) > 48_024,
        "BbdDelay at 48 kHz must include +0.5 ms modulation headroom above 48,000 frames"
    );
    // Use 10 ms delay (480 frames) and render 1024 frames so the delayed + clock-noise output is
    // demonstrably audible and non-silent on both runs.
    let bbd = BbdDelaySettings {
        time: sec(0.01),
        ..bbd_max
    };
    let (p_bbd, mut s_bbd, mut h_bbd) = prepare_node(
        IrNodeKind::BbdDelay { settings: bbd },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let bbd_in = [0.25_f32; 128];
    let mut bbd_first = vec![0.0_f32; 1024 * 2];
    let mut bbd_second = vec![0.0_f32; 1024 * 2];
    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
    inputs[0] = InputBuffer::Patched(&bbd_in);
    for chunk in bbd_first.chunks_mut(128) {
        kernels::bbd_delay(
            &p_bbd,
            &mut s_bbd,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_bbd,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let bbd_audible_peak = bbd_first[512 * 2..]
        .iter()
        .fold(0.0_f32, |m, v| m.max(v.abs()));
    assert!(
        bbd_audible_peak > 0.05,
        "BbdDelay RESET test must compare demonstrably audible delayed output (peak={bbd_audible_peak})"
    );
    for (q, chunk) in bbd_second.chunks_mut(128).enumerate() {
        kernels::bbd_delay(
            &p_bbd,
            &mut s_bbd,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_bbd,
                timeline: QuantumTimeline::linear(None),
                controls: if q == 0 { &reset } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert_eq!(
        bbd_first, bbd_second,
        "BbdDelay audible delayed+noise output must be bit-exact after RESET"
    );

    // 3. MathOscillator::Logistic does not deadlock at a=1.0; SuperSaw beats/detunes.
    let log_settings = MathOscillatorSettings {
        algorithm: MathAlgo::Logistic,
        frequency: hz(440.0),
        param_a: norm(1.0),
        param_b: norm(1.0),
        param_c: norm(0.5),
        level: gain(1.0),
        glide_time: sec(0.0),
    };
    let (p_log, mut s_log, mut h_log) = prepare_node(
        IrNodeKind::MathOscillator {
            settings: log_settings,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut log_out = vec![0.0_f32; 256];
    for chunk in log_out.chunks_mut(64) {
        kernels::math_oscillator(
            &p_log,
            &mut s_log,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut h_log,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let min_v = log_out[64..].iter().copied().fold(f32::INFINITY, f32::min);
    let max_v = log_out[64..]
        .iter()
        .copied()
        .fold(f32::NEG_INFINITY, f32::max);
    assert!(
        max_v - min_v > 0.5,
        "MathOscillator::Logistic at a=1.0 must stay chaotic rather than deadlocking (min={min_v}, max={max_v})"
    );
    // Modulated param_a (0.73 for 64 samples, then 1.0) previously hit f32 absorbing 0.0
    // at sample 114 and stuck at permanent -1.0 DC; recurrence must stay chaotic.
    {
        let (p_mod, mut s_mod, mut h_mod) = prepare_node(
            IrNodeKind::MathOscillator {
                settings: log_settings,
            },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let mut mod_out = vec![0.0_f32; 512];
        let cv_073 = [-0.54_f32; 64]; // param_a = 1.0 + (-0.54 * 0.5) = 0.73
        for (b, chunk) in mod_out.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            if b == 0 {
                inputs[1] = InputBuffer::Patched(&cv_073);
            }
            kernels::math_oscillator(
                &p_mod,
                &mut s_mod,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_mod,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let tail_min = mod_out[256..].iter().copied().fold(f32::INFINITY, f32::min);
        let tail_max = mod_out[256..]
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            tail_max - tail_min > 0.5,
            "MathOscillator::Logistic must not deadlock after param_a 0.73->1.0 modulation (tail min={tail_min}, max={tail_max})"
        );
    }
    // Modulated param_a CV [-0.8575, -0.0008, 0.0...] hits the unstable 0.75 fixed point
    // at r = 4.0 in f32; recurrence must detect fixed-point lock and remain chaotic.
    {
        let (p_fp, mut s_fp, mut h_fp) = prepare_node(
            IrNodeKind::MathOscillator {
                settings: log_settings,
            },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let mut fp_out = vec![0.0_f32; 512];
        let mut cv_fp = [0.0_f32; 64];
        cv_fp[0] = -0.8575;
        cv_fp[1] = -0.0008;
        for (b, chunk) in fp_out.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            if b == 0 {
                inputs[1] = InputBuffer::Patched(&cv_fp);
            }
            kernels::math_oscillator(
                &p_fp,
                &mut s_fp,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_fp,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let fp_min = fp_out[256..].iter().copied().fold(f32::INFINITY, f32::min);
        let fp_max = fp_out[256..]
            .iter()
            .copied()
            .fold(f32::NEG_INFINITY, f32::max);
        assert!(
            fp_max - fp_min > 0.5,
            "MathOscillator::Logistic must not lock onto 0.75 fixed point after CV [-0.8575, -0.0008] (tail min={fp_min}, max={fp_max})"
        );
    }

    let ss_settings = MathOscillatorSettings {
        algorithm: MathAlgo::SuperSaw,
        frequency: hz(480.0), // exact 100-sample period at 48 kHz
        param_a: norm(0.8),
        param_b: norm(0.5),
        param_c: norm(0.5),
        level: gain(1.0),
        glide_time: sec(0.0),
    };
    let (p_ss, mut s_ss, mut h_ss) = prepare_node(
        IrNodeKind::MathOscillator {
            settings: ss_settings,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut ss_out = vec![0.0_f32; 1024];
    for chunk in ss_out.chunks_mut(64) {
        kernels::math_oscillator(
            &p_ss,
            &mut s_ss,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut h_ss,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    // With genuine frequency detuning, period N and period N+5 (500 samples later) must NOT be identical.
    let period_diff = (0..100)
        .map(|i| (ss_out[100 + i] - ss_out[600 + i]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        period_diff > 0.1,
        "MathOscillator::SuperSaw must evolve across periods via detuned frequencies (diff={period_diff})"
    );
    // SuperSaw voices at or above Nyquist (e.g. 4,186 Hz at 8 kHz with spread=0) must be
    // suppressed rather than clamped to a spurious 0.499 * sr near-Nyquist sawtooth.
    {
        let rate_8k = SampleRate::new(8_000.0).unwrap();
        let ss_oob = MathOscillatorSettings {
            algorithm: MathAlgo::SuperSaw,
            frequency: hz(4_186.0),
            param_a: norm(0.0),
            param_b: norm(0.5),
            param_c: norm(0.5),
            level: gain(1.0),
            glide_time: sec(0.0),
        };
        let (p_oob, mut s_oob, mut h_oob) = prepare_node(
            IrNodeKind::MathOscillator { settings: ss_oob },
            rate_8k,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig_oob = [TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(4_186.0).unwrap(),
        )];
        let mut oob_out = [99.0_f32; 128];
        for (b, chunk) in oob_out.chunks_mut(64).enumerate() {
            kernels::math_oscillator(
                &p_oob,
                &mut s_oob,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                    channels: ChannelLayout::Mono,
                    history: &mut h_oob,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig_oob } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        assert!(
            oob_out.iter().all(|&v| v == 0.0),
            "MathOscillator::SuperSaw above Nyquist (4186 Hz @ 8 kHz) must output silence, got peak {}",
            oob_out.iter().fold(0.0_f32, |m, v| m.max(v.abs()))
        );
    }

    // GranularOsc at -8 octaves CV (55 Hz - 8 oct -> playback = 0.001953125 samples/frame)
    // starting at high table index (position = 0.75 -> sample 72,000 @ 48 kHz) must continue
    // advancing smoothly rather than stalling under f32 ULP quantization.
    {
        use synth_engine_v2::voice::{GrainSource, GrainWindow, GranularOscSettings};
        let g_settings = GranularOscSettings {
            grain_size: ms(500.0),
            density: norm(0.0),
            position: norm(0.75),
            pos_spread: norm(0.0),
            pitch_spread: norm(0.0),
            pan_spread: norm(0.0),
            freeze: true,
            window: GrainWindow::Trapezoid,
            source: GrainSource::Saw,
            level: gain(1.0),
            glide_time: sec(0.0),
        };
        let (p_gr, mut s_gr, mut h_gr) = prepare_node(
            IrNodeKind::GranularOsc {
                settings: g_settings,
            },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig_gr = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(55.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let cv_neg8 = [-8.0_f32; 64];
        let mut g_out = vec![0.0_f32; 8192];
        for (b, chunk) in g_out.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_neg8);
            kernels::granular_osc(
                &p_gr,
                &mut s_gr,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_gr,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig_gr } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        // Samples 3000..7000 lie on the flat top of the 500 ms (24,000-sample) trapezoid window.
        // Over 4,000 frames at 0.001953125 samples/frame (~7.81 table samples of a 110 Hz sawtooth
        // with period 436.36 samples), the output must advance monotonically by > 0.02 rather than
        // freezing at a constant sample.
        let delta = (g_out[7000] - g_out[3000]).abs();
        assert!(
            delta > 0.015,
            "GranularOsc 55 Hz -8 oct at position=0.75 must advance smoothly instead of stalling (delta={delta}, s3000={}, s7000={})",
            g_out[3000],
            g_out[7000]
        );

        // Above-Nyquist grains under extended pitch CV (440 Hz + 7 oct = 56,320 Hz @ 48 kHz)
        // must be suppressed instead of aliasing back into the audible band at 8,320 Hz.
        let g_nyq = GranularOscSettings {
            source: GrainSource::Sine,
            ..g_settings
        };
        let (p_nyq, mut s_nyq, mut h_nyq) = prepare_node(
            IrNodeKind::GranularOsc { settings: g_nyq },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig_nyq = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(440.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let cv_pos7 = [7.0_f32; 64];
        let mut nyq_out = vec![99.0_f32; 1024];
        for (b, chunk) in nyq_out.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_pos7);
            kernels::granular_osc(
                &p_nyq,
                &mut s_nyq,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_nyq,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig_nyq } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        assert!(
            nyq_out.iter().all(|&v| v == 0.0),
            "GranularOsc 440 Hz + 7 oct @ 48 kHz must suppress out-of-band grains rather than aliasing (peak={})",
            nyq_out.iter().fold(0.0_f32, |m, v| m.max(v.abs()))
        );

        // Noise source has no 110 Hz fundamental and must remain audible even at 440 Hz + 7 oct.
        let g_noise = GranularOscSettings {
            source: GrainSource::Noise,
            ..g_settings
        };
        let (p_gn, mut s_gn, mut h_gn) = prepare_node(
            IrNodeKind::GranularOsc { settings: g_noise },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let mut gn_out = vec![0.0_f32; 4096];
        for (b, chunk) in gn_out.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_pos7);
            kernels::granular_osc(
                &p_gn,
                &mut s_gn,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_gn,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig_nyq } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let gn_peak = gn_out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(
            gn_peak > 0.05,
            "GranularOsc Noise source at 440 Hz + 7 oct @ 48 kHz must remain audible (peak={gn_peak})"
        );
    }

    // 4. SidOscillator pure triangle PolyBLAMP scale = 8.0 reduces corner aliasing.
    let sid_settings = SidOscillatorSettings {
        noise_seed: SidNoiseSeed::try_from(1).unwrap(),
        freq_reg: SidFrequencyRegister::try_from(4096).unwrap(),
        pw_reg: SidPulseWidthRegister::try_from(2048).unwrap(),
        seq_len: SidSequenceLength::try_from(0).unwrap(),
        seq_rate: SidSequenceRate::try_from(1).unwrap(),
        waveform_steps: [SidWaveformMask::try_from(0).unwrap(); 16],
        seq_freq_mask: SidFrequencyMask::try_from(0).unwrap(),
        frequency_steps: [SidFrequencyRegister::try_from(0).unwrap(); 16],
        triangle: true,
        sawtooth: false,
        pulse: false,
        noise: false,
        track_pitch: true,
        test: false,
        ring_mod: false,
        hard_sync: false,
        model: SidModel::Mos8580,
        clock: SidClock::Pal,
        quality: SidQuality::Fast,
        dc_block: false,
        level: gain(1.0),
        glide_time: sec(0.0),
        seq_loop: true,
    };
    let (p_sid, mut s_sid, mut h_sid) = prepare_node(
        IrNodeKind::SidOscillator {
            settings: sid_settings,
        },
        rate,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut sid_out = vec![0.0_f32; 4096];
    // 3700 Hz triangle at 48 kHz: 7th harmonic aliases cleanly to 48000 - 25900 = 22100 Hz.
    let sid_trig = [
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(3700.0).unwrap(),
        ),
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_TRIGGER,
            ParameterValue::ONE,
        ),
    ];
    for (b, chunk) in sid_out.chunks_mut(64).enumerate() {
        kernels::sid_oscillator(
            &p_sid,
            &mut s_sid,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut h_sid,
                timeline: QuantumTimeline::linear(None),
                controls: if b == 0 { &sid_trig } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    // 3700 Hz triangle at 48 kHz: 9th harmonic aliases to 14,700 Hz and 11th to 7,300 Hz.
    // Old 4x PolyBLAMP achieved only ~42.9 dB / ~47.3 dB; exact 8x achieves ~55 dB / ~72 dB.
    let sid_fund = dft_mag_hann(&sid_out[1024..], 3700.0, sr);
    let sid_alias9 = dft_mag_hann(&sid_out[1024..], 14_700.0, sr);
    let sid_alias11 = dft_mag_hann(&sid_out[1024..], 7_300.0, sr);
    let alias9_db = 20.0 * (sid_fund / sid_alias9.max(1e-12)).log10();
    let alias11_db = 20.0 * (sid_fund / sid_alias11.max(1e-12)).log10();
    assert!(
        alias9_db > 50.0 && alias11_db > 60.0,
        "SidOscillator triangle PolyBLAMP (8x) must suppress 9th/11th aliases >50/60 dB (got {alias9_db:.1} / {alias11_db:.1} dB)"
    );

    // 5. Flanger at 32,768 Hz does not wrap to 0-sample delay at LFO peak (delay=10 ms + depth=1.0 -> 20 ms).
    let rate_32k = SampleRate::new(32_768.0).unwrap();
    let flanger = FlangerSettings {
        rate: hz(5.0),
        depth: norm(1.0),
        feedback: bip(0.9),
        delay: ms(10.0),
        mix: norm(1.0),
    };
    let (p_fl, mut s_fl, mut h_fl) = prepare_node(
        IrNodeKind::Flanger { settings: flanger },
        rate_32k,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    // At 5.0 Hz and 32,768 Hz, phase reaches 0.5 (LFO = +1.0, delay = 20.0 ms = 655.36 samples)
    // at frame 3277. Inject an impulse there: old line=656 wrapped sample b onto write (0-sample leak).
    let peak_frame = 3277usize;
    let total_fl_frames = 4096usize;
    let mut fl_audio = vec![0.0_f32; total_fl_frames * 2];
    fl_audio[peak_frame * 2] = 1.0;
    fl_audio[peak_frame * 2 + 1] = 1.0;
    for chunk in fl_audio.chunks_mut(128) {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::flanger(
            &p_fl,
            &mut s_fl,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_fl,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert!(
        fl_audio[..(peak_frame + 500) * 2].iter().all(|&s| s == 0.0),
        "Flanger at 32,768 Hz must not wrap to 0-sample feedback at 20 ms LFO peak (sample at peak={})",
        fl_audio[peak_frame * 2]
    );
    assert!(
        fl_audio[(peak_frame + 500) * 2..]
            .iter()
            .any(|&s| s.abs() > 0.3),
        "Flanger at 32,768 Hz must emit the delayed impulse after ~600-655 samples"
    );

    // 6. Waveshaper::Chebyshev outputs exact 0.0 on digital silence across symmetry.
    for sym in [-1.0_f32, 0.0, 1.0] {
        let ws = WaveshaperSettings {
            curve: WaveshaperCurve::Chebyshev,
            drive: norm(0.8),
            bias: bip(0.0),
            symmetry: bip(sym),
            mix: norm(1.0),
        };
        let (p_ws, mut s_ws, mut h_ws) = prepare_node(
            IrNodeKind::Waveshaper { settings: ws },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let silence = [0.0_f32; 128];
        let mut out = [99.0_f32; 128];
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&silence);
        kernels::waveshaper(
            &p_ws,
            &mut s_ws,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_ws,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        assert!(
            out.iter().all(|&v| v == 0.0),
            "Waveshaper::Chebyshev symmetry={sym} emitted DC on silence: {:?}",
            &out[..4]
        );
    }

    // 7. FoldbackDistortion folds smoothly at 51x drive (input > 33) instead of hard clipping.
    let (p_fb, mut s_fb, mut h_fb) = prepare_node(
        IrNodeKind::FoldbackDistortion {
            drive: norm(1.0), // 1 + 1^2 * 50 = 51x gain
            tone: norm(1.0),
            mix: norm(1.0),
        },
        rate,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let mut fb_in = [0.0_f32; 128];
    for frame in 0..64 {
        // Driven values span 35.0..=51.0 (all above V1's 16-fold cap of 33.0!)
        let x = (35.0 + 16.0 * (frame as f32 / 63.0)) / 51.0;
        fb_in[frame * 2] = x;
        fb_in[frame * 2 + 1] = x;
    }
    let mut fb_out = [0.0_f32; 128];
    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
    inputs[0] = InputBuffer::Patched(&fb_in);
    kernels::foldback_distortion(
        &p_fb,
        &mut s_fb,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut fb_out,
            inputs,
            channels: ChannelLayout::Stereo,
            history: &mut h_fb,
            timeline: QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    let min_fb = fb_out.iter().copied().fold(f32::INFINITY, f32::min);
    let max_fb = fb_out.iter().copied().fold(f32::NEG_INFINITY, f32::max);
    assert!(
        min_fb < -0.5 && max_fb > 0.5,
        "FoldbackDistortion at 51x drive must oscillate across [-1, 1] instead of hard-clipping (min={min_fb}, max={max_fb})"
    );
    // Large finite multiple-of-4 input (2^24) must fold to 0.0 rather than losing +1 to f32 rounding.
    {
        let (p_big, mut s_big, mut h_big) = prepare_node(
            IrNodeKind::FoldbackDistortion {
                drive: norm(0.0), // 1x gain
                tone: norm(1.0),
                mix: norm(1.0),
            },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let big_in = [16_777_216.0_f32; 128];
        let mut big_out = [0.0_f32; 128];
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&big_in);
        kernels::foldback_distortion(
            &p_big,
            &mut s_big,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut big_out,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_big,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        let max_big = big_out.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
        assert!(
            max_big < 1e-5,
            "FoldbackDistortion on exact multiple-of-4 input 2^24 must fold to 0.0 (got max {max_big})"
        );
    }

    // 8. Convolver dynamic mode responds to hard-right audio (D4 linked stereo RMS).
    let conv = ConvolverSettings {
        ir_type: ImpulseResponse::Room,
        decay: ConvolverDecay::new(0.15).unwrap(),
        mix: norm(1.0),
        pre_delay: ms(0.0),
        brightness: norm(1.0),
        dynamic: norm(1.0),
    };
    let run_right_only = |amp: f32| -> f64 {
        let (p, mut st, mut h) = prepare_node(
            IrNodeKind::Convolver { settings: conv },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let mut audio = vec![0.0_f32; 2048 * 2];
        for i in 0..512 {
            // Broadband impulse train on hard right only (left = 0.0) so soft vs hard IR variants diverge clearly.
            audio[i * 2 + 1] = amp * (std::f64::consts::TAU * 2_500.0 * i as f64 / sr).sin() as f32;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::convolver(
                &p,
                &mut st,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut h,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        audio[512 * 2..1536 * 2]
            .as_chunks::<2>()
            .0
            .iter()
            .map(|f| f64::from(f[1]).powi(2))
            .sum::<f64>()
            .sqrt()
    };
    let loud_r = run_right_only(1.0);
    let quiet_r = run_right_only(0.01);
    let linear_ratio = loud_r / quiet_r.max(1e-12);
    // If right channel didn't drive dynamic RMS, loud_r / quiet_r would be exact linear 100.0.
    assert!(
        (linear_ratio - 100.0).abs() > 10.0,
        "Convolver dynamic mode must respond to hard-right audio (ratio={linear_ratio:.2}, linear=100.0)"
    );
    // Small nonzero brightness (0.0001 -> 1e-8 at 48 kHz) must NOT cancel to exact 0.0 silence.
    let conv_dark = ConvolverSettings {
        ir_type: ImpulseResponse::Room,
        decay: ConvolverDecay::new(0.15).unwrap(),
        mix: norm(1.0),
        pre_delay: ms(0.0),
        brightness: norm(0.0001),
        dynamic: norm(0.0),
    };
    let (p_cd, mut s_cd, mut h_cd) = prepare_node(
        IrNodeKind::Convolver {
            settings: conv_dark,
        },
        SampleRate::new(192_000.0).unwrap(),
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let mut cd_audio = vec![0.5_f32; 2048 * 2];
    for chunk in cd_audio.chunks_mut(128) {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::convolver(
            &p_cd,
            &mut s_cd,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_cd,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert!(
        cd_audio[512 * 2..].iter().any(|&v| v.abs() > 0.0),
        "Convolver brightness=0.0001 at 192 kHz must remain nonzero rather than canceling to 0.0"
    );
}

// ============================================================================
// Falsifier 12 (A3.11, A3.15): High-sample-rate invariance (48 vs 96 vs 192 kHz)
// and minor A3.15 defects (VocalTract, Convolver, Vocoder, ReverseGateReverb,
// SpatialPanner, NoiseColor::Brown, MechanicalNoise, KineticModulator, RingMod, AmFormant)
// ============================================================================
#[test]
fn a3_15_high_sample_rate_invariance_and_minor_dsp_fixes() {
    let rate_48 = SampleRate::DVD_QUALITY;
    let rate_96 = SampleRate::new(96_000.0).unwrap();
    let rate_192 = SampleRate::new(192_000.0).unwrap();

    // 1. Vocoder scales max window up to 50 ms at 192 kHz (9600 frames, not capped at 2048).
    let voc = VocoderSettings {
        order: norm(0.5),
        window_size: ms(50.0),
        mix: norm(1.0),
    };
    assert_eq!(
        timing_of(IrNodeKind::Vocoder { settings: voc }, rate_192)
            .history
            .as_u64(),
        9600
    );

    // 2. Convolver scales 2 s IR ceiling to 192 kHz (384,000 IR samples, > 4x 48 kHz frames).
    let conv_hall = ConvolverSettings {
        ir_type: ImpulseResponse::Hall,
        decay: ConvolverDecay::FULL,
        mix: norm(1.0),
        pre_delay: ms(0.0),
        brightness: norm(0.3),
        dynamic: norm(0.0),
    };
    let h48 = timing_of(
        IrNodeKind::Convolver {
            settings: conv_hall,
        },
        rate_48,
    )
    .history
    .as_u64();
    let h192 = timing_of(
        IrNodeKind::Convolver {
            settings: conv_hall,
        },
        rate_192,
    )
    .history
    .as_u64();
    assert!(
        h192 > h48 * 3,
        "Convolver 192 kHz IR history ({h192}) must scale with sample rate rather than truncating at 96,000 samples (h48={h48})"
    );

    // 3. ReverseGateReverb triggers on anti-phase stereo and scales RMS window with sample rate.
    let rgr = ReverseGateReverbSettings {
        window: ms(100.0),
        mode: ReverseGateMode::Gate,
        trigger: ReverseGateTrigger::Threshold,
        threshold: Decibels::new(-20.0).unwrap(),
        gate_time: ms(50.0),
        mix: norm(1.0),
    };
    let trigger_ms = |rate: SampleRate| -> f64 {
        let (p, mut st, mut h) = prepare_node(
            IrNodeKind::ReverseGateReverb { settings: rgr },
            rate,
            ExecutionScope::Global,
            ChannelLayout::Stereo,
        );
        let sr = rate.as_f32();
        // Align pre_frames to the 256-sample RMS window at 192 kHz (also a multiple of 64 at 48 kHz)
        // so both rates start the burst cleanly at RMS window boundary count == 0.
        let pre_frames = ((0.105 * sr) as usize).next_multiple_of(256); // 105 ms quiet pre-fill (> 100 ms window)
        let burst_frames = ((0.015 * sr) as usize).next_multiple_of(64);
        let total = pre_frames + burst_frames;
        let mut audio = vec![0.0_f32; total * 2];
        // Quiet anti-phase pre-fill (-40 dBFS, below -20 dB threshold) so the captured window
        // contains non-zero audio when the loud anti-phase burst triggers playback.
        for i in 0..pre_frames {
            audio[i * 2] = 0.01;
            audio[i * 2 + 1] = -0.01;
        }
        for i in pre_frames..total {
            // Pure anti-phase stereo: (L + R) * 0.5 == 0.0!
            audio[i * 2] = 0.5;
            audio[i * 2 + 1] = -0.5;
        }
        for chunk in audio.chunks_mut(128) {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::InPlace;
            kernels::reverse_gate_reverb(
                &p,
                &mut st,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Stereo,
                    history: &mut h,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let first_nz = audio[pre_frames * 2..]
            .as_chunks::<2>()
            .0
            .iter()
            .position(|f| f[0].abs() > 1e-4 || f[1].abs() > 1e-4)
            .expect("ReverseGateReverb must trigger on anti-phase stereo");
        first_nz as f64 / f64::from(sr) * 1000.0
    };
    let t48 = trigger_ms(rate_48);
    let t192 = trigger_ms(rate_192);
    assert!(
        (t48 - t192).abs() < 0.25,
        "ReverseGateReverb RMS trigger time must match across sample rates: 48k={t48:.3} ms, 192k={t192:.3} ms"
    );

    // 4. SpatialPanner at 192 kHz achieves full ~95-sample ITD (not capped at 63) + per-sample CV.
    let panner_right = SpatialPannerSettings {
        x: bip(1.0),
        y: bip(0.0),
        z: bip(0.0),
        diffusion: norm(0.0),
        er_level: norm(0.0),
        direct_level: norm(1.0),
        absorption: norm(0.0),
        air_absorption: norm(0.0),
        distance: norm(1.0),
    };
    let (p_sp, mut s_sp, mut h_sp) = prepare_node(
        IrNodeKind::SpatialPanner {
            settings: panner_right,
        },
        rate_192,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    assert_eq!(
        s_sp,
        NodeState::initial(&p_sp),
        "freshly constructed SpatialPannerState must satisfy PartialEq reflexivity"
    );
    let mut left_192 = vec![0.0_f32; 256];
    let mut right_192 = vec![0.0_f32; 256];
    for b in 0..4 {
        let mut inp = [0.0_f32; 64];
        if b == 0 {
            inp[0] = 1.0;
        }
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&inp);
        kernels::spatial_panner(
            &p_sp,
            &mut s_sp,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut right_192[b * 64..(b + 1) * 64]), None, None],
                out: &mut left_192[b * 64..(b + 1) * 64],
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_sp,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    let pk_r = right_192
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap()
        .0;
    let pk_l = left_192
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))
        .unwrap()
        .0;
    let itd_samples = pk_l.saturating_sub(pk_r);
    assert!(
        (85..=105).contains(&itd_samples),
        "SpatialPanner 192 kHz hard-right ITD must be ~95 samples (got {itd_samples}, not capped at 63)"
    );
    // Head-shadow scaling at 192 kHz must stay continuous near center (no 1e-4 threshold jump).
    let shadow_hf_rms = |x_pos: f32| -> f32 {
        let panner = SpatialPannerSettings {
            x: bip(x_pos),
            y: bip(1.0),
            z: bip(0.0),
            diffusion: norm(0.0),
            er_level: norm(0.0),
            direct_level: norm(1.0),
            absorption: norm(0.0),
            air_absorption: norm(0.0),
            distance: norm(1.0),
        };
        let (p, mut st, mut h) = prepare_node(
            IrNodeKind::SpatialPanner { settings: panner },
            rate_192,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let mut l_out = [0.0_f32; 64];
        let mut r_out = [0.0_f32; 64];
        let mut tone = [0.0_f32; 64];
        for (i, sample) in tone.iter_mut().enumerate() {
            *sample = (std::f32::consts::TAU * 10_000.0 * i as f32 / 192_000.0).sin();
        }
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&tone);
        kernels::spatial_panner(
            &p,
            &mut st,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [Some(&mut r_out), None, None],
                out: &mut l_out,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        (l_out[32..].iter().map(|v| v * v).sum::<f32>() / 32.0).sqrt()
    };
    let s_zero = shadow_hf_rms(0.0);
    let s_below = shadow_hf_rms(0.0001);
    let s_above = shadow_hf_rms(0.0003);
    assert!(
        (s_zero - s_below).abs() < 0.01 && (s_below - s_above).abs() < 0.01,
        "SpatialPanner 192 kHz head-shadow must be continuous across median plane ({s_zero} vs {s_below} vs {s_above})"
    );

    // 5. NoiseColor::Brown maintains consistent RMS between 48 kHz and 192 kHz.
    let brown_rms = |rate: SampleRate| -> f64 {
        let settings = NoiseSettings {
            color: NoiseColor::Brown,
            level: gain(1.0),
            seed: VoiceNoiseSeed::new(42),
        };
        let (p, mut st, mut h) = prepare_node(
            IrNodeKind::Noise { settings },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let frames = ((0.5 * rate.as_f32()) as usize).next_multiple_of(64);
        let mut out = vec![0.0_f32; frames];
        for chunk in out.chunks_mut(64) {
            kernels::noise(
                &p,
                &mut st,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                    channels: ChannelLayout::Mono,
                    history: &mut h,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        (out.iter().map(|s| f64::from(*s).powi(2)).sum::<f64>() / out.len() as f64).sqrt()
    };
    let rms48 = brown_rms(rate_48);
    let rms192 = brown_rms(rate_192);
    let ratio_db = 20.0 * (rms192 / rms48).log10();
    assert!(
        ratio_db.abs() < 3.0,
        "Brown noise RMS must stay consistent across 48 kHz ({rms48:.3}) and 192 kHz ({rms192:.3}): {ratio_db:.2} dB"
    );

    // 6. MechanicalNoise KeyUp does not fire when not held.
    let mech = MechanicalNoiseSettings {
        noise_type: MechanicalNoiseType::KeyUp,
        duration: ms(10.0),
        cutoff: hz(2000.0),
        vel_sens: norm(0.5),
        level: gain(1.0),
        seed: VoiceNoiseSeed::new(7),
    };
    let (p_m, mut s_m, mut h_m) = prepare_node(
        IrNodeKind::MechanicalNoise { settings: mech },
        rate_48,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let release_only = [TimedControl::parameter(
        QuantumOffset::ZERO,
        kernels::SAMPLER_TRIGGER,
        ParameterValue::ZERO,
    )];
    let mut m_out = [0.0_f32; 64];
    kernels::mechanical_noise(
        &p_m,
        &mut s_m,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut m_out,
            inputs: [InputBuffer::Unpatched; MAX_INPUTS],
            channels: ChannelLayout::Mono,
            history: &mut h_m,
            timeline: QuantumTimeline::linear(None),
            controls: &release_only,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    assert!(
        m_out.iter().all(|&v| v == 0.0),
        "MechanicalNoise KeyUp must not fire when note was never held"
    );

    // 7. KineticModulator zeroes vel/acc when stopped and negates vel on reverse PingPong.
    let kin = KineticModulatorSettings {
        curve: EasingCurve::Linear,
        duration: sec(0.01), // 480 samples per leg at 48 kHz
        loop_mode: KineticLoopMode::PingPong,
        overshoot: norm(0.0),
        bipolar: false,
        retrigger: true,
    };
    let (p_k, mut s_k, mut h_k) =
        prepare_voice_control_node(IrNodeKind::KineticModulator { settings: kin }, rate_48);
    // Before trigger: idle -> vel == 0, acc == 0.
    let mut k_pos = [0.0_f32; 64];
    let mut k_vel = [0.0_f32; 64];
    let mut k_acc = [0.0_f32; 64];
    kernels::kinetic_modulator(
        &p_k,
        &mut s_k,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [Some(&mut k_vel), Some(&mut k_acc), None],
            out: &mut k_pos,
            inputs: [InputBuffer::Unpatched; MAX_INPUTS],
            channels: ChannelLayout::Mono,
            history: &mut h_k,
            timeline: QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    assert!(
        k_vel.iter().all(|&v| v == 0.0),
        "idle KineticModulator vel must be 0"
    );
    assert!(
        k_acc.iter().all(|&v| v == 0.0),
        "idle KineticModulator acc must be 0"
    );
    // Trigger and run 640 frames (10 quanta): frames 0..479 go forward (vel > 0), 480..639 reverse (vel < 0).
    let trig = [TimedControl::parameter(
        QuantumOffset::ZERO,
        kernels::SAMPLER_TRIGGER,
        ParameterValue::ONE,
    )];
    let mut all_vel = vec![0.0_f32; 640];
    let mut all_pos = vec![0.0_f32; 640];
    let mut all_acc = vec![0.0_f32; 640];
    for b in 0..10 {
        kernels::kinetic_modulator(
            &p_k,
            &mut s_k,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [
                    Some(&mut all_vel[b * 64..(b + 1) * 64]),
                    Some(&mut all_acc[b * 64..(b + 1) * 64]),
                    None,
                ],
                out: &mut all_pos[b * 64..(b + 1) * 64],
                inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                channels: ChannelLayout::Mono,
                history: &mut h_k,
                timeline: QuantumTimeline::linear(None),
                controls: if b == 0 { &trig } else { &[] },
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert!(
        all_vel[100] > 0.0,
        "forward PingPong leg must have positive velocity"
    );
    assert!(
        all_vel[550] < 0.0,
        "reverse PingPong leg must have negative velocity"
    );

    // 8. AmFormant evaluates vowel_cv per sample (mid-quantum step changes sample 32 immediately).
    let am = AmFormantSettings {
        vowel: norm(0.0),
        carrier_ratio: norm(0.5),
        depth: norm(0.5),
        level: norm(1.0),
    };
    let (p_am, mut s_am_a, mut h_am_a) = prepare_node(
        IrNodeKind::AmFormant { settings: am },
        rate_48,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut s_am_b = s_am_a;
    let mut h_am_b = h_am_a.clone();
    let mut cv_zero = [0.0_f32; 64];
    let mut cv_step = [0.0_f32; 64];
    cv_step[32..].fill(0.8);
    let am_trig = [
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(220.0).unwrap(),
        ),
        TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_TRIGGER,
            ParameterValue::ONE,
        ),
    ];
    let mut out_a = [0.0_f32; 64];
    let mut out_b = [0.0_f32; 64];
    let mut in_a = [InputBuffer::Unpatched; MAX_INPUTS];
    in_a[1] = InputBuffer::Patched(&cv_zero);
    let mut in_b = [InputBuffer::Unpatched; MAX_INPUTS];
    in_b[1] = InputBuffer::Patched(&cv_step);
    kernels::am_formant(
        &p_am,
        &mut s_am_a,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut out_a,
            inputs: in_a,
            channels: ChannelLayout::Mono,
            history: &mut h_am_a,
            timeline: QuantumTimeline::linear(None),
            controls: &am_trig,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    kernels::am_formant(
        &p_am,
        &mut s_am_b,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut out_b,
            inputs: in_b,
            channels: ChannelLayout::Mono,
            history: &mut h_am_b,
            timeline: QuantumTimeline::linear(None),
            controls: &am_trig,
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    assert_eq!(out_a[..32], out_b[..32]);
    assert!(
        out_a[32..]
            .iter()
            .zip(&out_b[32..])
            .any(|(a, b)| (a - b).abs() > 0.01),
        "AmFormant must respond to mid-quantum vowel_cv change starting at frame 32"
    );
    let _ = &mut cv_zero;

    // 9. RingMod DsfSaw is band-limited at high carrier frequency.
    let rm = RingModSettings {
        carrier_freq: hz(5000.0),
        carrier_wave: Waveform::DsfSaw,
        mix: norm(1.0),
        freq_ratio: norm(0.5),
        key_track: norm(0.0),
    };
    let (p_rm, mut s_rm, mut h_rm) = prepare_node(
        IrNodeKind::RingMod { settings: rm },
        rate_48,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut rm_out = vec![0.0_f32; 4096];
    let dc = [1.0_f32; 64];
    for chunk in rm_out.chunks_mut(64) {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&dc);
        kernels::ring_mod(
            &p_rm,
            &mut s_rm,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_rm,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    // With 5 kHz carrier at 48 kHz, 5th harmonic (25 kHz) aliases to 23 kHz on a naive saw
    // (~14 dB below fundamental), whereas band-limited DsfSaw stops at harmonic 4 (20 kHz).
    let rm_fund = dft_mag_hann(&rm_out[1024..], 5000.0, 48_000.0);
    let rm_alias = dft_mag_hann(&rm_out[1024..], 23_000.0, 48_000.0);
    let rm_rej_db = 20.0 * (rm_fund / rm_alias.max(1e-12)).log10();
    assert!(
        rm_rej_db > 50.0,
        "RingMod DsfSaw must suppress 23 kHz alias >50 dB (got {rm_rej_db:.1} dB)"
    );
    // Above-Nyquist DsfSaw carrier (20 kHz * 2.0 = 40 kHz at 48 kHz) must output silence, not an 8 kHz alias.
    let rm_hi = RingModSettings {
        carrier_freq: hz(20_000.0),
        carrier_wave: Waveform::DsfSaw,
        mix: norm(1.0),
        freq_ratio: norm(0.75), // 2.0x -> 40 kHz
        key_track: norm(0.0),
    };
    let (p_rm_hi, mut s_rm_hi, mut h_rm_hi) = prepare_node(
        IrNodeKind::RingMod { settings: rm_hi },
        rate_48,
        ExecutionScope::Voice,
        ChannelLayout::Mono,
    );
    let mut rm_hi_out = [99.0_f32; 64];
    let mut rm_hi_in = [InputBuffer::Unpatched; MAX_INPUTS];
    rm_hi_in[0] = InputBuffer::Patched(&dc);
    kernels::ring_mod(
        &p_rm_hi,
        &mut s_rm_hi,
        &mut NodeIo {
            assignments: Default::default(),
            auxiliary: [None, None, None],
            out: &mut rm_hi_out,
            inputs: rm_hi_in,
            channels: ChannelLayout::Mono,
            history: &mut h_rm_hi,
            timeline: QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        },
    );
    assert!(
        rm_hi_out.iter().all(|&v| v == 0.0),
        "RingMod DsfSaw above Nyquist must output exact silence (got {:?})",
        &rm_hi_out[..4]
    );

    // 10. VocalTract keeps consistent formant peak across 48 kHz, 96 kHz, and 192 kHz.
    let vt_peak = |rate: SampleRate| -> f64 {
        let vt = VocalTractSettings {
            tongue: norm(0.5),
            constriction: norm(0.2),
            lips: norm(0.7),
            length: norm(0.5),
            nasality: norm(0.0),
            breathiness: norm(0.0),
            level: norm(1.0),
        };
        let (p, mut st, mut h) = prepare_node(
            IrNodeKind::VocalTract { settings: vt },
            rate,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let sr = rate.as_f32();
        let frames = ((0.15 * sr) as usize).next_multiple_of(64);
        let mut out = vec![0.0_f32; frames];
        let trig = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(110.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        for (b, chunk) in out.chunks_mut(64).enumerate() {
            kernels::vocal_tract(
                &p,
                &mut st,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                    channels: ChannelLayout::Mono,
                    history: &mut h,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        // Spectral centroid over 200..3000 Hz measures vocal tract formant placement.
        let steady = &out[frames / 3..];
        let mut num = 0.0_f64;
        let mut den = 0.0_f64;
        let mut f = 220.0;
        while f <= 2860.0 {
            let m = dft_mag_hann(steady, f, f64::from(sr));
            num += f * m;
            den += m;
            f += 110.0;
        }
        num / den.max(1e-12)
    };
    let c48 = vt_peak(rate_48);
    let c44 = vt_peak(SampleRate::CD_QUALITY);
    let c22 = vt_peak(SampleRate::new(22_050.0).unwrap());
    let c96 = vt_peak(rate_96);
    let c192 = vt_peak(rate_192);
    assert!(
        ((c44 - c48) / c48).abs() < 0.12
            && ((c22 - c48) / c48).abs() < 0.12
            && ((c96 - c48) / c48).abs() < 0.12
            && ((c192 - c48) / c48).abs() < 0.15,
        "VocalTract formant centroid must remain consistent across integer and fractional sample rates: 22.05k={c22:.1} Hz, 44.1k={c44:.1} Hz, 48k={c48:.1} Hz, 96k={c96:.1} Hz, 192k={c192:.1} Hz"
    );
    // Abrupt downward pitch jump (880 Hz -> 110 Hz) without retrigger must not spike excitation 8x.
    {
        let vt = VocalTractSettings {
            tongue: norm(0.5),
            constriction: norm(0.2),
            lips: norm(0.7),
            length: norm(0.5),
            nasality: norm(0.0),
            breathiness: norm(0.0),
            level: norm(1.0),
        };
        let (p_vt, mut s_vt, mut h_vt) = prepare_node(
            IrNodeKind::VocalTract { settings: vt },
            rate_48,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig_hi = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(880.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let drop_lo = [TimedControl::parameter(
            QuantumOffset::new(32).unwrap(),
            kernels::SAMPLER_PITCH,
            ParameterValue::new(110.0).unwrap(),
        )];
        let mut steady_peak = 0.0_f32;
        let mut jump_peak = 0.0_f32;
        for b in 0..40 {
            let mut chunk = [0.0_f32; 64];
            let ctrl: &[TimedControl] = if b == 0 {
                &trig_hi
            } else if b == 20 {
                &drop_lo
            } else {
                &[]
            };
            kernels::vocal_tract(
                &p_vt,
                &mut s_vt,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut chunk,
                    inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                    channels: ChannelLayout::Mono,
                    history: &mut h_vt,
                    timeline: QuantumTimeline::linear(None),
                    controls: ctrl,
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            let pk = chunk.iter().fold(0.0_f32, |m, v| m.max(v.abs()));
            if (10..20).contains(&b) {
                steady_peak = steady_peak.max(pk);
            } else if (20..24).contains(&b) {
                jump_peak = jump_peak.max(pk);
            }
        }
        assert!(
            steady_peak > 0.01 && jump_peak < steady_peak * 2.0,
            "VocalTract 880->110 Hz pitch jump must not produce an 8x derivative transient (steady={steady_peak:.4}, jump={jump_peak:.4})"
        );
    }
    // 192 kHz vs 96 kHz at 6 kHz excitation: tube excitation runs on the invariant 96 kHz
    // clock so 192 kHz never drops every second flow difference (odd samples at 192 kHz
    // match 96 kHz bit-for-bit).
    {
        let vt6k = VocalTractSettings {
            tongue: norm(0.5),
            constriction: norm(0.2),
            lips: norm(0.7),
            length: norm(0.5),
            nasality: norm(0.0),
            breathiness: norm(0.0),
            level: norm(1.0),
        };
        let trig6k = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(6000.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let render_vt = |sr: SampleRate, n_blocks: usize| -> Vec<f32> {
            let (p, mut s, mut h) = prepare_node(
                IrNodeKind::VocalTract { settings: vt6k },
                sr,
                ExecutionScope::Voice,
                ChannelLayout::Mono,
            );
            let mut out = vec![0.0_f32; n_blocks * 64];
            for (b, chunk) in out.chunks_mut(64).enumerate() {
                kernels::vocal_tract(
                    &p,
                    &mut s,
                    &mut NodeIo {
                        assignments: Default::default(),
                        auxiliary: [None, None, None],
                        out: chunk,
                        inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                        channels: ChannelLayout::Mono,
                        history: &mut h,
                        timeline: QuantumTimeline::linear(None),
                        controls: if b == 0 { &trig6k } else { &[] },
                        ramps: &[],
                        samples: &[],
                        scripts: Default::default(),
                        sampler_maps: Default::default(),
                    },
                );
            }
            out
        };
        let out96 = render_vt(rate_96, 32);
        let out192 = render_vt(rate_192, 64);
        // Linear interpolation between `prev_out` and `curr_out` has a 1-tube-step (2-sample at
        // 192 kHz) causal delay, so `out192[2 * k + 3]` must equal `out96[k]` bit-for-bit.
        let max_diff = out96[..out96.len() - 1]
            .iter()
            .enumerate()
            .map(|(k, &v96)| (v96 - out192[2 * k + 3]).abs())
            .fold(0.0_f32, f32::max);
        assert!(
            max_diff < 1e-6,
            "VocalTract at 192 kHz must run identical 96 kHz glottal excitation without dropping samples (max_diff={max_diff})"
        );
    }

    // 11. ShimmerReverb pitch-shifter produces click-free smooth output across 16,384 frames.
    let shimmer = ShimmerReverbSettings {
        room_size: norm(0.2),
        decay: norm(0.7),
        damping: norm(0.3),
        pre_delay: sec(0.0),
        pitch: Semitones::new(12.0).unwrap(),
        shimmer: norm(1.0),
        mix: norm(1.0),
    };
    let (p_sh, mut s_sh, mut h_sh) = prepare_node(
        IrNodeKind::ShimmerReverb { settings: shimmer },
        rate_48,
        ExecutionScope::Global,
        ChannelLayout::Stereo,
    );
    let mut sh_audio = vec![0.0_f32; 16_384 * 2];
    for i in 0..16_384 {
        let v = (std::f64::consts::TAU * 440.0 * i as f64 / 48_000.0).sin() as f32 * 0.3;
        sh_audio[i * 2] = v;
        sh_audio[i * 2 + 1] = v;
    }
    for chunk in sh_audio.chunks_mut(128) {
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::InPlace;
        kernels::shimmer_reverb(
            &p_sh,
            &mut s_sh,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: chunk,
                inputs,
                channels: ChannelLayout::Stereo,
                history: &mut h_sh,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
    }
    assert!(sh_audio.iter().all(|v| v.is_finite()));
    let sh_tail: Vec<f32> = sh_audio[8192 * 2..]
        .as_chunks::<2>()
        .0
        .iter()
        .map(|f| f[0])
        .collect();
    let rms_tail =
        (sh_tail.iter().map(|v| f64::from(*v).powi(2)).sum::<f64>() / sh_tail.len() as f64).sqrt();
    let max_diff = sh_tail
        .windows(2)
        .map(|w| (w[1] - w[0]).abs())
        .fold(0.0_f32, f32::max);
    assert!(
        rms_tail > 0.05,
        "ShimmerReverb must sustain audible wet shimmer"
    );
    assert!(
        f64::from(max_diff) < rms_tail * 2.5,
        "ShimmerReverb tail must not exhibit pitch-shifter read/write click spikes (max_diff={max_diff:.4}, rms={rms_tail:.4})"
    );

    // 10. SubOscillator DsfSaw must suppress harmonics above Nyquist when extended +8 oct pitch CV
    // drives a 220 Hz sub above 24 kHz at 48 kHz (no 8,320 Hz aliasing).
    {
        let sub_settings = synth_engine_v2::voice::SubOscillatorSettings {
            waveform: synth_engine_v2::voice::SubOscWaveform::DsfSaw,
            octave: synth_engine_v2::voice::SubOscOctave::MinusOne,
            level: Gain::UNITY,
            glide_time: synth_engine_v2::quantities::Seconds::ZERO,
        };
        let (p_sub, mut s_sub, mut h_sub) = prepare_node(
            IrNodeKind::SubOscillator {
                settings: sub_settings,
            },
            rate_48,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(440.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let cv_hi = [8.0_f32; 64];
        let mut sub_out = [99.0_f32; 64];
        let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs[0] = InputBuffer::Patched(&cv_hi);
        kernels::sub_oscillator(
            &p_sub,
            &mut s_sub,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut sub_out,
                inputs,
                channels: ChannelLayout::Mono,
                history: &mut h_sub,
                timeline: QuantumTimeline::linear(None),
                controls: &trig,
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        assert!(
            sub_out.iter().all(|&v| v == 0.0),
            "SubOscillator DsfSaw driven above Nyquist (+8 oct CV) must output 0.0 instead of aliasing (got {:?})",
            &sub_out[..4]
        );
    }

    // 10b. RingMod non-DSF and DSF carriers driven above Nyquist via extended pitch CV
    // (8 kHz carrier * 1.0 ratio + +2 octaves CV = 32 kHz @ 48 kHz) must output 0.0 rather than
    // folding back into the audible band or breaking PolyBLEP.
    {
        for wave in [
            Waveform::Sine,
            Waveform::Triangle,
            Waveform::Sawtooth,
            Waveform::Square,
            Waveform::Pulse,
            Waveform::DsfSaw,
        ] {
            let rm_settings = RingModSettings {
                carrier_freq: hz(8_000.0),
                carrier_wave: wave,
                freq_ratio: norm(0.5),
                key_track: norm(0.0),
                mix: norm(1.0),
            };
            let (p_rm, mut s_rm, mut h_rm) = prepare_node(
                IrNodeKind::RingMod {
                    settings: rm_settings,
                },
                rate_48,
                ExecutionScope::Voice,
                ChannelLayout::Mono,
            );
            let dry = [0.75_f32; 64];
            let cv_hi = [2.0_f32; 64]; // 8 kHz * 2^2 = 32 kHz >= 24 kHz Nyquist
            let mut rm_out = [99.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&dry);
            inputs[1] = InputBuffer::Patched(&cv_hi);
            kernels::ring_mod(
                &p_rm,
                &mut s_rm,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut rm_out,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_rm,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            assert!(
                rm_out.iter().all(|&v| v == 0.0),
                "RingMod {wave:?} carrier above Nyquist (32 kHz @ 48 kHz) must suppress to 0.0 (got {:?})",
                &rm_out[..4]
            );
        }

        // Sub-ULP phase advance under sustained -8 octaves pitch CV (0.1 Hz * 0.5 * 2^-8 / 48 kHz
        // = 8.14e-9 cycles/sample): once phase reaches ~0.5 (where f32 ULP is 5.96e-8), compensated
        // phase accumulation must keep advancing smoothly rather than stalling permanently.
        let rm_slow = synth_engine_v2::voice::RingModSettings {
            carrier_freq: hz(0.1),
            carrier_wave: synth_engine_v2::voice::Waveform::Sine,
            mix: norm(1.0),
            freq_ratio: norm(0.0), // carrier_ratio(0.0) = 0.5
            key_track: norm(0.0),
        };
        let (p_slow, mut s_slow, mut h_slow) = prepare_node(
            IrNodeKind::RingMod { settings: rm_slow },
            rate_48,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let dry_one = [1.0_f32; 64];
        let cv_fast = [8.0_f32; 64]; // 0.1 * 0.25 * 256 = 6.4 Hz -> 3750 samples = 0.5 cycle
        let mut scratch = [0.0_f32; 64];
        for _ in 0..60 {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&dry_one);
            inputs[1] = InputBuffer::Patched(&cv_fast);
            kernels::ring_mod(
                &p_slow,
                &mut s_slow,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut scratch,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_slow,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let mut start_val = 0.0_f32;
        let cv_slow = [-8.0_f32; 64];
        for b in 0..3125 {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&dry_one);
            inputs[1] = InputBuffer::Patched(&cv_slow);
            kernels::ring_mod(
                &p_slow,
                &mut s_slow,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut scratch,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_slow,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 0 {
                start_val = scratch[0];
            }
        }
        let end_val = scratch[63];
        // Over 199,999 samples at dt = 0.1 * 0.25 * 2^-8 / 48000 = 2.0345e-9, phase advances
        // by 0.0004069 cycles (~0.00255 rad), changing sin(2pi*phase) by ~-0.00255 near 0.512.
        let delta = (end_val - start_val).abs();
        assert!(
            (delta - 0.00255).abs() < 0.0002,
            "RingMod carrier at 0.1 Hz * 0.25 with -8 oct CV must advance accurately past phase ~0.5 instead of stalling (start={start_val}, end={end_val}, delta={delta})"
        );

        // AdditiveOsc & FractalOsc at 1 Hz - 8 oct @ 192 kHz (dt = 2.0345e-8 < half-ULP at 0.5)
        // must advance smoothly past phase 0.5 instead of stalling.
        let add_settings = synth_engine_v2::voice::AdditiveOscSettings {
            tilt: norm(1.0),
            odd_even: norm(0.5),
            brightness: norm(0.0),
            randomize: norm(0.0),
            stretch: norm(0.0),
            level: norm(1.0),
            glide_time: sec(0.0),
        };
        let (p_add, mut s_add, mut h_add) = prepare_node(
            IrNodeKind::AdditiveOsc {
                settings: add_settings,
            },
            rate_192,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let set_1hz = [TimedControl::parameter(
            QuantumOffset::ZERO,
            kernels::SAMPLER_PITCH,
            ParameterValue::new(1.0).unwrap(),
        )];
        // Warm up to phase ~0.5 at +8 oct (256 Hz -> 375 samples at 192 kHz = 0.5 cycle).
        let mut add_buf = [0.0_f32; 64];
        for b in 0..6 {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_fast);
            kernels::additive_osc(
                &p_add,
                &mut s_add,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut add_buf,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_add,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &set_1hz } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let mut add_start = 0.0_f32;
        for b in 0..1000 {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_slow);
            kernels::additive_osc(
                &p_add,
                &mut s_add,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut add_buf,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_add,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 0 {
                add_start = add_buf[0];
            }
        }
        assert!(
            (add_buf[63] - add_start).abs() > 0.002,
            "AdditiveOsc at 1 Hz -8 oct @ 192 kHz must advance past phase ~0.5 (start={add_start}, end={})",
            add_buf[63]
        );

        let frac_settings = synth_engine_v2::voice::FractalOscSettings {
            roughness: norm(0.0), // fundamental only (a = 0)
            spacing: norm(0.5),
            dispersion: norm(0.0),
            spread: norm(0.0),
            level: norm(1.0),
            glide_time: sec(0.0),
        };
        let (p_fr, mut s_fr, mut h_fr) = prepare_node(
            IrNodeKind::FractalOsc {
                settings: frac_settings,
            },
            rate_192,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let mut fr_buf = [0.0_f32; 64];
        for b in 0..6 {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_fast);
            kernels::fractal_osc(
                &p_fr,
                &mut s_fr,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut fr_buf,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_fr,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &set_1hz } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let mut fr_start = 0.0_f32;
        for b in 0..1000 {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_slow);
            kernels::fractal_osc(
                &p_fr,
                &mut s_fr,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: &mut fr_buf,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_fr,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
            if b == 0 {
                fr_start = fr_buf[0];
            }
        }
        assert!(
            (fr_buf[63] - fr_start).abs() > 0.002,
            "FractalOsc at 1 Hz -8 oct @ 192 kHz must advance past phase ~0.5 (start={fr_start}, end={})",
            fr_buf[63]
        );
    }

    // 10c. AmFormant driven above Nyquist via +7 octaves pitch CV (440 Hz * 128 = 56,320 Hz
    // at 48 kHz) must suppress AC amplitude modulation so no aliased 8,320 Hz sidebands appear.
    {
        let am_settings = synth_engine_v2::voice::AmFormantSettings {
            vowel: norm(0.0),
            carrier_ratio: norm(0.5), // 1.0x formant carrier
            depth: norm(1.0),
            level: norm(1.0),
        };
        let (p_am, mut s_am, mut h_am) = prepare_node(
            IrNodeKind::AmFormant {
                settings: am_settings,
            },
            rate_48,
            ExecutionScope::Voice,
            ChannelLayout::Mono,
        );
        let trig = [
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_PITCH,
                ParameterValue::new(440.0).unwrap(),
            ),
            TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                ParameterValue::ONE,
            ),
        ];
        let mut am_out = vec![0.0_f32; 4096];
        let cv_hi = [7.0_f32; 64]; // 440 * 2^7 = 56,320 Hz (would alias to 8,320 Hz)
        for (b, chunk) in am_out.chunks_mut(64).enumerate() {
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&cv_hi);
            kernels::am_formant(
                &p_am,
                &mut s_am,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [None, None, None],
                    out: chunk,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut h_am,
                    timeline: QuantumTimeline::linear(None),
                    controls: if b == 0 { &trig } else { &[] },
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        // Carrier F1 at vowel=0.0 (/a/) is 800 Hz; an aliased 8,320 Hz modulator would create
        // strong sidebands at 8,320 +/- 800 Hz (7,520 and 9,120 Hz).
        let carrier_mag = dft_mag_hann(&am_out, 800.0, 48_000.0);
        let alias_sb =
            dft_mag_hann(&am_out, 7_520.0, 48_000.0).max(dft_mag_hann(&am_out, 9_120.0, 48_000.0));
        assert!(
            carrier_mag > 100.0 && alias_sb < carrier_mag * 1e-3,
            "AmFormant +7 oct pitch CV must suppress aliased 8,320 Hz sidebands (carrier={carrier_mag:.4}, alias_sb={alias_sb:.6})"
        );
    }

    // 11. Public timing_of / history_bytes queries must never overflow for extreme constructible
    // SampleRate::new(f32::MAX) across rate-scaled inserts (Convolver, ShimmerReverb, Vocoder).
    {
        let extreme_rate = SampleRate::new(f32::MAX).unwrap();
        let conv_kind = IrNodeKind::Convolver {
            settings: ConvolverSettings {
                ir_type: ImpulseResponse::Hall,
                decay: ConvolverDecay::new(1.0).unwrap(),
                mix: norm(1.0),
                pre_delay: ms(200.0),
                brightness: norm(1.0),
                dynamic: norm(1.0),
            },
        };
        let shim_kind = IrNodeKind::ShimmerReverb {
            settings: ShimmerReverbSettings {
                room_size: norm(1.0),
                decay: norm(0.8),
                damping: norm(0.5),
                pre_delay: synth_engine_v2::quantities::Seconds::new(0.5).unwrap(),
                pitch: Semitones::new(12.0).unwrap(),
                shimmer: norm(0.5),
                mix: norm(1.0),
            },
        };
        let voc_kind = IrNodeKind::Vocoder {
            settings: VocoderSettings {
                order: norm(0.5),
                window_size: ms(50.0),
                mix: norm(1.0),
            },
        };
        for kind in [conv_kind, shim_kind, voc_kind] {
            let timing = synth_engine_v2::node::timing_of(kind, extreme_rate);
            assert!(timing.history.as_u64() > 0);
            let bytes = synth_engine_v2::node::history_bytes(kind, extreme_rate);
            assert!(bytes > 0);
        }
    }
}
