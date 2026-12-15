//! Track B Phase 4 falsifier tests for core `synth_engine_v2` capabilities (B1, B2, B4).

use synth_engine_v2::{
    compile::{RenderConfig, compile},
    inserts::{ModalResonatorSettings, NodeVoiceCount},
    ir::{ExecutionScope, GraphIr, IrNodeKind, NodeId, PortId, SignalDomain},
    offline::render_offline,
    profile::HostProfile,
    quantities::{ChannelLayout, Hertz, MidiNote, NormalizedValue, SampleRate},
    time::{FrameCount, PlanPosition},
    tuning::{PreparedTuning, TuningTable},
};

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

fn render_modal_resonator(
    settings: ModalResonatorSettings,
    tuning: Option<PreparedTuning>,
    rate: SampleRate,
    frames: u64,
) -> Vec<f32> {
    let mut builder = GraphIr::builder()
        .node(
            NodeId::new(1),
            IrNodeKind::Impulse {
                position: PlanPosition::ZERO,
            },
            ExecutionScope::Global,
        )
        .node(
            NodeId::new(2),
            IrNodeKind::ModalResonator { settings },
            ExecutionScope::Global,
        )
        .node(NodeId::new(3), IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (NodeId::new(1), PortId::FIRST),
            (NodeId::new(2), PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (NodeId::new(2), PortId::FIRST),
            (NodeId::new(3), PortId::FIRST),
            SignalDomain::Audio,
        );
    if let Some(t) = tuning {
        builder = builder.tuning(ExecutionScope::Global, t);
    }
    let ir = builder.build().expect("modal resonator ir");
    let profile = HostProfile::harness(rate, FrameCount::new(64), ChannelLayout::Stereo)
        .expect("host profile");
    let plan = compile(&ir, &RenderConfig::new(profile))
        .into_plan()
        .expect("compile modal resonator");
    let output = render_offline(plan, FrameCount::new(frames), PlanPosition::ZERO, &[])
        .expect("render offline");
    output.as_chunks::<2>().0.iter().map(|f| f[0]).collect()
}

fn reference_rbj_modal_resonator_impulse(
    settings: ModalResonatorSettings,
    rate: SampleRate,
    frames: usize,
) -> Vec<f32> {
    // Exact pre-change RBJ TDF-II ModalResonator reference oracle (spread == 0, unit impulse at frame 0).
    assert_eq!(settings.spread, NormalizedValue::ZERO);
    let sr = rate.as_f32();
    let count = usize::from(settings.modes.as_u8()).min(16);
    let root = 440.0_f32 * 2.0_f32.powf((f32::from(settings.base_note.as_u8()) - 69.0) / 12.0);
    let brightness = settings.brightness.as_f32();
    let mix = settings.mix.as_f32();
    let mut coeff = [0.0_f32; 64];
    for i in 0..16 {
        let freq = root * ((i + 1) as f32);
        let start = i * 4;
        if freq < sr * 0.5 * 0.95 {
            let q = ((0.5 + settings.decay.as_f32() * 20.0)
                * (1.0 - i as f32 / 16.0 * (1.0 - brightness)))
                .max(0.5);
            let omega = std::f32::consts::TAU * freq / sr;
            let alpha = omega.sin() / (2.0 * q);
            let a0 = 1.0 + alpha;
            coeff[start] = alpha / a0;
            coeff[start + 1] = -alpha / a0;
            coeff[start + 2] = -2.0 * omega.cos() / a0;
            coeff[start + 3] = (1.0 - alpha) / a0;
        }
    }
    let mut mem = [0.0_f32; 32];
    let mut out = Vec::with_capacity(frames);
    for frame in 0..frames {
        let dry = if frame == 0 { 1.0_f32 } else { 0.0_f32 };
        let x = dry; // Mono Impulse widens to stereo [dry, dry], so (dry[0] + dry[1]) * 0.5 == dry.
        let mut y = 0.0_f32;
        for i in 0..count {
            let k = i * 4;
            let h = i * 2;
            let mode_out = coeff[k] * x + mem[h];
            mem[h] = 0.0 * x - coeff[k + 2] * mode_out + mem[h + 1];
            mem[h + 1] = coeff[k + 1] * x - coeff[k + 3] * mode_out;
            y += mode_out * (1.0 - i as f32 / count as f32 * (1.0 - brightness));
        }
        let wet = y / (count as f32).sqrt();
        out.push(dry * (1.0 - mix) + wet * mix);
    }
    out
}

// ============================================================================
// Phase 4a (B1): ModalResonator PreparedTuning integration
// ============================================================================
#[test]
fn b1_modal_resonator_follows_scope_prepared_tuning_and_preserves_12tet_bit_exact() {
    let rate = SampleRate::DVD_QUALITY;
    let settings = ModalResonatorSettings {
        base_note: MidiNote::new(60).unwrap(), // C4
        spread: NormalizedValue::ZERO,
        modes: NodeVoiceCount::new(4),
        decay: NormalizedValue::new(0.95).unwrap(),
        brightness: NormalizedValue::new(0.5).unwrap(),
        mix: NormalizedValue::FULL,
    };

    // 1. Untuned and explicit 12-TET PreparedTuning must be bit-for-bit identical to the
    // pre-change RBJ TDF-II reference across ordinary, low-note (MIDI 36 @ 48 kHz), and
    // high-rate (MIDI 60 @ 192 kHz) cases.
    let et12_tuning = PreparedTuning::equal_temperament().unwrap();
    for (label, note, sr, frames) in [
        ("C4 @ 48 kHz", 60, SampleRate::DVD_QUALITY, 8192_u64),
        ("C2 @ 48 kHz", 36, SampleRate::DVD_QUALITY, 4096_u64),
        (
            "C4 @ 192 kHz",
            60,
            SampleRate::new(192_000.0).unwrap(),
            4096_u64,
        ),
    ] {
        let case_settings = ModalResonatorSettings {
            base_note: MidiNote::new(note).unwrap(),
            ..settings
        };
        let expected = reference_rbj_modal_resonator_impulse(case_settings, sr, frames as usize);
        let untuned = render_modal_resonator(case_settings, None, sr, frames);
        let et12 = render_modal_resonator(case_settings, Some(et12_tuning.clone()), sr, frames);
        assert_eq!(
            untuned, expected,
            "Untuned ModalResonator ({label}) must stay bit-exact with pre-change RBJ reference"
        );
        assert_eq!(
            et12, expected,
            "Explicit 12-TET ModalResonator ({label}) must stay bit-exact with pre-change RBJ reference"
        );
    }
    let et12 = render_modal_resonator(settings, Some(et12_tuning), rate, 8192);
    let peak_12tet = find_peak_hz(&et12, 200.0, 350.0, 1.0, f64::from(rate.as_f32()));
    assert!(
        (peak_12tet - 261.63).abs() < 2.0,
        "12-TET C4 fundamental should peak near 261.63 Hz, got {peak_12tet:.2} Hz"
    );

    // 2. Custom tuning mapping MIDI 60 -> 500.0 Hz shifts fundamental peak to 500.0 Hz.
    let mut custom_freqs = [Hertz::A4; 128];
    custom_freqs[60] = Hertz::new(500.0).unwrap();
    let custom_tuning = PreparedTuning::from_frequencies(custom_freqs).unwrap();
    let custom = render_modal_resonator(settings, Some(custom_tuning), rate, 8192);
    let peak_custom = find_peak_hz(&custom, 200.0, 650.0, 1.0, f64::from(rate.as_f32()));
    assert!(
        (peak_custom - 500.0).abs() < 2.0,
        "Custom 500 Hz tuning must shift ModalResonator fundamental to 500 Hz, got {peak_custom:.2} Hz"
    );
    let mag_500 = dft_mag_hann(&custom, 500.0, f64::from(rate.as_f32()));
    let mag_261 = dft_mag_hann(&custom, 261.63, f64::from(rate.as_f32()));
    assert!(
        mag_500 > mag_261 * 20.0,
        "Custom 500 Hz peak ({mag_500:.4}) must strongly dominate 12-TET C4 ({mag_261:.4})"
    );

    // 3. 19-TET microtonal table shifts MIDI 60 to 440 * 2^(-9/19) ≈ 316.92 Hz.
    let et19_table = TuningTable::equal_temperament_19();
    let et19_tuning = PreparedTuning::prepare(&et19_table).unwrap();
    let expected_et19_hz = f64::from(
        et19_tuning
            .frequency_of(MidiNote::new(60).unwrap())
            .as_f32(),
    );
    let et19 = render_modal_resonator(settings, Some(et19_tuning), rate, 8192);
    let peak_et19 = find_peak_hz(&et19, 240.0, 400.0, 1.0, f64::from(rate.as_f32()));
    assert!(
        (peak_et19 - expected_et19_hz).abs() < 2.0,
        "19-TET C4 fundamental should peak near {expected_et19_hz:.2} Hz, got {peak_et19:.2} Hz"
    );

    // 4. Custom tuning frequency above Nyquist (30,000 Hz @ 48 kHz) stays finite and silent.
    let mut hi_freqs = [Hertz::new(30_000.0).unwrap(); 128];
    hi_freqs[60] = Hertz::new(30_000.0).unwrap();
    let hi_tuning = PreparedTuning::from_frequencies(hi_freqs).unwrap();
    let hi = render_modal_resonator(settings, Some(hi_tuning), rate, 512);
    assert!(
        hi.iter().all(|&v| v.is_finite() && v == 0.0),
        "Above-Nyquist custom tuning must produce finite silence"
    );

    // 5. Sub-20 Hz custom tuning (e.g. 1.01 Hz, where f32 biquad poles would round unstable)
    // must be explicitly refused during compilation rather than producing unstable amplification.
    let mut sub_freqs = [Hertz::A4; 128];
    sub_freqs[60] = Hertz::new(1.01).unwrap();
    let sub_tuning = PreparedTuning::from_frequencies(sub_freqs).unwrap();
    let sub_ir = GraphIr::builder()
        .node(
            NodeId::new(1),
            IrNodeKind::Impulse {
                position: PlanPosition::ZERO,
            },
            ExecutionScope::Global,
        )
        .node(
            NodeId::new(2),
            IrNodeKind::ModalResonator { settings },
            ExecutionScope::Global,
        )
        .node(NodeId::new(3), IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (NodeId::new(1), PortId::FIRST),
            (NodeId::new(2), PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (NodeId::new(2), PortId::FIRST),
            (NodeId::new(3), PortId::FIRST),
            SignalDomain::Audio,
        )
        .tuning(ExecutionScope::Global, sub_tuning)
        .build()
        .expect("sub-20 Hz ir");
    let profile = HostProfile::harness(rate, FrameCount::new(64), ChannelLayout::Stereo).unwrap();
    let sub_err = compile(&sub_ir, &RenderConfig::new(profile))
        .into_plan()
        .expect_err("ModalResonator must reject custom tuning root below 20 Hz (1.01 Hz)");
    let sub_msg = sub_err.to_string();
    assert!(
        sub_msg.contains("base_note tuned frequency (minimum 20 Hz)"),
        "Sub-20 Hz tuned frequency refusal must identify tuned frequency and 20 Hz minimum, got: {sub_msg}"
    );

    // 6. Minimum accepted custom tuning (20.0 Hz) remains strictly bounded over 2 s at 48 & 192 kHz,
    // and low-frequency custom tuning at 192 kHz (22.0 Hz) preserves exact modal pitch (no f32 detuning).
    let mut lo_freqs = [Hertz::A4; 128];
    lo_freqs[60] = Hertz::new(20.0).unwrap();
    let lo_tuning = PreparedTuning::from_frequencies(lo_freqs).unwrap();
    let lo_settings = ModalResonatorSettings {
        spread: NormalizedValue::FULL,
        modes: NodeVoiceCount::new(16),
        decay: NormalizedValue::FULL,
        ..settings
    };
    for sr in [SampleRate::DVD_QUALITY, SampleRate::new(192_000.0).unwrap()] {
        let frames = (sr.as_f32() * 2.0) as u64;
        let lo = render_modal_resonator(lo_settings, Some(lo_tuning.clone()), sr, frames);
        let peak = lo.iter().fold(0.0_f32, |m, &v| m.max(v.abs()));
        assert!(
            lo.iter().all(|v| v.is_finite()) && peak < 1.0,
            "ModalResonator at 20 Hz ({} Hz) must stay strictly bounded (peak={peak})",
            sr.as_f32()
        );
    }
    let mut f22 = [Hertz::A4; 128];
    f22[60] = Hertz::new(22.0).unwrap();
    let tuning_22 = PreparedTuning::from_frequencies(f22).unwrap();
    let settings_22 = ModalResonatorSettings {
        spread: NormalizedValue::ZERO,
        modes: NodeVoiceCount::new(4),
        decay: NormalizedValue::FULL,
        ..settings
    };
    let sr_192 = SampleRate::new(192_000.0).unwrap();
    let out_22 = render_modal_resonator(settings_22, Some(tuning_22), sr_192, 384_000);
    // Decimate 16:1 (effective 12 kHz) for fast, exact low-frequency DFT resolution.
    let decimated: Vec<f32> = out_22.iter().step_by(16).copied().collect();
    let peak_22 = find_peak_hz(&decimated, 16.0, 28.0, 0.25, 12_000.0);
    assert!(
        (peak_22 - 22.0).abs() < 0.25,
        "ModalResonator 22 Hz @ 192 kHz must preserve exact pitch rather than detuning to ~19.7 Hz (got {peak_22:.2} Hz)"
    );

    // 7. Custom low-mid frequency (101.25 Hz @ 48 kHz, max decay) also stays pitch-accurate
    // on the TPT SVF path without f32 RBJ denominator drift.
    let mut f101 = [Hertz::A4; 128];
    f101[60] = Hertz::new(101.25).unwrap();
    let tuning_101 = PreparedTuning::from_frequencies(f101).unwrap();
    let out_101 = render_modal_resonator(settings_22, Some(tuning_101), rate, 48_000);
    let decimated_101: Vec<f32> = out_101.iter().step_by(4).copied().collect();
    let peak_101 = find_peak_hz(&decimated_101, 99.0, 103.5, 0.1, 12_000.0);
    assert!(
        (peak_101 - 101.25).abs() < 0.05,
        "ModalResonator 101.25 Hz @ 48 kHz must stay within 0.05 Hz (got {peak_101:.4} Hz)"
    );
}

// ============================================================================
// Phase 4b (B2): Global plan-migration expansion across Stage 9–11 inserts
// ============================================================================
#[cfg(feature = "simulated-ingress")]
mod phase4b_global_migration {
    use super::*;
    use synth_engine_v2::{
        controller::BipolarValue,
        host::session::{
            SessionCommandCapacity, SessionLimits, SessionOutcome,
            transfer::{
                ContinuationLimits, SessionAudio, SessionControl, SessionTransferLimits,
                replacement::{
                    PlanReplacementError, PlanReplacementKind, PlanReplacementOutcome,
                    RunningEditMode, RunningReplacementRequest,
                },
            },
        },
        inserts::{
            BbdDelaySettings, ChorusSettings, ConvolverDecay, ConvolverSettings,
            CrossoverSplitterSettings, EnsembleChorusSettings, EqSettings, FftSizeOption,
            FlangerSettings, FrequencyShifterSettings, GranularFxSettings, ImpulseResponse,
            LimiterSettings, PhaseVocoderSettings, PhaserSettings, ReverbSettings, ReverseGateMode,
            ReverseGateReverbSettings, ReverseGateTrigger, ShimmerReverbSettings,
            SpectralBlurSettings, TransientShaperSettings, UnivibeSettings, VocoderSettings,
            WaveshaperCurve, WaveshaperSettings,
        },
        ir::{NoteProducerDeclaration, PlanDeclarations, parameters},
        plan::CompiledPlan,
        quantities::{
            Amplitude, BitDepth, CutoffFrequency, Decibels, EventCount, Gain, HeldNoteCount,
            Milliseconds, ParameterValue, PreparedBytes, RecordCount, Resonance, Seconds,
            Semitones, Velocity,
        },
        render::AudioBlockMut,
        schedule::{AdmittedCompiledStream, CompiledPayload, PlanEvent},
        time::SampleTime,
    };

    const SRC: NodeId = NodeId::new(10);
    const EXTRA_UP: NodeId = NodeId::new(15);
    const INSERT: NodeId = NodeId::new(20);
    const EXTRA_DOWN: NodeId = NodeId::new(25);
    const TRIM: NodeId = NodeId::new(30);
    const OUT: NodeId = NodeId::new(40);
    const ENV: NodeId = NodeId::new(11);
    const AMP: NodeId = NodeId::new(12);

    fn profile(hz: f32) -> HostProfile {
        HostProfile::harness(
            SampleRate::new(hz).unwrap(),
            FrameCount::new(256),
            ChannelLayout::Stereo,
        )
        .unwrap()
    }

    fn limits() -> SessionTransferLimits {
        SessionTransferLimits {
            session: SessionLimits {
                commands: SessionCommandCapacity::new(8).unwrap(),
                command_bytes: PreparedBytes::measured(256_000),
            },
            control_bytes: PreparedBytes::measured(256_000),
        }
    }

    fn witness_limits() -> ContinuationLimits {
        ContinuationLimits {
            maximum_transition_records: RecordCount::limit(4_096).unwrap(),
            maximum_stamped_events: EventCount::limit(4_096).unwrap(),
            witness_bytes: PreparedBytes::limit(256_000).unwrap(),
            transition_bytes: PreparedBytes::limit(256_000).unwrap(),
        }
    }

    fn collect(control: &mut SessionControl, audio: &mut SessionAudio) {
        while let Some(packet) = audio.take_completed() {
            let receipt = control.collect(packet).unwrap();
            assert!(matches!(receipt.outcome, SessionOutcome::Applied { .. }));
        }
    }

    fn render_stereo_zero_alloc(audio: &mut SessionAudio, frames: usize) -> Vec<u32> {
        let mut out = vec![0.0_f32; frames * 2];
        let mut offset = 0;
        while offset < frames {
            let n = 64.min(frames - offset);
            let block = AudioBlockMut::new(
                &mut out[offset * 2..(offset + n) * 2],
                n,
                ChannelLayout::Stereo,
            )
            .unwrap();
            let stats = allocation_counter::measure(|| {
                audio.render(block).unwrap();
            });
            assert_eq!(
                stats.count_total, 0,
                "audio render must perform zero heap allocations"
            );
            offset += n;
        }
        out.into_iter().map(f32::to_bits).collect()
    }

    fn stage_9_11_inserts() -> Vec<(&'static str, IrNodeKind, bool)> {
        vec![
            (
                "Waveshaper",
                IrNodeKind::Waveshaper {
                    settings: WaveshaperSettings {
                        curve: WaveshaperCurve::SoftClip,
                        drive: NormalizedValue::new(0.6).unwrap(),
                        bias: BipolarValue::new(0.1).unwrap(),
                        symmetry: BipolarValue::new(-0.1).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                false,
            ),
            (
                "Phaser",
                IrNodeKind::Phaser {
                    settings: PhaserSettings {
                        rate: Hertz::new(1.5).unwrap(),
                        depth: NormalizedValue::new(0.8).unwrap(),
                        feedback: BipolarValue::new(0.5).unwrap(),
                        center_freq: Hertz::new(800.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "Univibe",
                IrNodeKind::Univibe {
                    settings: UnivibeSettings {
                        rate: Hertz::new(2.0).unwrap(),
                        depth: NormalizedValue::new(0.75).unwrap(),
                        feedback: NormalizedValue::new(0.4).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "Flanger",
                IrNodeKind::Flanger {
                    settings: FlangerSettings {
                        rate: Hertz::new(0.8).unwrap(),
                        depth: NormalizedValue::new(0.7).unwrap(),
                        feedback: BipolarValue::new(0.5).unwrap(),
                        delay: Milliseconds::new(4.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "EnsembleChorus",
                IrNodeKind::EnsembleChorus {
                    settings: EnsembleChorusSettings {
                        rate: Hertz::new(0.9).unwrap(),
                        depth: Milliseconds::new(2.0).unwrap(),
                        base_delay: Milliseconds::new(8.0).unwrap(),
                        mix: NormalizedValue::FULL,
                        tone: NormalizedValue::new(0.7).unwrap(),
                        noise: NormalizedValue::ZERO,
                        stereo_width: NormalizedValue::FULL,
                        voices: NodeVoiceCount::new(3),
                    },
                },
                true,
            ),
            (
                "TransientShaper",
                IrNodeKind::TransientShaper {
                    settings: TransientShaperSettings {
                        attack: Decibels::new(6.0).unwrap(),
                        sustain: Decibels::new(-3.0).unwrap(),
                        sensitivity: NormalizedValue::new(0.6).unwrap(),
                        window: Milliseconds::new(10.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "CrossoverSplitter",
                IrNodeKind::CrossoverSplitter {
                    settings: CrossoverSplitterSettings {
                        frequency: Hertz::new(600.0).unwrap(),
                        low_gain: NormalizedValue::new(0.8).unwrap(),
                        high_gain: NormalizedValue::new(0.4).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "FrequencyShifter",
                IrNodeKind::FrequencyShifter {
                    settings: FrequencyShifterSettings {
                        shift: Hertz::new(45.0).unwrap(),
                        mix: NormalizedValue::FULL,
                        mode: NormalizedValue::new(0.1).unwrap(),
                    },
                },
                true,
            ),
            (
                "ModalResonator",
                IrNodeKind::ModalResonator {
                    settings: ModalResonatorSettings {
                        base_note: MidiNote::new(60).unwrap(),
                        spread: NormalizedValue::new(0.2).unwrap(),
                        modes: NodeVoiceCount::new(6),
                        decay: NormalizedValue::new(0.9).unwrap(),
                        brightness: NormalizedValue::new(0.6).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "BbdDelay",
                IrNodeKind::BbdDelay {
                    settings: BbdDelaySettings {
                        time: Seconds::new(0.012).unwrap(),
                        feedback: NormalizedValue::new(0.6).unwrap(),
                        tone: NormalizedValue::new(0.7).unwrap(),
                        wow_flutter: NormalizedValue::new(0.15).unwrap(),
                        clock_noise: NormalizedValue::ZERO,
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "Reverb",
                IrNodeKind::Reverb {
                    settings: ReverbSettings {
                        room_size: NormalizedValue::new(0.8).unwrap(),
                        pre_delay: Seconds::new(0.005).unwrap(),
                        damping: NormalizedValue::new(0.4).unwrap(),
                        width: NormalizedValue::FULL,
                        mix: NormalizedValue::FULL,
                        decay: NormalizedValue::new(0.75).unwrap(),
                        diffusion: NormalizedValue::new(0.7).unwrap(),
                        low_cut: Hertz::new(80.0).unwrap(),
                    },
                },
                true,
            ),
            (
                "Chorus",
                IrNodeKind::Chorus {
                    settings: ChorusSettings {
                        rate: Hertz::new(1.2).unwrap(),
                        depth: NormalizedValue::new(0.6).unwrap(),
                        mix: NormalizedValue::FULL,
                        voices: NodeVoiceCount::new(3),
                    },
                },
                true,
            ),
            (
                "Eq",
                IrNodeKind::Eq {
                    settings: EqSettings {
                        low_frequency: Hertz::new(200.0).unwrap(),
                        low_gain: Decibels::new(4.0).unwrap(),
                        mid_frequency: Hertz::new(1_000.0).unwrap(),
                        mid_gain: Decibels::new(-3.0).unwrap(),
                        mid_q: Resonance::new(1.2).unwrap(),
                        high_frequency: Hertz::new(5_000.0).unwrap(),
                        high_gain: Decibels::new(3.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "Limiter",
                IrNodeKind::Limiter {
                    settings: LimiterSettings {
                        ceiling: Decibels::new(-6.0).unwrap(),
                        look_ahead: Milliseconds::new(2.0).unwrap(),
                        release: Milliseconds::new(40.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "ReverseGateReverb",
                IrNodeKind::ReverseGateReverb {
                    settings: ReverseGateReverbSettings {
                        window: Milliseconds::new(100.0).unwrap(),
                        mode: ReverseGateMode::Reverse,
                        trigger: ReverseGateTrigger::Periodic,
                        threshold: Decibels::new(-24.0).unwrap(),
                        gate_time: Milliseconds::new(20.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "GranularFx",
                IrNodeKind::GranularFx {
                    settings: GranularFxSettings {
                        buffer: Seconds::new(0.5).unwrap(),
                        grain_size: Milliseconds::new(15.0).unwrap(),
                        density: NormalizedValue::new(0.6).unwrap(),
                        position: NormalizedValue::new(0.2).unwrap(),
                        pos_spread: NormalizedValue::new(0.1).unwrap(),
                        pitch_spread: NormalizedValue::new(0.1).unwrap(),
                        pan_spread: NormalizedValue::new(0.5).unwrap(),
                        freeze: false,
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "ShimmerReverb",
                IrNodeKind::ShimmerReverb {
                    settings: ShimmerReverbSettings {
                        room_size: NormalizedValue::new(0.75).unwrap(),
                        decay: NormalizedValue::new(0.7).unwrap(),
                        damping: NormalizedValue::new(0.4).unwrap(),
                        pre_delay: Seconds::new(0.005).unwrap(),
                        pitch: Semitones::new(12.0).unwrap(),
                        shimmer: NormalizedValue::new(0.5).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "Convolver",
                IrNodeKind::Convolver {
                    settings: ConvolverSettings {
                        ir_type: ImpulseResponse::Room,
                        mix: NormalizedValue::FULL,
                        pre_delay: Milliseconds::new(2.0).unwrap(),
                        decay: ConvolverDecay::new(0.2).unwrap(),
                        brightness: NormalizedValue::new(0.7).unwrap(),
                        dynamic: NormalizedValue::ZERO,
                    },
                },
                true,
            ),
            (
                "PhaseVocoder",
                IrNodeKind::PhaseVocoder {
                    settings: PhaseVocoderSettings {
                        fft_size: FftSizeOption::Fft512,
                        mix: NormalizedValue::FULL,
                        freeze: false,
                        pitch_shift: Semitones::new(5.0).unwrap(),
                    },
                },
                true,
            ),
            (
                "SpectralBlur",
                IrNodeKind::SpectralBlur {
                    settings: SpectralBlurSettings {
                        fft_size: FftSizeOption::Fft512,
                        mix: NormalizedValue::FULL,
                        freeze: false,
                        blur_time: NormalizedValue::new(0.7).unwrap(),
                        blur_freq: NormalizedValue::new(0.3).unwrap(),
                    },
                },
                true,
            ),
            (
                "Vocoder",
                IrNodeKind::Vocoder {
                    settings: VocoderSettings {
                        order: NormalizedValue::new(0.5).unwrap(),
                        window_size: Milliseconds::new(10.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                true,
            ),
            (
                "MidSide",
                IrNodeKind::MidSide {
                    width: NormalizedValue::new(0.75).unwrap(),
                    mid_gain: Gain::new(1.0).unwrap(),
                    side_gain: Gain::new(1.2).unwrap(),
                    rotation: BipolarValue::new(0.2).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                false,
            ),
            (
                "TiltEq",
                IrNodeKind::TiltEq {
                    tilt: BipolarValue::new(0.5).unwrap(),
                    center: CutoffFrequency::new(1_000.0).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                true,
            ),
            (
                "HardClipDistortion",
                IrNodeKind::HardClipDistortion {
                    drive: NormalizedValue::new(0.6).unwrap(),
                    tone: NormalizedValue::new(0.4).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                true,
            ),
            (
                "TubeDistortion",
                IrNodeKind::TubeDistortion {
                    drive: NormalizedValue::new(0.6).unwrap(),
                    tone: NormalizedValue::new(0.4).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                true,
            ),
            (
                "FoldbackDistortion",
                IrNodeKind::FoldbackDistortion {
                    drive: NormalizedValue::new(0.6).unwrap(),
                    tone: NormalizedValue::new(0.4).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                true,
            ),
            (
                "BitcrushDistortion",
                IrNodeKind::BitcrushDistortion {
                    drive: NormalizedValue::new(0.5).unwrap(),
                    tone: NormalizedValue::new(0.4).unwrap(),
                    mix: NormalizedValue::FULL,
                    bit_depth: BitDepth::new(6.0).unwrap(),
                },
                true,
            ),
            (
                "VariableDistortion",
                IrNodeKind::VariableDistortion {
                    drive: NormalizedValue::new(0.6).unwrap(),
                    tone: NormalizedValue::new(0.4).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                true,
            ),
        ]
    }

    fn build_insert_plan(
        kind: IrNodeKind,
        extra_upstream: bool,
        insert_id: NodeId,
        prof: HostProfile,
    ) -> CompiledPlan {
        let mut builder = GraphIr::builder()
            .node(
                SRC,
                IrNodeKind::Saw {
                    frequency: Hertz::new(223.0).unwrap(),
                    amplitude: Amplitude::new(0.65).unwrap(),
                },
                ExecutionScope::Global,
            )
            .node(insert_id, kind, ExecutionScope::Global)
            .node(OUT, IrNodeKind::Output, ExecutionScope::Global);
        let upstream = if extra_upstream {
            builder = builder
                .node(
                    EXTRA_UP,
                    IrNodeKind::Gain {
                        factor: Gain::UNITY,
                    },
                    ExecutionScope::Global,
                )
                .connect(
                    (SRC, PortId::FIRST),
                    (EXTRA_UP, PortId::FIRST),
                    SignalDomain::Audio,
                );
            EXTRA_UP
        } else {
            SRC
        };
        let ir = builder
            .connect(
                (upstream, PortId::FIRST),
                (insert_id, PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (insert_id, PortId::FIRST),
                (OUT, PortId::FIRST),
                SignalDomain::Audio,
            )
            .build()
            .expect("insert graph ir");
        compile(&ir, &RenderConfig::new(prof))
            .into_plan()
            .expect("compile insert plan")
    }

    #[derive(Clone, Copy)]
    enum StoppedSwapMode {
        Uninterrupted,
        CompatibleMigrated,
        /// Preserves `SRC` state bit-exact while giving the insert a fresh `NodeId` so only the
        /// insert starts fresh (isolating insert state from source phase).
        IsolateFreshInsert,
    }

    fn run_stopped_swap(
        kind: IrNodeKind,
        mode: StoppedSwapMode,
        warmup_frames: usize,
        tail_frames: usize,
        prof: HostProfile,
    ) -> Vec<u32> {
        const FRESH_INSERT: NodeId = NodeId::new(21);
        let old = build_insert_plan(kind, false, INSERT, prof);
        let stream = AdmittedCompiledStream::admit(&old, &[]).unwrap();
        let (mut control, mut audio) =
            SessionControl::prepare(old.into(), stream, prof, limits()).unwrap();
        audio
            .enqueue(control.prepare_play(SampleTime::ZERO).unwrap())
            .unwrap();
        render_stereo_zero_alloc(&mut audio, warmup_frames);
        collect(&mut control, &mut audio);
        audio
            .enqueue(control.prepare_stop(audio.clock()).unwrap())
            .unwrap();
        render_stereo_zero_alloc(&mut audio, 64);
        collect(&mut control, &mut audio);

        match mode {
            StoppedSwapMode::Uninterrupted => {
                render_stereo_zero_alloc(&mut audio, 128);
            }
            StoppedSwapMode::CompatibleMigrated | StoppedSwapMode::IsolateFreshInsert => {
                let fresh_insert = matches!(mode, StoppedSwapMode::IsolateFreshInsert);
                let new = build_insert_plan(
                    kind,
                    true,
                    if fresh_insert { FRESH_INSERT } else { INSERT },
                    prof,
                );
                let stream = AdmittedCompiledStream::admit(&new, &[]).unwrap();
                let candidate = control
                    .prepare_compatible_replacement(new.into(), stream, prof, limits())
                    .unwrap();
                if fresh_insert {
                    assert_eq!(
                        candidate.compatible_records(),
                        RecordCount::measured(1),
                        "isolated negative control must migrate only the source"
                    );
                } else {
                    assert!(
                        candidate.compatible_records().get() >= 2,
                        "both source and Stage 9–11 insert must migrate (got {:?})",
                        candidate.compatible_records()
                    );
                }
                render_stereo_zero_alloc(&mut audio, 128);
                let mut returned = None;
                let stats = allocation_counter::measure(|| {
                    returned = Some(audio.install_replacement(candidate).unwrap());
                });
                assert_eq!(
                    stats.count_total, 0,
                    "install_replacement must not allocate"
                );
                let returned = returned.unwrap();
                assert!(matches!(
                    returned.outcome(),
                    Some(PlanReplacementOutcome::Installed(_))
                ));
                let receipt = control.collect_replacement(returned).unwrap();
                assert!(matches!(
                    receipt.outcome,
                    PlanReplacementOutcome::Installed(_)
                ));
            }
        }

        audio
            .enqueue(control.prepare_play(audio.clock()).unwrap())
            .unwrap();
        let out = render_stereo_zero_alloc(&mut audio, tail_frames);
        collect(&mut control, &mut audio);
        out
    }

    #[test]
    fn b2_all_stage_9_11_global_inserts_preserve_state_bit_exact_across_slot_relocation() {
        let prof = profile(48_000.0);
        let inserts = stage_9_11_inserts();
        assert_eq!(inserts.len(), 28, "must cover all 28 Stage 9–11 inserts");

        for (name, kind, stateful) in inserts {
            let warmup = 6144;
            let tail = 2048;
            let reference =
                run_stopped_swap(kind, StoppedSwapMode::Uninterrupted, warmup, tail, prof);
            assert!(
                reference.iter().any(|bits| bits & 0x7fff_ffff != 0),
                "{name}: reference output must be non-silent"
            );
            let migrated = run_stopped_swap(
                kind,
                StoppedSwapMode::CompatibleMigrated,
                warmup,
                tail,
                prof,
            );
            assert_eq!(
                migrated, reference,
                "{name}: compatible replacement must preserve full DSP state bit-exact across slot relocation"
            );
            if stateful {
                let fresh_insert_only = run_stopped_swap(
                    kind,
                    StoppedSwapMode::IsolateFreshInsert,
                    warmup,
                    tail,
                    prof,
                );
                assert_ne!(
                    fresh_insert_only, reference,
                    "{name}: isolating a fresh insert while keeping source state must diverge from reference"
                );
            }
        }
    }

    fn build_voice_plus_insert_plan(
        kind: IrNodeKind,
        trim_level: f32,
        extra_downstream: bool,
        prof: HostProfile,
    ) -> CompiledPlan {
        let mut builder = GraphIr::builder()
            .declaring(PlanDeclarations {
                voices_per_instrument: synth_engine_v2::quantities::VoiceCount::measured(2),
                held_notes: HeldNoteCount::measured(2),
                note_producers: vec![NoteProducerDeclaration {
                    compiled: true,
                    simultaneous_notes: HeldNoteCount::measured(2),
                    simultaneous_holds: EventCount::NONE,
                }],
                ..PlanDeclarations::default()
            })
            .node(
                SRC,
                IrNodeKind::Saw {
                    frequency: Hertz::new(220.0).unwrap(),
                    amplitude: Amplitude::new(0.7).unwrap(),
                },
                ExecutionScope::Voice,
            )
            .node(
                ENV,
                IrNodeKind::Envelope {
                    attack: Seconds::new(0.001).unwrap(),
                    decay: Seconds::new(0.01).unwrap(),
                    sustain: NormalizedValue::FULL,
                    release: Seconds::new(0.02).unwrap(),
                    velocity_sensitivity: NormalizedValue::ZERO,
                    shaping: Default::default(),
                },
                ExecutionScope::Voice,
            )
            .node(AMP, IrNodeKind::Amplifier, ExecutionScope::Voice)
            .node(INSERT, kind, ExecutionScope::Global)
            .node(
                TRIM,
                IrNodeKind::Trim {
                    level: Amplitude::new(trim_level).unwrap(),
                },
                ExecutionScope::Global,
            )
            .node(OUT, IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (SRC, PortId::FIRST),
                (AMP, PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (ENV, PortId::FIRST),
                (AMP, synth_engine_v2::node::AMPLIFIER_CONTROL),
                SignalDomain::Control,
            )
            .connect(
                (AMP, PortId::FIRST),
                (INSERT, PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (INSERT, PortId::FIRST),
                (TRIM, PortId::FIRST),
                SignalDomain::Audio,
            );
        let final_node = if extra_downstream {
            builder = builder
                .node(
                    EXTRA_DOWN,
                    IrNodeKind::Trim {
                        level: Amplitude::UNITY,
                    },
                    ExecutionScope::Global,
                )
                .connect(
                    (TRIM, PortId::FIRST),
                    (EXTRA_DOWN, PortId::FIRST),
                    SignalDomain::Audio,
                );
            EXTRA_DOWN
        } else {
            TRIM
        };
        let ir = builder
            .connect(
                (final_node, PortId::FIRST),
                (OUT, PortId::FIRST),
                SignalDomain::Audio,
            )
            .tuning(
                ExecutionScope::Voice,
                PreparedTuning::equal_temperament().unwrap(),
            )
            .build()
            .expect("voice + insert ir");
        compile(&ir, &RenderConfig::new(prof))
            .into_plan()
            .expect("compile voice + insert plan")
    }

    fn note_events(plan: &CompiledPlan) -> Vec<PlanEvent> {
        let slot = plan.resolve_note(ENV).unwrap();
        let key = MidiNote::new(60).unwrap();
        vec![
            PlanEvent::new(
                PlanPosition::new(0),
                CompiledPayload::NoteOn {
                    slot,
                    key,
                    velocity: Velocity::FULL,
                },
            ),
            PlanEvent::new(
                PlanPosition::new(3584),
                CompiledPayload::NoteOff { slot, key },
            ),
        ]
    }

    #[test]
    fn b2_running_live_plan_swap_preserves_insert_tails_on_trim_edit_and_downstream_addition() {
        let prof = profile(48_000.0);
        let tail_inserts = [
            (
                "Reverb",
                IrNodeKind::Reverb {
                    settings: ReverbSettings {
                        room_size: NormalizedValue::new(0.85).unwrap(),
                        pre_delay: Seconds::new(0.004).unwrap(),
                        damping: NormalizedValue::new(0.3).unwrap(),
                        width: NormalizedValue::FULL,
                        mix: NormalizedValue::FULL,
                        decay: NormalizedValue::new(0.85).unwrap(),
                        diffusion: NormalizedValue::new(0.8).unwrap(),
                        low_cut: Hertz::new(80.0).unwrap(),
                    },
                },
            ),
            (
                "BbdDelay",
                IrNodeKind::BbdDelay {
                    settings: BbdDelaySettings {
                        time: Seconds::new(0.015).unwrap(),
                        feedback: NormalizedValue::new(0.75).unwrap(),
                        tone: NormalizedValue::new(0.7).unwrap(),
                        wow_flutter: NormalizedValue::new(0.1).unwrap(),
                        clock_noise: NormalizedValue::ZERO,
                        mix: NormalizedValue::FULL,
                    },
                },
            ),
            (
                "ShimmerReverb",
                IrNodeKind::ShimmerReverb {
                    settings: ShimmerReverbSettings {
                        room_size: NormalizedValue::new(0.8).unwrap(),
                        decay: NormalizedValue::new(0.8).unwrap(),
                        damping: NormalizedValue::new(0.3).unwrap(),
                        pre_delay: Seconds::new(0.004).unwrap(),
                        pitch: Semitones::new(12.0).unwrap(),
                        shimmer: NormalizedValue::new(0.5).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
            ),
            (
                "Convolver",
                IrNodeKind::Convolver {
                    settings: ConvolverSettings {
                        ir_type: ImpulseResponse::Hall,
                        mix: NormalizedValue::FULL,
                        pre_delay: Milliseconds::new(2.0).unwrap(),
                        decay: ConvolverDecay::new(0.25).unwrap(),
                        brightness: NormalizedValue::new(0.7).unwrap(),
                        dynamic: NormalizedValue::ZERO,
                    },
                },
            ),
            (
                "PhaseVocoder",
                IrNodeKind::PhaseVocoder {
                    settings: PhaseVocoderSettings {
                        fft_size: FftSizeOption::Fft512,
                        mix: NormalizedValue::FULL,
                        freeze: false,
                        pitch_shift: Semitones::new(7.0).unwrap(),
                    },
                },
            ),
            (
                "ModalResonator",
                IrNodeKind::ModalResonator {
                    settings: ModalResonatorSettings {
                        base_note: MidiNote::new(60).unwrap(),
                        spread: NormalizedValue::new(0.15).unwrap(),
                        modes: NodeVoiceCount::new(6),
                        decay: NormalizedValue::new(0.95).unwrap(),
                        brightness: NormalizedValue::new(0.7).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
            ),
        ];

        for (name, kind) in tail_inserts {
            // Case A: Exact continuation (Trim level edit while note & insert tail are active).
            {
                let old = build_voice_plus_insert_plan(kind, 0.8, false, prof);
                let base_events = note_events(&old);
                let mut ref_events = base_events.clone();
                // After rendering 4096 host frames (64 frames initial carry), the next quantum
                // begins at plan position `4096 - 64 = 4032`, while all 6 insert tails are active.
                ref_events.push(PlanEvent::new(
                    PlanPosition::new(4032),
                    CompiledPayload::SetParameter {
                        slot: old.resolve_parameter(TRIM, parameters::TRIM_LEVEL).unwrap(),
                        value: ParameterValue::new(0.5).unwrap(),
                    },
                ));
                ref_events.sort_by_key(|e| e.position());
                let (mut ref_ctrl, mut ref_audio) = SessionControl::prepare(
                    old.clone().into(),
                    AdmittedCompiledStream::admit(&old, &ref_events).unwrap(),
                    prof,
                    limits(),
                )
                .unwrap();
                ref_audio
                    .enqueue(ref_ctrl.prepare_play(SampleTime::ZERO).unwrap())
                    .unwrap();
                let reference = render_stereo_zero_alloc(&mut ref_audio, 6144);
                collect(&mut ref_ctrl, &mut ref_audio);

                let (mut ctrl, mut audio) = SessionControl::prepare(
                    old.clone().into(),
                    AdmittedCompiledStream::admit(&old, &base_events).unwrap(),
                    prof,
                    limits(),
                )
                .unwrap();
                let mut play = ctrl.prepare_play(SampleTime::ZERO).unwrap();
                play.prepare_continuation_witness(witness_limits()).unwrap();
                audio.enqueue(play).unwrap();
                let mut live = render_stereo_zero_alloc(&mut audio, 4096);
                collect(&mut ctrl, &mut audio);

                let next = build_voice_plus_insert_plan(kind, 0.5, false, prof);
                let next_stream =
                    AdmittedCompiledStream::admit(&next, &note_events(&next)).unwrap();
                let candidate = ctrl
                    .prepare_running_replacement(
                        next.into(),
                        next_stream,
                        RunningReplacementRequest {
                            profile: prof,
                            transfer: limits(),
                            song_end: None,
                            maximum_timeline_events: EventCount::limit(4_096).unwrap(),
                            mode: RunningEditMode::ContinueOrReset(witness_limits()),
                        },
                        |_| Some(audio.clock()),
                    )
                    .unwrap();
                assert_eq!(
                    candidate.kind(),
                    PlanReplacementKind::RunningCompatible,
                    "{name}: live Trim edit must use RunningCompatible"
                );
                let mut active = audio.begin_running_replacement(candidate).unwrap();
                let mut swap_block = [0.0_f32; 128];
                let stats = allocation_counter::measure(|| {
                    audio
                        .render_running_replacement(
                            &mut active,
                            AudioBlockMut::new(&mut swap_block, 64, ChannelLayout::Stereo).unwrap(),
                        )
                        .unwrap();
                });
                assert_eq!(stats.count_total, 0);
                assert!(matches!(
                    active.outcome(),
                    Some(PlanReplacementOutcome::Installed(_))
                ));
                let receipt = ctrl.collect_replacement(active).unwrap();
                assert!(matches!(
                    receipt.outcome,
                    PlanReplacementOutcome::Installed(_)
                ));
                live.extend(swap_block.into_iter().map(f32::to_bits));
                live.extend(render_stereo_zero_alloc(&mut audio, 2048 - 64));
                assert!(
                    live[4096 * 2..4224 * 2]
                        .iter()
                        .any(|bits| bits & 0x7fff_ffff != 0),
                    "{name}: immediate post-swap tail must be non-silent"
                );
                assert_eq!(
                    live, reference,
                    "{name}: live Trim continuation must match single-plan reference bit-exact"
                );
            }

            // Case B: Structural continuation (adding a downstream unity Trim node mid-ringout).
            {
                let old = build_voice_plus_insert_plan(kind, 0.8, false, prof);
                let base_events = note_events(&old);
                let (mut ref_ctrl, mut ref_audio) = SessionControl::prepare(
                    old.clone().into(),
                    AdmittedCompiledStream::admit(&old, &base_events).unwrap(),
                    prof,
                    limits(),
                )
                .unwrap();
                ref_audio
                    .enqueue(ref_ctrl.prepare_play(SampleTime::ZERO).unwrap())
                    .unwrap();
                let reference = render_stereo_zero_alloc(&mut ref_audio, 6144);
                collect(&mut ref_ctrl, &mut ref_audio);

                let (mut ctrl, mut audio) = SessionControl::prepare(
                    old.clone().into(),
                    AdmittedCompiledStream::admit(&old, &base_events).unwrap(),
                    prof,
                    limits(),
                )
                .unwrap();
                let mut play = ctrl.prepare_play(SampleTime::ZERO).unwrap();
                play.prepare_continuation_witness(witness_limits()).unwrap();
                audio.enqueue(play).unwrap();
                let mut live = render_stereo_zero_alloc(&mut audio, 4096);
                collect(&mut ctrl, &mut audio);

                let next = build_voice_plus_insert_plan(kind, 0.8, true, prof);
                let next_stream =
                    AdmittedCompiledStream::admit(&next, &note_events(&next)).unwrap();
                let candidate = ctrl
                    .prepare_running_replacement(
                        next.into(),
                        next_stream,
                        RunningReplacementRequest {
                            profile: prof,
                            transfer: limits(),
                            song_end: None,
                            maximum_timeline_events: EventCount::limit(4_096).unwrap(),
                            mode: RunningEditMode::ContinueOrReset(witness_limits()),
                        },
                        |_| Some(audio.clock()),
                    )
                    .unwrap();
                assert_eq!(
                    candidate.kind(),
                    PlanReplacementKind::RunningCompatible,
                    "{name}: adding a downstream node must use structural RunningCompatible"
                );
                let mut active = audio.begin_running_replacement(candidate).unwrap();
                let mut swap_block = [0.0_f32; 128];
                let stats = allocation_counter::measure(|| {
                    audio
                        .render_running_replacement(
                            &mut active,
                            AudioBlockMut::new(&mut swap_block, 64, ChannelLayout::Stereo).unwrap(),
                        )
                        .unwrap();
                });
                assert_eq!(stats.count_total, 0);
                assert!(matches!(
                    active.outcome(),
                    Some(PlanReplacementOutcome::Installed(_))
                ));
                let receipt = ctrl.collect_replacement(active).unwrap();
                assert!(matches!(
                    receipt.outcome,
                    PlanReplacementOutcome::Installed(_)
                ));
                live.extend(swap_block.into_iter().map(f32::to_bits));
                live.extend(render_stereo_zero_alloc(&mut audio, 2048 - 64));
                assert!(
                    live[4096 * 2..4224 * 2]
                        .iter()
                        .any(|bits| bits & 0x7fff_ffff != 0),
                    "{name}: immediate post-swap structural tail must be non-silent"
                );
                assert_eq!(
                    live, reference,
                    "{name}: live downstream-addition structural continuation must match reference bit-exact"
                );
            }
        }
    }

    #[test]
    fn b2_runtime_parameter_overrides_survive_slot_relocation_for_stage_9_11_inserts() {
        let prof = profile(48_000.0);
        let cases = [
            (
                "SpectralBlur freeze",
                IrNodeKind::SpectralBlur {
                    settings: SpectralBlurSettings {
                        fft_size: FftSizeOption::Fft512,
                        mix: NormalizedValue::FULL,
                        freeze: false,
                        blur_time: NormalizedValue::new(0.8).unwrap(),
                        blur_freq: NormalizedValue::new(0.2).unwrap(),
                    },
                },
                parameters::SPECTRAL_BLUR_FREEZE,
                1.0_f32,
            ),
            (
                "GranularFx freeze",
                IrNodeKind::GranularFx {
                    settings: GranularFxSettings {
                        buffer: Seconds::new(0.5).unwrap(),
                        grain_size: Milliseconds::new(15.0).unwrap(),
                        density: NormalizedValue::new(0.7).unwrap(),
                        position: NormalizedValue::new(0.25).unwrap(),
                        pos_spread: NormalizedValue::ZERO,
                        pitch_spread: NormalizedValue::ZERO,
                        pan_spread: NormalizedValue::ZERO,
                        freeze: false,
                        mix: NormalizedValue::FULL,
                    },
                },
                parameters::GRANULAR_FX_FREEZE,
                1.0_f32,
            ),
            (
                "HardClipDistortion drive",
                IrNodeKind::HardClipDistortion {
                    drive: NormalizedValue::new(0.2).unwrap(),
                    tone: NormalizedValue::new(0.5).unwrap(),
                    mix: NormalizedValue::FULL,
                },
                parameters::DISTORTION_DRIVE,
                0.9_f32,
            ),
        ];

        for (label, kind, param, override_val) in cases {
            let old = build_voice_plus_insert_plan(kind, 0.8, false, prof);
            let old_param = old.resolve_parameter(INSERT, param).unwrap();
            let mut old_events = note_events(&old);
            old_events.push(PlanEvent::new(
                PlanPosition::new(512),
                CompiledPayload::SetParameter {
                    slot: old_param,
                    value: ParameterValue::new(override_val).unwrap(),
                },
            ));
            old_events.sort_by_key(|e| e.position());

            // Reference: uninterrupted run where freeze/drive activates at frame 512 and stays active.
            let (mut ref_ctrl, mut ref_audio) = SessionControl::prepare(
                old.clone().into(),
                AdmittedCompiledStream::admit(&old, &old_events).unwrap(),
                prof,
                limits(),
            )
            .unwrap();
            ref_audio
                .enqueue(ref_ctrl.prepare_play(SampleTime::ZERO).unwrap())
                .unwrap();
            let reference = render_stereo_zero_alloc(&mut ref_audio, 2560);
            collect(&mut ref_ctrl, &mut ref_audio);

            // Live structural continuation: freeze/drive activates at frame 512, then at frame 1280
            // an extra downstream Trim relocates BOTH schedule slots and parameter slots; the
            // active parameter slot value and frozen DSP buffer must survive bit-exact!
            let (mut ctrl, mut audio) = SessionControl::prepare(
                old.clone().into(),
                AdmittedCompiledStream::admit(&old, &old_events).unwrap(),
                prof,
                limits(),
            )
            .unwrap();
            let mut play = ctrl.prepare_play(SampleTime::ZERO).unwrap();
            play.prepare_continuation_witness(witness_limits()).unwrap();
            audio.enqueue(play).unwrap();
            let mut live = render_stereo_zero_alloc(&mut audio, 1280);
            collect(&mut ctrl, &mut audio);

            // Insert a neutral global Trim BEFORE `INSERT` (between the voice sum and `INSERT`)
            // so BOTH schedule slots and `INSERT`'s parameter row relocate to higher indices!
            let new_ir = GraphIr::builder()
                .declaring(PlanDeclarations {
                    voices_per_instrument: synth_engine_v2::quantities::VoiceCount::measured(2),
                    held_notes: HeldNoteCount::measured(2),
                    note_producers: vec![NoteProducerDeclaration {
                        compiled: true,
                        simultaneous_notes: HeldNoteCount::measured(2),
                        simultaneous_holds: EventCount::NONE,
                    }],
                    ..PlanDeclarations::default()
                })
                .node(
                    SRC,
                    IrNodeKind::Saw {
                        frequency: Hertz::new(220.0).unwrap(),
                        amplitude: Amplitude::new(0.7).unwrap(),
                    },
                    ExecutionScope::Voice,
                )
                .node(
                    ENV,
                    IrNodeKind::Envelope {
                        attack: Seconds::new(0.001).unwrap(),
                        decay: Seconds::new(0.01).unwrap(),
                        sustain: NormalizedValue::FULL,
                        release: Seconds::new(0.02).unwrap(),
                        velocity_sensitivity: NormalizedValue::ZERO,
                        shaping: Default::default(),
                    },
                    ExecutionScope::Voice,
                )
                .node(AMP, IrNodeKind::Amplifier, ExecutionScope::Voice)
                .node(
                    EXTRA_UP,
                    IrNodeKind::Trim {
                        level: Amplitude::UNITY,
                    },
                    ExecutionScope::Global,
                )
                .node(INSERT, kind, ExecutionScope::Global)
                .node(
                    TRIM,
                    IrNodeKind::Trim {
                        level: Amplitude::new(0.8).unwrap(),
                    },
                    ExecutionScope::Global,
                )
                .node(OUT, IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (SRC, PortId::FIRST),
                    (AMP, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (ENV, PortId::FIRST),
                    (AMP, synth_engine_v2::node::AMPLIFIER_CONTROL),
                    SignalDomain::Control,
                )
                .connect(
                    (AMP, PortId::FIRST),
                    (EXTRA_UP, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (EXTRA_UP, PortId::FIRST),
                    (INSERT, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (INSERT, PortId::FIRST),
                    (TRIM, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .connect(
                    (TRIM, PortId::FIRST),
                    (OUT, PortId::FIRST),
                    SignalDomain::Audio,
                )
                .tuning(
                    ExecutionScope::Voice,
                    PreparedTuning::equal_temperament().unwrap(),
                )
                .build()
                .unwrap();
            let new = compile(&new_ir, &RenderConfig::new(prof))
                .into_plan()
                .unwrap();
            let new_param = new.resolve_parameter(INSERT, param).unwrap();
            assert_ne!(
                old_param.index(),
                new_param.index(),
                "{label}: test must relocate the insert's parameter slot to a different index"
            );
            let mut new_events = note_events(&new);
            new_events.push(PlanEvent::new(
                PlanPosition::new(512),
                CompiledPayload::SetParameter {
                    slot: new_param,
                    value: ParameterValue::new(override_val).unwrap(),
                },
            ));
            new_events.sort_by_key(|e| e.position());
            let new_stream = AdmittedCompiledStream::admit(&new, &new_events).unwrap();
            let candidate = ctrl
                .prepare_running_replacement(
                    new.into(),
                    new_stream,
                    RunningReplacementRequest {
                        profile: prof,
                        transfer: limits(),
                        song_end: None,
                        maximum_timeline_events: EventCount::limit(4_096).unwrap(),
                        mode: RunningEditMode::ContinueOrReset(witness_limits()),
                    },
                    |_| Some(audio.clock()),
                )
                .unwrap();
            assert_eq!(
                candidate.kind(),
                PlanReplacementKind::RunningCompatible,
                "{label}: live structural swap must use RunningCompatible"
            );
            let mut active = audio.begin_running_replacement(candidate).unwrap();
            let mut swap_block = [0.0_f32; 128];
            let stats = allocation_counter::measure(|| {
                audio
                    .render_running_replacement(
                        &mut active,
                        AudioBlockMut::new(&mut swap_block, 64, ChannelLayout::Stereo).unwrap(),
                    )
                    .unwrap();
            });
            assert_eq!(stats.count_total, 0);
            assert!(matches!(
                active.outcome(),
                Some(PlanReplacementOutcome::Installed(_))
            ));
            let receipt = ctrl.collect_replacement(active).unwrap();
            assert!(matches!(
                receipt.outcome,
                PlanReplacementOutcome::Installed(_)
            ));
            live.extend(swap_block.into_iter().map(f32::to_bits));
            live.extend(render_stereo_zero_alloc(&mut audio, 1280 - 64));
            assert!(
                live[1280 * 2..].iter().any(|bits| bits & 0x7fff_ffff != 0),
                "{label}: post-swap output must be non-silent"
            );
            assert_eq!(
                live, reference,
                "{label}: runtime parameter state and DSP buffer must survive live swap bit-exact"
            );
            // Anti-vacuity control: without the SetParameter override, post-swap audio must differ.
            let (mut base_ctrl, mut base_audio) = SessionControl::prepare(
                old.clone().into(),
                AdmittedCompiledStream::admit(&old, &note_events(&old)).unwrap(),
                prof,
                limits(),
            )
            .unwrap();
            base_audio
                .enqueue(base_ctrl.prepare_play(SampleTime::ZERO).unwrap())
                .unwrap();
            let unoverridden = render_stereo_zero_alloc(&mut base_audio, 2560);
            collect(&mut base_ctrl, &mut base_audio);
            assert_ne!(
                &live[1280 * 2..],
                &unoverridden[1280 * 2..],
                "{label}: post-swap output must prove the runtime parameter override stayed active"
            );
        }
    }

    #[test]
    fn b2_geometry_and_sample_rate_changes_fail_closed_cleanly() {
        let prof48 = profile(48_000.0);
        let prof96 = profile(96_000.0);

        // 1. Sample rate change (48 kHz -> 96 kHz) refuses BOTH stopped compatible replacement
        //    and live running replacement with a Geometry error.
        let conv_a = IrNodeKind::Convolver {
            settings: ConvolverSettings {
                ir_type: ImpulseResponse::Room,
                mix: NormalizedValue::FULL,
                pre_delay: Milliseconds::new(2.0).unwrap(),
                decay: ConvolverDecay::new(0.2).unwrap(),
                brightness: NormalizedValue::new(0.7).unwrap(),
                dynamic: NormalizedValue::ZERO,
            },
        };
        let old48 = build_insert_plan(conv_a, false, INSERT, prof48);
        let (mut ctrl, mut audio) = SessionControl::prepare(
            old48.clone().into(),
            AdmittedCompiledStream::admit(&old48, &[]).unwrap(),
            prof48,
            limits(),
        )
        .unwrap();
        let new96 = build_insert_plan(conv_a, false, INSERT, prof96);
        let stream96 = AdmittedCompiledStream::admit(&new96, &[]).unwrap();
        let err = ctrl
            .prepare_compatible_replacement(new96.into(), stream96, prof96, limits())
            .expect_err("sample rate change must refuse stopped compatible replacement");
        assert!(
            matches!(
                err,
                PlanReplacementError::Geometry
                    | PlanReplacementError::Migration(
                        synth_engine_v2::render::GlobalMigrationError::Geometry
                    )
            ),
            "expected Geometry refusal on stopped sample rate change, got {err:?}"
        );
        // Clean session stays usable after refusal.
        render_stereo_zero_alloc(&mut audio, 64);

        // Live running replacement also rejects mismatched sample-rate geometry explicitly.
        let old48_live = build_voice_plus_insert_plan(conv_a, 0.8, false, prof48);
        let (mut live_ctrl, mut live_audio) = SessionControl::prepare(
            old48_live.clone().into(),
            AdmittedCompiledStream::admit(&old48_live, &note_events(&old48_live)).unwrap(),
            prof48,
            limits(),
        )
        .unwrap();
        let mut live_play = live_ctrl.prepare_play(SampleTime::ZERO).unwrap();
        live_play
            .prepare_continuation_witness(witness_limits())
            .unwrap();
        live_audio.enqueue(live_play).unwrap();
        render_stereo_zero_alloc(&mut live_audio, 256);
        collect(&mut live_ctrl, &mut live_audio);
        let new96_live = build_voice_plus_insert_plan(conv_a, 0.8, false, prof96);
        let new96_stream =
            AdmittedCompiledStream::admit(&new96_live, &note_events(&new96_live)).unwrap();
        let live_err = live_ctrl
            .prepare_running_replacement(
                new96_live.into(),
                new96_stream,
                RunningReplacementRequest {
                    profile: prof96,
                    transfer: limits(),
                    song_end: None,
                    maximum_timeline_events: EventCount::limit(4_096).unwrap(),
                    mode: RunningEditMode::ContinueOrReset(witness_limits()),
                },
                |_| Some(live_audio.clock()),
            )
            .expect_err("sample rate change must refuse live running replacement with Geometry");
        assert!(
            matches!(live_err, PlanReplacementError::Geometry),
            "expected Geometry refusal on live sample rate change, got {live_err:?}"
        );

        // 2. Buffer-geometry / layout / tuning changes on inserts leave the changed insert
        //    fresh (never migrating stale IR/FFT/delay/coefficient history) while still
        //    migrating unchanged sibling nodes, and force RunningReset during live swaps.
        let geometry_changes: Vec<(&str, IrNodeKind, IrNodeKind)> = vec![
            (
                "Convolver decay/layout change",
                conv_a,
                IrNodeKind::Convolver {
                    settings: ConvolverSettings {
                        ir_type: ImpulseResponse::Hall,
                        mix: NormalizedValue::FULL,
                        pre_delay: Milliseconds::new(10.0).unwrap(),
                        decay: ConvolverDecay::new(0.6).unwrap(),
                        brightness: NormalizedValue::new(0.7).unwrap(),
                        dynamic: NormalizedValue::FULL,
                    },
                },
            ),
            (
                "PhaseVocoder fft_size change",
                IrNodeKind::PhaseVocoder {
                    settings: PhaseVocoderSettings {
                        fft_size: FftSizeOption::Fft512,
                        mix: NormalizedValue::FULL,
                        freeze: false,
                        pitch_shift: Semitones::new(5.0).unwrap(),
                    },
                },
                IrNodeKind::PhaseVocoder {
                    settings: PhaseVocoderSettings {
                        fft_size: FftSizeOption::Fft1024,
                        mix: NormalizedValue::FULL,
                        freeze: false,
                        pitch_shift: Semitones::new(5.0).unwrap(),
                    },
                },
            ),
            (
                "Limiter lookahead change",
                IrNodeKind::Limiter {
                    settings: LimiterSettings {
                        ceiling: Decibels::new(-6.0).unwrap(),
                        look_ahead: Milliseconds::new(2.0).unwrap(),
                        release: Milliseconds::new(40.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
                IrNodeKind::Limiter {
                    settings: LimiterSettings {
                        ceiling: Decibels::new(-6.0).unwrap(),
                        look_ahead: Milliseconds::new(8.0).unwrap(),
                        release: Milliseconds::new(40.0).unwrap(),
                        mix: NormalizedValue::FULL,
                    },
                },
            ),
        ];

        for (label, before, after) in geometry_changes {
            // Stopped compatible replacement migrates ONLY the unchanged source (1 record),
            // leaving the changed-geometry insert fresh.
            let old = build_insert_plan(before, false, INSERT, prof48);
            let (mut ctrl, mut audio) = SessionControl::prepare(
                old.clone().into(),
                AdmittedCompiledStream::admit(&old, &[]).unwrap(),
                prof48,
                limits(),
            )
            .unwrap();
            render_stereo_zero_alloc(&mut audio, 64);
            let new = build_insert_plan(after, true, INSERT, prof48);
            let stream = AdmittedCompiledStream::admit(&new, &[]).unwrap();
            let packet = ctrl
                .prepare_compatible_replacement(new.into(), stream, prof48, limits())
                .unwrap();
            assert_eq!(
                packet.compatible_records(),
                RecordCount::measured(1),
                "{label}: changed-geometry insert must stay fresh while unchanged source migrates"
            );
            let returned = audio.install_replacement(packet).unwrap();
            let receipt = ctrl.collect_replacement(returned).unwrap();
            assert!(matches!(
                receipt.outcome,
                PlanReplacementOutcome::Installed(_)
            ));

            // Running replacement must fail closed to RunningReset (never RunningContinuation).
            let old_live = build_voice_plus_insert_plan(before, 0.8, false, prof48);
            let (mut lctrl, mut laudio) = SessionControl::prepare(
                old_live.clone().into(),
                AdmittedCompiledStream::admit(&old_live, &note_events(&old_live)).unwrap(),
                prof48,
                limits(),
            )
            .unwrap();
            let mut play = lctrl.prepare_play(SampleTime::ZERO).unwrap();
            play.prepare_continuation_witness(witness_limits()).unwrap();
            laudio.enqueue(play).unwrap();
            render_stereo_zero_alloc(&mut laudio, 256);
            collect(&mut lctrl, &mut laudio);
            let new_live = build_voice_plus_insert_plan(after, 0.8, false, prof48);
            let new_stream =
                AdmittedCompiledStream::admit(&new_live, &note_events(&new_live)).unwrap();
            let candidate = lctrl
                .prepare_running_replacement(
                    new_live.into(),
                    new_stream,
                    RunningReplacementRequest {
                        profile: prof48,
                        transfer: limits(),
                        song_end: None,
                        maximum_timeline_events: EventCount::limit(4_096).unwrap(),
                        mode: RunningEditMode::ContinueOrReset(witness_limits()),
                    },
                    |_| Some(laudio.clock()),
                )
                .unwrap();
            assert_eq!(
                candidate.kind(),
                PlanReplacementKind::RunningReset,
                "{label}: changed insert geometry during live swap must fail closed to RunningReset"
            );
            let receipt = lctrl.cancel_replacement(candidate).unwrap();
            assert!(matches!(receipt.outcome, PlanReplacementOutcome::Cancelled));
        }

        // 3. ModalResonator scope PreparedTuning change changes its PreparedNode (`root` /
        //    `custom_tuned`), so stopped compatible replacement leaves it fresh (zero stale
        //    biquad/SVF coefficients) while migrating the unchanged source.
        let modal = IrNodeKind::ModalResonator {
            settings: ModalResonatorSettings {
                base_note: MidiNote::new(60).unwrap(),
                spread: NormalizedValue::ZERO,
                modes: NodeVoiceCount::new(4),
                decay: NormalizedValue::new(0.95).unwrap(),
                brightness: NormalizedValue::new(0.5).unwrap(),
                mix: NormalizedValue::FULL,
            },
        };
        let old_modal = build_insert_plan(modal, false, INSERT, prof48);
        let mut custom_freqs = [Hertz::A4; 128];
        custom_freqs[60] = Hertz::new(500.0).unwrap();
        let custom_tuning = PreparedTuning::from_frequencies(custom_freqs).unwrap();
        let new_modal_ir = GraphIr::builder()
            .node(
                SRC,
                IrNodeKind::Saw {
                    frequency: Hertz::new(223.0).unwrap(),
                    amplitude: Amplitude::new(0.65).unwrap(),
                },
                ExecutionScope::Global,
            )
            .node(INSERT, modal, ExecutionScope::Global)
            .node(OUT, IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (SRC, PortId::FIRST),
                (INSERT, PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (INSERT, PortId::FIRST),
                (OUT, PortId::FIRST),
                SignalDomain::Audio,
            )
            .tuning(ExecutionScope::Global, custom_tuning)
            .build()
            .unwrap();
        let new_modal = compile(&new_modal_ir, &RenderConfig::new(prof48))
            .into_plan()
            .unwrap();
        let (mut mctrl, mut maudio) = SessionControl::prepare(
            old_modal.clone().into(),
            AdmittedCompiledStream::admit(&old_modal, &[]).unwrap(),
            prof48,
            limits(),
        )
        .unwrap();
        render_stereo_zero_alloc(&mut maudio, 64);
        let mpacket = mctrl
            .prepare_compatible_replacement(
                new_modal.clone().into(),
                AdmittedCompiledStream::admit(&new_modal, &[]).unwrap(),
                prof48,
                limits(),
            )
            .unwrap();
        assert_eq!(
            mpacket.compatible_records(),
            RecordCount::measured(1),
            "ModalResonator tuning change must not migrate stale coefficients"
        );
        let returned = maudio.install_replacement(mpacket).unwrap();
        let receipt = mctrl.collect_replacement(returned).unwrap();
        assert!(matches!(
            receipt.outcome,
            PlanReplacementOutcome::Installed(_)
        ));
    }
}

// ============================================================================
// Phase 4c (B4): Sampler native stereo outputs (`out_l`/`out_r`) & `loop_crossfade`
// ============================================================================
mod phase4c_sampler_capabilities {
    use super::*;
    use synth_engine_v2::{
        controller::BipolarValue,
        ir::{NoteProducerDeclaration, PlanDeclarations},
        node::{SAMPLER_OUT_L, SAMPLER_OUT_R},
        quantities::{Amplitude, EventCount, HeldNoteCount, Velocity, VoiceCount},
        render::AudioBlockMut,
        sample::{
            LoopRegion, PitchTracking, PlayDirection, PlayMode, PlaybackRegion, PreparedSample,
            SampleError, SampleFrame, SampleMap, SampleMapRef, SampleRef, SampleZone,
        },
        schedule::{AdmittedCompiledStream, CompiledEventScheduler, CompiledPayload, PlanEvent},
        stream::StreamControl,
        time::{SampleTime, StreamAnchor},
    };

    fn sampler_declarations() -> PlanDeclarations {
        PlanDeclarations {
            voices_per_instrument: VoiceCount::measured(2),
            held_notes: HeldNoteCount::measured(2),
            note_producers: vec![NoteProducerDeclaration {
                compiled: true,
                simultaneous_notes: HeldNoteCount::measured(2),
                simultaneous_holds: EventCount::NONE,
            }],
            ..PlanDeclarations::default()
        }
    }

    /// Renders a `NoteSampler` returning `(mono_out, left_out, right_out)` frames with zero allocs.
    fn render_note_sampler_stereo_and_mono(
        sample: PreparedSample,
        zone: SampleZone,
        play_mode: PlayMode,
        direction: PlayDirection,
        note: u8,
        frames: usize,
    ) -> (Vec<f32>, Vec<f32>, Vec<f32>) {
        let rate = sample.rate();
        let profile = HostProfile::harness(rate, FrameCount::new(64), ChannelLayout::Stereo)
            .expect("host profile");

        // 1. Stereo auxiliary graph: `SAMPLER_OUT_L` hard-left + `SAMPLER_OUT_R` hard-right -> Output.
        let stereo_ir = GraphIr::builder()
            .declaring(sampler_declarations())
            .sample(sample.clone())
            .sample_map(SampleMap::new(vec![zone]))
            .node(
                NodeId::new(1),
                IrNodeKind::NoteSampler {
                    map: SampleMapRef::new(0),
                    level: Amplitude::UNITY,
                    velocity_sensitivity: NormalizedValue::ZERO,
                    start_offset: NormalizedValue::ZERO,
                    play_mode,
                    direction,
                    pitch_tracking: PitchTracking::Follow,
                    fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                },
                ExecutionScope::Voice,
            )
            .node(
                NodeId::new(2),
                IrNodeKind::Balance {
                    level: Amplitude::new(std::f32::consts::FRAC_1_SQRT_2).unwrap(),
                    pan: BipolarValue::new(-1.0).unwrap(),
                    muted: false,
                },
                ExecutionScope::Global,
            )
            .node(
                NodeId::new(3),
                IrNodeKind::Balance {
                    level: Amplitude::new(std::f32::consts::FRAC_1_SQRT_2).unwrap(),
                    pan: BipolarValue::new(1.0).unwrap(),
                    muted: false,
                },
                ExecutionScope::Global,
            )
            .node(NodeId::new(4), IrNodeKind::Mix, ExecutionScope::Global)
            .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (NodeId::new(1), SAMPLER_OUT_L),
                (NodeId::new(2), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (NodeId::new(1), SAMPLER_OUT_R),
                (NodeId::new(3), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (NodeId::new(2), PortId::FIRST),
                (NodeId::new(4), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (NodeId::new(3), PortId::FIRST),
                (NodeId::new(4), PortId::FIRST),
                SignalDomain::Audio,
            )
            .connect(
                (NodeId::new(4), PortId::FIRST),
                (NodeId::new(5), PortId::FIRST),
                SignalDomain::Audio,
            )
            .tuning(
                ExecutionScope::Voice,
                PreparedTuning::equal_temperament().unwrap(),
            )
            .build()
            .expect("stereo sampler ir");

        // 2. Mono primary port graph: `PortId::FIRST` -> Output.
        let mono_ir = GraphIr::builder()
            .declaring(sampler_declarations())
            .sample(sample)
            .sample_map(SampleMap::new(vec![zone]))
            .node(
                NodeId::new(1),
                IrNodeKind::NoteSampler {
                    map: SampleMapRef::new(0),
                    level: Amplitude::UNITY,
                    velocity_sensitivity: NormalizedValue::ZERO,
                    start_offset: NormalizedValue::ZERO,
                    play_mode,
                    direction,
                    pitch_tracking: PitchTracking::Follow,
                    fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                },
                ExecutionScope::Voice,
            )
            .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
            .connect(
                (NodeId::new(1), PortId::FIRST),
                (NodeId::new(5), PortId::FIRST),
                SignalDomain::Audio,
            )
            .tuning(
                ExecutionScope::Voice,
                PreparedTuning::equal_temperament().unwrap(),
            )
            .build()
            .expect("mono sampler ir");

        let render_plan = |ir: &GraphIr| -> Vec<[f32; 2]> {
            let plan = compile(ir, &RenderConfig::new(profile))
                .into_plan()
                .expect("compile sampler plan");
            let slot = plan.resolve_note(NodeId::new(1)).unwrap();
            let ev = [PlanEvent::new(
                PlanPosition::ZERO,
                CompiledPayload::NoteOn {
                    slot,
                    key: MidiNote::new(note).unwrap(),
                    velocity: Velocity::FULL,
                },
            )];
            let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
            let (mut control, mut renderer) = StreamControl::open(
                plan,
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
            let mut arbiter =
                synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
            let mut interleaved = vec![0.0_f32; frames * 2];
            let mut offset = 0;
            while offset < frames {
                let n = 64.min(frames - offset);
                let block = AudioBlockMut::new(
                    &mut interleaved[offset * 2..(offset + n) * 2],
                    n,
                    ChannelLayout::Stereo,
                )
                .unwrap();
                let stats = allocation_counter::measure(|| {
                    scheduler
                        .render(&mut renderer, &mut arbiter, block)
                        .unwrap();
                });
                assert_eq!(
                    stats.count_total, 0,
                    "sampler render must perform zero heap allocations"
                );
                offset += n;
            }
            // Drop the initial 64-frame renderer carry so index 0 aligns with PlanPosition::ZERO.
            interleaved.as_chunks::<2>().0[64..].to_vec()
        };

        let stereo = render_plan(&stereo_ir);
        let mono = render_plan(&mono_ir);
        let left: Vec<f32> = stereo.iter().map(|f| f[0]).collect();
        let right: Vec<f32> = stereo.iter().map(|f| f[1]).collect();
        let mono_out: Vec<f32> = mono.iter().map(|f| f[0]).collect();
        (mono_out, left, right)
    }

    #[test]
    fn b4_sampler_stereo_outputs_preserve_lr_separation_and_mono_sum() {
        let rate = SampleRate::DVD_QUALITY;
        let len = 256_usize;
        let mut stereo_pcm = Vec::with_capacity(len * 2);
        let mut expected_l = Vec::with_capacity(len);
        let mut expected_r = Vec::with_capacity(len);
        for i in 0..len {
            let l = 0.2 + 0.6 * (i as f32 / len as f32);
            let r = -0.15 - 0.5 * ((i as f32 * 0.1).sin());
            stereo_pcm.push(l);
            stereo_pcm.push(r);
            expected_l.push(l);
            expected_r.push(r);
        }
        let sample = PreparedSample::prepare(stereo_pcm, ChannelLayout::Stereo, rate).unwrap();
        let region = PlaybackRegion::new(SampleFrame::FIRST, SampleFrame::new(len as u32)).unwrap();
        let zone = SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), region);

        let (mono, left, right) = render_note_sampler_stereo_and_mono(
            sample,
            zone,
            PlayMode::OneShot,
            PlayDirection::Forward,
            60,
            len + 128,
        );

        for i in 0..len {
            assert!(
                (left[i] - expected_l[i]).abs() < 1e-6,
                "frame {i}: out_l must equal pure left channel (got {}, expected {})",
                left[i],
                expected_l[i]
            );
            assert!(
                (right[i] - expected_r[i]).abs() < 1e-6,
                "frame {i}: out_r must equal pure right channel (got {}, expected {})",
                right[i],
                expected_r[i]
            );
            let expected_mono = (expected_l[i] + expected_r[i]) * 0.5;
            assert!(
                (mono[i] - expected_mono).abs() < 1e-6,
                "frame {i}: primary mono out must preserve (L+R)*0.5 (got {}, expected {})",
                mono[i],
                expected_mono
            );
        }
        // Tail after OneShot ends must be silent on all three outputs.
        for i in len..len + 32 {
            assert_eq!(mono[i], 0.0);
            assert_eq!(left[i], 0.0);
            assert_eq!(right[i], 0.0);
        }

        // Mono PreparedSample must emit identical signal on out, out_l, and out_r.
        let mono_pcm: Vec<f32> = (0..len).map(|i| 0.4 * ((i as f32 * 0.07).cos())).collect();
        let mono_sample =
            PreparedSample::prepare(mono_pcm.clone(), ChannelLayout::Mono, rate).unwrap();
        let (m_out, m_l, m_r) = render_note_sampler_stereo_and_mono(
            mono_sample,
            zone,
            PlayMode::OneShot,
            PlayDirection::Forward,
            60,
            len + 128,
        );
        assert_eq!(m_l[..len], m_r[..len]);
        for i in 0..len {
            assert!((m_l[i] - m_out[i]).abs() < 1e-6);
            assert!((m_out[i] - mono_pcm[i]).abs() < 1e-6);
        }
    }

    #[test]
    fn b4_sampler_loop_crossfade_eliminates_seam_discontinuity_zero_alloc() {
        let rate = SampleRate::DVD_QUALITY;
        let len = 512_usize;
        let region = PlaybackRegion::new(SampleFrame::FIRST, SampleFrame::new(len as u32)).unwrap();

        // 1. Validation: crossfade > loop_frames / 2 must be rejected by name.
        let base_loop =
            LoopRegion::new(SampleFrame::FIRST, SampleFrame::new(len as u32), region).unwrap();
        assert_eq!(
            base_loop.with_crossfade(SampleFrame::new((len / 2 + 1) as u32)),
            Err(SampleError::CrossfadeTooLong {
                crossfade: SampleFrame::new((len / 2 + 1) as u32),
                loop_frames: SampleFrame::new(len as u32),
            })
        );
        assert!(
            base_loop
                .with_crossfade(SampleFrame::new((len / 2) as u32))
                .is_ok()
        );
        assert_eq!(
            base_loop.with_crossfade(SampleFrame::FIRST).unwrap(),
            base_loop,
            "zero crossfade must match default LoopRegion::new"
        );

        // 2. Worst-case step-discontinuity stereo ramp:
        //    Left ramps -0.8 -> +0.8 (seam step = 1.60), Right ramps +0.8 -> -0.8 (seam step = 1.60).
        let mut ramp_pcm = Vec::with_capacity(len * 2);
        for i in 0..len {
            let t = i as f32 / (len - 1) as f32;
            let l = -0.8 + 1.6 * t;
            let r = 0.8 - 1.6 * t;
            ramp_pcm.push(l);
            ramp_pcm.push(r);
        }
        let sample = PreparedSample::prepare(ramp_pcm, ChannelLayout::Stereo, rate).unwrap();
        let max_step = |sig: &[f32]| -> f32 {
            sig.windows(2)
                .map(|w| (w[1] - w[0]).abs())
                .fold(0.0_f32, f32::max)
        };

        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            for note in [60_u8, 67_u8] {
                // Control: crossfade == 0 exposes the massive ~1.60 seam click.
                let raw_zone =
                    SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), region)
                        .looping(base_loop);
                let (_, raw_l, raw_r) = render_note_sampler_stereo_and_mono(
                    sample.clone(),
                    raw_zone,
                    PlayMode::Loop,
                    direction,
                    note,
                    2048 + 64,
                );
                assert!(
                    max_step(&raw_l[1..]) > 1.4 && max_step(&raw_r[1..]) > 1.4,
                    "{direction:?} note={note}: zero-crossfade control must expose the >1.4 loop seam step"
                );

                // Crossfaded: 64-frame raised-cosine crossfade eliminates the seam click cleanly.
                let cf_loop = base_loop.with_crossfade(SampleFrame::new(64)).unwrap();
                let cf_zone =
                    SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), region)
                        .looping(cf_loop);
                let (cf_m, cf_l, cf_r) = render_note_sampler_stereo_and_mono(
                    sample.clone(),
                    cf_zone,
                    PlayMode::Loop,
                    direction,
                    note,
                    2048 + 64,
                );
                let step_l = max_step(&cf_l[1..]);
                let step_r = max_step(&cf_r[1..]);
                assert!(
                    step_l < 0.15 && step_r < 0.15,
                    "{direction:?} note={note}: 64-frame loop_crossfade must eliminate seam click (got max step L={step_l:.4}, R={step_r:.4})"
                );
                // Mono sum remains consistent with (L+R)*0.5 (here L == -R so mono ≈ 0.0).
                assert!(
                    cf_m.iter().all(|v| v.abs() < 1e-5),
                    "{direction:?} note={note}: anti-phase L/R crossfade must keep mono sum exact"
                );
            }
        }

        // 3. Unity-DC preservation: constant stereo (+0.75, -0.5) must stay completely flat
        //    (zero +3 dB equal-power bump) across repeated loop crossfade cycles.
        let mut dc_pcm = Vec::with_capacity(len * 2);
        for _ in 0..len {
            dc_pcm.push(0.75);
            dc_pcm.push(-0.5);
        }
        let dc_sample = PreparedSample::prepare(dc_pcm, ChannelLayout::Stereo, rate).unwrap();
        let cf_loop = base_loop.with_crossfade(SampleFrame::new(64)).unwrap();
        let dc_zone =
            SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), region).looping(cf_loop);
        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            let (dc_m, dc_l, dc_r) = render_note_sampler_stereo_and_mono(
                dc_sample.clone(),
                dc_zone,
                PlayMode::Loop,
                direction,
                67, // non-integer pitch ratio
                2048 + 64,
            );
            for i in 0..2048 {
                assert!(
                    (dc_l[i] - 0.75).abs() < 1e-5,
                    "{direction:?} frame {i}: L DC must stay flat 0.75 (got {})",
                    dc_l[i]
                );
                assert!(
                    (dc_r[i] + 0.5).abs() < 1e-5,
                    "{direction:?} frame {i}: R DC must stay flat -0.5 (got {})",
                    dc_r[i]
                );
                assert!(
                    (dc_m[i] - 0.125).abs() < 1e-5,
                    "{direction:?} frame {i}: mono DC must stay flat 0.125 (got {})",
                    dc_m[i]
                );
            }
        }

        // 4. Sub-crop loop isolation: loud PCM outside `[loop_start, loop_end)` must NEVER leak
        //    into crossfade interpolation at fractional playback rates (both Forward and Reverse).
        let crop_len = 640_usize;
        let loop_s = 64_usize;
        let loop_e = 576_usize;
        let mut isolated_pcm = vec![0.0_f32; crop_len * 2];
        for i in 0..loop_s {
            isolated_pcm[i * 2] = 10.0;
            isolated_pcm[i * 2 + 1] = -10.0;
        }
        for i in loop_e..crop_len {
            isolated_pcm[i * 2] = 10.0;
            isolated_pcm[i * 2 + 1] = -10.0;
        }
        let iso_sample =
            PreparedSample::prepare(isolated_pcm, ChannelLayout::Stereo, rate).unwrap();
        let iso_region =
            PlaybackRegion::new(SampleFrame::FIRST, SampleFrame::new(crop_len as u32)).unwrap();
        let iso_loop = LoopRegion::new(
            SampleFrame::new(loop_s as u32),
            SampleFrame::new(loop_e as u32),
            iso_region,
        )
        .unwrap()
        .with_crossfade(SampleFrame::new(64))
        .unwrap();
        let iso_zone = SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), iso_region)
            .looping(iso_loop);
        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            let (iso_m, iso_l, iso_r) = render_note_sampler_stereo_and_mono(
                iso_sample.clone(),
                iso_zone,
                PlayMode::Loop,
                direction,
                67, // fractional ~1.498x speed so index == loop_end - 1 has non-zero frac
                2048 + 64,
            );
            // After the 64-frame intro (<= 50 rendered frames at 1.498x), every sample inside the
            // silent loop must remain strictly 0.0 across multiple crossfaded wraps.
            for i in 128..2048 {
                assert_eq!(
                    iso_l[i], 0.0,
                    "{direction:?} frame {i}: forward/reverse crossfade leaked outside loop_end on L"
                );
                assert_eq!(
                    iso_r[i], 0.0,
                    "{direction:?} frame {i}: forward/reverse crossfade leaked outside loop_end on R"
                );
                assert_eq!(
                    iso_m[i], 0.0,
                    "{direction:?} frame {i}: forward/reverse crossfade leaked outside loop_end on mono"
                );
            }
        }

        // 5. Signed-pitch reversal and zero-pitch pause inside the active crossfade window must
        //    preserve the blended phase without clicks in both Forward and Reverse modes.
        let profile = HostProfile::harness(rate, FrameCount::new(64), ChannelLayout::Stereo)
            .expect("host profile");
        let root_hz = PreparedTuning::equal_temperament()
            .unwrap()
            .frequency_of(MidiNote::new(60).unwrap())
            .as_f32();
        let cf_loop = base_loop.with_crossfade(SampleFrame::new(64)).unwrap();
        let ramp_zone =
            SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), region).looping(cf_loop);
        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            let ir = GraphIr::builder()
                .declaring(sampler_declarations())
                .sample(sample.clone())
                .sample_map(SampleMap::new(vec![ramp_zone]))
                .node(
                    NodeId::new(1),
                    IrNodeKind::NoteSampler {
                        map: SampleMapRef::new(0),
                        level: Amplitude::UNITY,
                        velocity_sensitivity: NormalizedValue::ZERO,
                        start_offset: NormalizedValue::ZERO,
                        play_mode: PlayMode::Loop,
                        direction,
                        pitch_tracking: PitchTracking::Follow,
                        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                    },
                    ExecutionScope::Voice,
                )
                .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (NodeId::new(1), SAMPLER_OUT_L),
                    (NodeId::new(5), PortId::FIRST),
                    SignalDomain::Audio,
                )
                .tuning(
                    ExecutionScope::Voice,
                    PreparedTuning::equal_temperament().unwrap(),
                )
                .build()
                .unwrap();
            let plan = compile(&ir, &RenderConfig::new(profile))
                .into_plan()
                .unwrap();
            let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
            let pitch_slot = plan
                .resolve_parameter(
                    NodeId::new(1),
                    synth_engine_v2::ir::parameters::SAMPLER_PITCH,
                )
                .unwrap();
            // Frame 480 lands directly in the middle of the 64-frame crossfade window
            // (Forward: 448..512, Reverse: 0..64 reached after 448 steps from frame 511).
            let ev = [
                PlanEvent::new(
                    PlanPosition::ZERO,
                    CompiledPayload::NoteOn {
                        slot: note_slot,
                        key: MidiNote::new(60).unwrap(),
                        velocity: Velocity::FULL,
                    },
                ),
                // Pause mid-crossfade for 16 frames: must hold the exact blended value.
                PlanEvent::new(
                    PlanPosition::new(480),
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::ZERO,
                    },
                ),
                // Reverse mid-crossfade across the entire effective loop and wrap back!
                PlanEvent::new(
                    PlanPosition::new(496),
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::new(-root_hz).unwrap(),
                    },
                ),
                // Pause again while reversing inside the crossfade window: must hold cleanly.
                PlanEvent::new(
                    PlanPosition::new(960),
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::ZERO,
                    },
                ),
            ];
            let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
            let (mut control, mut renderer) = StreamControl::open(
                plan,
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
            let mut arbiter =
                synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
            let total = 1152_usize;
            let mut interleaved = vec![0.0_f32; (total + 64) * 2];
            for chunk in interleaved.chunks_mut(128) {
                let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                scheduler
                    .render(&mut renderer, &mut arbiter, block)
                    .unwrap();
            }
            let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                .iter()
                .map(|f| f[0])
                .collect();
            // Pause at 480..496 must hold exact constant blended value (zero jump at 480).
            let held_a = sig[480];
            for i in 480..496 {
                assert_eq!(
                    sig[i], held_a,
                    "{direction:?}: zero-pitch pause inside crossfade must hold exact blended value at frame {i}"
                );
            }
            // Pause at 960..1024 after negative-pitch reversal must also hold constant cleanly.
            let held_b = sig[960];
            for i in 960..1024 {
                assert_eq!(
                    sig[i], held_b,
                    "{direction:?}: zero-pitch pause after reversal must hold exact value at frame {i}"
                );
            }
            // Across the entire trajectory (including mid-fade pause, reversal, and reverse wrap),
            // there must be ZERO seam click (max single-sample step < 0.15 vs raw 1.60).
            let step = max_step(&sig[1..]);
            assert!(
                step < 0.15,
                "{direction:?}: signed-pitch reversal and pause mid-crossfade must stay click-free (max step={step:.4})"
            );
        }

        // 6. ADR-0026 offset-beyond-loop preservation when `crossfade == 0`:
        //    Crop [0, 100), loop [20, 60), forward offset 0.8 reads frame 80 then wraps to 41;
        //    reverse offset 0.1 reads frame 10 then wraps to 49.
        let linear_pcm: Vec<f32> = (0..100).map(|i| i as f32 / 100.0).collect();
        let linear_sample = PreparedSample::prepare(linear_pcm, ChannelLayout::Mono, rate).unwrap();
        let linear_region = PlaybackRegion::new(SampleFrame::FIRST, SampleFrame::new(100)).unwrap();
        let linear_loop =
            LoopRegion::new(SampleFrame::new(20), SampleFrame::new(60), linear_region).unwrap();
        let linear_zone =
            SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), linear_region)
                .looping(linear_loop);
        for (direction, offset, expected_0, expected_1) in [
            (PlayDirection::Forward, 0.8_f32, 0.80_f32, 0.41_f32),
            (PlayDirection::Reverse, 0.1_f32, 0.10_f32, 0.49_f32),
        ] {
            let ir = GraphIr::builder()
                .declaring(sampler_declarations())
                .sample(linear_sample.clone())
                .sample_map(SampleMap::new(vec![linear_zone]))
                .node(
                    NodeId::new(1),
                    IrNodeKind::NoteSampler {
                        map: SampleMapRef::new(0),
                        level: Amplitude::UNITY,
                        velocity_sensitivity: NormalizedValue::ZERO,
                        start_offset: NormalizedValue::new(offset).unwrap(),
                        play_mode: PlayMode::Loop,
                        direction,
                        pitch_tracking: PitchTracking::Follow,
                        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                    },
                    ExecutionScope::Voice,
                )
                .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (NodeId::new(1), PortId::FIRST),
                    (NodeId::new(5), PortId::FIRST),
                    SignalDomain::Audio,
                )
                .tuning(
                    ExecutionScope::Voice,
                    PreparedTuning::equal_temperament().unwrap(),
                )
                .build()
                .unwrap();
            let plan = compile(&ir, &RenderConfig::new(profile))
                .into_plan()
                .unwrap();
            let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
            let ev = [PlanEvent::new(
                PlanPosition::ZERO,
                CompiledPayload::NoteOn {
                    slot: note_slot,
                    key: MidiNote::new(60).unwrap(),
                    velocity: Velocity::FULL,
                },
            )];
            let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
            let (mut control, mut renderer) = StreamControl::open(
                plan,
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
            let mut arbiter =
                synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
            let mut interleaved = vec![0.0_f32; 128 * 2];
            for chunk in interleaved.chunks_mut(128) {
                let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                scheduler
                    .render(&mut renderer, &mut arbiter, block)
                    .unwrap();
            }
            let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                .iter()
                .map(|f| f[0])
                .collect();
            assert!(
                (sig[0] - expected_0).abs() < 1e-6 && (sig[1] - expected_1).abs() < 1e-6,
                "{direction:?} offset={offset}: expected ({expected_0}, {expected_1}), got ({}, {})",
                sig[0],
                sig[1]
            );
        }

        // 7. Signed-pitch reversal inside the initial excluded head/tail (`[0, 64)` in Forward,
        //    `[448, 512)` in Reverse) must crossfade smoothly into the effective loop ring.
        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            let ir = GraphIr::builder()
                .declaring(sampler_declarations())
                .sample(sample.clone())
                .sample_map(SampleMap::new(vec![ramp_zone]))
                .node(
                    NodeId::new(1),
                    IrNodeKind::NoteSampler {
                        map: SampleMapRef::new(0),
                        level: Amplitude::UNITY,
                        velocity_sensitivity: NormalizedValue::ZERO,
                        start_offset: NormalizedValue::ZERO,
                        play_mode: PlayMode::Loop,
                        direction,
                        pitch_tracking: PitchTracking::Follow,
                        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                    },
                    ExecutionScope::Voice,
                )
                .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (NodeId::new(1), SAMPLER_OUT_L),
                    (NodeId::new(5), PortId::FIRST),
                    SignalDomain::Audio,
                )
                .tuning(
                    ExecutionScope::Voice,
                    PreparedTuning::equal_temperament().unwrap(),
                )
                .build()
                .unwrap();
            let plan = compile(&ir, &RenderConfig::new(profile))
                .into_plan()
                .unwrap();
            let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
            let pitch_slot = plan
                .resolve_parameter(
                    NodeId::new(1),
                    synth_engine_v2::ir::parameters::SAMPLER_PITCH,
                )
                .unwrap();
            // Frame 32 sits right in the middle of the excluded head (Forward: pos=32) or
            // excluded tail (Reverse: pos=479). Reverse, pause mid-fade at 48, then continue
            // across the loop wrap and around the entire effective loop!
            let ev = [
                PlanEvent::new(
                    PlanPosition::ZERO,
                    CompiledPayload::NoteOn {
                        slot: note_slot,
                        key: MidiNote::new(60).unwrap(),
                        velocity: Velocity::FULL,
                    },
                ),
                PlanEvent::new(
                    PlanPosition::new(32),
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::new(-root_hz).unwrap(),
                    },
                ),
                PlanEvent::new(
                    PlanPosition::new(48),
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::ZERO,
                    },
                ),
                PlanEvent::new(
                    PlanPosition::new(64),
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::new(-root_hz).unwrap(),
                    },
                ),
            ];
            let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
            let (mut control, mut renderer) = StreamControl::open(
                plan,
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
            let mut arbiter =
                synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
            let total = 768_usize;
            let mut interleaved = vec![0.0_f32; (total + 64) * 2];
            for chunk in interleaved.chunks_mut(128) {
                let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                scheduler
                    .render(&mut renderer, &mut arbiter, block)
                    .unwrap();
            }
            let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                .iter()
                .map(|f| f[0])
                .collect();
            let held = sig[48];
            for i in 48..64 {
                assert_eq!(
                    sig[i], held,
                    "{direction:?}: pause during intro-reversal fade must hold exact value at frame {i}"
                );
            }
            let step = max_step(&sig[1..]);
            assert!(
                step < 0.20,
                "{direction:?}: reversing inside excluded head/tail must wrap smoothly without clicks (max step={step:.4})"
            );
        }

        // 8. Negative pitch already active at trigger (frame 0 at `loop_start` in Forward, or
        //    `loop_end - 1` in Reverse) enters the C1 crossfade ring cleanly without a seam click.
        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            let ir = GraphIr::builder()
                .declaring(sampler_declarations())
                .sample(sample.clone())
                .sample_map(SampleMap::new(vec![ramp_zone]))
                .node(
                    NodeId::new(1),
                    IrNodeKind::NoteSampler {
                        map: SampleMapRef::new(0),
                        level: Amplitude::UNITY,
                        velocity_sensitivity: NormalizedValue::ZERO,
                        start_offset: NormalizedValue::ZERO,
                        play_mode: PlayMode::Loop,
                        direction,
                        pitch_tracking: PitchTracking::Follow,
                        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                    },
                    ExecutionScope::Voice,
                )
                .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (NodeId::new(1), SAMPLER_OUT_L),
                    (NodeId::new(5), PortId::FIRST),
                    SignalDomain::Audio,
                )
                .tuning(
                    ExecutionScope::Voice,
                    PreparedTuning::equal_temperament().unwrap(),
                )
                .build()
                .unwrap();
            let plan = compile(&ir, &RenderConfig::new(profile))
                .into_plan()
                .unwrap();
            let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
            let pitch_slot = plan
                .resolve_parameter(
                    NodeId::new(1),
                    synth_engine_v2::ir::parameters::SAMPLER_PITCH,
                )
                .unwrap();
            let ev = [
                PlanEvent::new(
                    PlanPosition::ZERO,
                    CompiledPayload::NoteOn {
                        slot: note_slot,
                        key: MidiNote::new(60).unwrap(),
                        velocity: Velocity::FULL,
                    },
                ),
                PlanEvent::new(
                    PlanPosition::ZERO,
                    CompiledPayload::SetParameter {
                        slot: pitch_slot,
                        value: synth_engine_v2::quantities::ParameterValue::new(-root_hz).unwrap(),
                    },
                ),
            ];
            let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
            let (mut control, mut renderer) = StreamControl::open(
                plan,
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
            let mut arbiter =
                synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
            let total = 768_usize;
            let mut interleaved = vec![0.0_f32; (total + 64) * 2];
            for chunk in interleaved.chunks_mut(128) {
                let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                scheduler
                    .render(&mut renderer, &mut arbiter, block)
                    .unwrap();
            }
            let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                .iter()
                .map(|f| f[0])
                .collect();
            let step = max_step(&sig[1..]);
            assert!(
                step < 0.15,
                "{direction:?}: negative pitch at trigger must stay click-free (max step={step:.4})"
            );
        }

        // 8b. Fractional intro reversal (0.25x speed reversing after 1 frame at pos=0.25) AND
        //     initial pause at boundary followed by reversal must both stay completely click-free!
        for direction in [PlayDirection::Forward, PlayDirection::Reverse] {
            for (case_name, pitch_0, pitch_1) in [
                ("0.25x fractional reversal", root_hz * 0.25, -root_hz * 0.25),
                ("pause-at-start then reverse", 0.0_f32, -root_hz),
            ] {
                let ir = GraphIr::builder()
                    .declaring(sampler_declarations())
                    .sample(sample.clone())
                    .sample_map(SampleMap::new(vec![ramp_zone]))
                    .node(
                        NodeId::new(1),
                        IrNodeKind::NoteSampler {
                            map: SampleMapRef::new(0),
                            level: Amplitude::UNITY,
                            velocity_sensitivity: NormalizedValue::ZERO,
                            start_offset: NormalizedValue::ZERO,
                            play_mode: PlayMode::Loop,
                            direction,
                            pitch_tracking: PitchTracking::Follow,
                            fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                        },
                        ExecutionScope::Voice,
                    )
                    .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                    .connect(
                        (NodeId::new(1), SAMPLER_OUT_L),
                        (NodeId::new(5), PortId::FIRST),
                        SignalDomain::Audio,
                    )
                    .tuning(
                        ExecutionScope::Voice,
                        PreparedTuning::equal_temperament().unwrap(),
                    )
                    .build()
                    .unwrap();
                let plan = compile(&ir, &RenderConfig::new(profile))
                    .into_plan()
                    .unwrap();
                let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
                let pitch_slot = plan
                    .resolve_parameter(
                        NodeId::new(1),
                        synth_engine_v2::ir::parameters::SAMPLER_PITCH,
                    )
                    .unwrap();
                let ev = [
                    PlanEvent::new(
                        PlanPosition::ZERO,
                        CompiledPayload::NoteOn {
                            slot: note_slot,
                            key: MidiNote::new(60).unwrap(),
                            velocity: Velocity::FULL,
                        },
                    ),
                    PlanEvent::new(
                        PlanPosition::ZERO,
                        CompiledPayload::SetParameter {
                            slot: pitch_slot,
                            value: synth_engine_v2::quantities::ParameterValue::new(pitch_0)
                                .unwrap(),
                        },
                    ),
                    PlanEvent::new(
                        PlanPosition::new(1),
                        CompiledPayload::SetParameter {
                            slot: pitch_slot,
                            value: synth_engine_v2::quantities::ParameterValue::new(pitch_1)
                                .unwrap(),
                        },
                    ),
                    // Mid-seam pause must hold exact value with zero step.
                    PlanEvent::new(
                        PlanPosition::new(32),
                        CompiledPayload::SetParameter {
                            slot: pitch_slot,
                            value: synth_engine_v2::quantities::ParameterValue::ZERO,
                        },
                    ),
                    PlanEvent::new(
                        PlanPosition::new(48),
                        CompiledPayload::SetParameter {
                            slot: pitch_slot,
                            value: synth_engine_v2::quantities::ParameterValue::new(pitch_1)
                                .unwrap(),
                        },
                    ),
                ];
                let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
                let (mut control, mut renderer) = StreamControl::open(
                    plan,
                    StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
                )
                .unwrap();
                let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
                let mut arbiter =
                    synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
                let total = 768_usize;
                let mut interleaved = vec![0.0_f32; (total + 64) * 2];
                for chunk in interleaved.chunks_mut(128) {
                    let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                    scheduler
                        .render(&mut renderer, &mut arbiter, block)
                        .unwrap();
                }
                let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                    .iter()
                    .map(|f| f[0])
                    .collect();
                let held = sig[32];
                for i in 32..48 {
                    assert_eq!(
                        sig[i], held,
                        "{direction:?} ({case_name}): pause during seam fade must hold exact value at frame {i}"
                    );
                }
                let step = max_step(&sig[1..]);
                assert!(
                    step < 0.15,
                    "{direction:?} ({case_name}): fractional/paused reversal near loop wall must stay click-free (max step={step:.4})"
                );
            }
        }

        // 9. Reverse intro starting at a fractional position in the last loop frame (`575.5`
        //    inside `[64, 576)` of `0..640` with loud `±10.0` PCM at frame 576) must stay strictly
        //    silent (`0.0`) from frame 0 without reading frame 576.
        {
            let frac_offset = 575.5_f32 / crop_len as f32;
            let ir = GraphIr::builder()
                .declaring(sampler_declarations())
                .sample(iso_sample.clone())
                .sample_map(SampleMap::new(vec![iso_zone]))
                .node(
                    NodeId::new(1),
                    IrNodeKind::NoteSampler {
                        map: SampleMapRef::new(0),
                        level: Amplitude::UNITY,
                        velocity_sensitivity: NormalizedValue::ZERO,
                        start_offset: NormalizedValue::new(frac_offset).unwrap(),
                        play_mode: PlayMode::Loop,
                        direction: PlayDirection::Reverse,
                        pitch_tracking: PitchTracking::Follow,
                        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                    },
                    ExecutionScope::Voice,
                )
                .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                .connect(
                    (NodeId::new(1), SAMPLER_OUT_L),
                    (NodeId::new(5), PortId::FIRST),
                    SignalDomain::Audio,
                )
                .tuning(
                    ExecutionScope::Voice,
                    PreparedTuning::equal_temperament().unwrap(),
                )
                .build()
                .unwrap();
            let plan = compile(&ir, &RenderConfig::new(profile))
                .into_plan()
                .unwrap();
            let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
            let ev = [PlanEvent::new(
                PlanPosition::ZERO,
                CompiledPayload::NoteOn {
                    slot: note_slot,
                    key: MidiNote::new(60).unwrap(),
                    velocity: Velocity::FULL,
                },
            )];
            let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
            let (mut control, mut renderer) = StreamControl::open(
                plan,
                StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
            )
            .unwrap();
            let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
            let mut arbiter =
                synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
            let mut interleaved = vec![0.0_f32; 256 * 2];
            for chunk in interleaved.chunks_mut(128) {
                let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                scheduler
                    .render(&mut renderer, &mut arbiter, block)
                    .unwrap();
            }
            let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                .iter()
                .map(|f| f[0])
                .collect();
            for (i, &v) in sig.iter().enumerate() {
                assert_eq!(
                    v, 0.0,
                    "reverse intro at fractional last loop frame 575.5 leaked outside loop at frame {i}"
                );
            }
        }

        // 10. Signed-pitch entry into the fade window from outside the loop bounds must stay
        //     click-free for both directions: Forward entering `[loop_end - cf, loop_end)` from
        //     `>= loop_end` under negative pitch, and Reverse entering `[loop_start, loop_start + cf)`
        //     from `< loop_start` under negative pitch.
        {
            let ramp_len = 640_usize;
            let mut ramp_frames = Vec::with_capacity(ramp_len);
            for i in 0..ramp_len {
                ramp_frames.push(-0.8 + 1.6 * (i as f32 / (ramp_len - 1) as f32));
            }
            let ramp_sample =
                PreparedSample::prepare(ramp_frames, ChannelLayout::Mono, rate).unwrap();
            let ramp_region =
                PlaybackRegion::new(SampleFrame::FIRST, SampleFrame::new(ramp_len as u32)).unwrap();
            let ramp_loop =
                LoopRegion::new(SampleFrame::new(64), SampleFrame::new(576), ramp_region)
                    .unwrap()
                    .with_crossfade(SampleFrame::new(64))
                    .unwrap();
            let ramp_zone =
                SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), ramp_region)
                    .looping(ramp_loop);
            for (direction, start_frame, pitch_val, label) in [
                (
                    PlayDirection::Forward,
                    600.0_f32,
                    -1.0_f32,
                    "forward-outside-tail-neg1",
                ),
                (
                    PlayDirection::Forward,
                    580.0_f32,
                    -0.25_f32,
                    "forward-outside-tail-neg025",
                ),
                (
                    PlayDirection::Reverse,
                    40.0_f32,
                    -1.0_f32,
                    "reverse-outside-head-neg1",
                ),
                (
                    PlayDirection::Reverse,
                    60.0_f32,
                    -0.25_f32,
                    "reverse-outside-head-neg025",
                ),
            ] {
                let ir = GraphIr::builder()
                    .declaring(sampler_declarations())
                    .sample(ramp_sample.clone())
                    .sample_map(SampleMap::new(vec![ramp_zone]))
                    .node(
                        NodeId::new(1),
                        IrNodeKind::NoteSampler {
                            map: SampleMapRef::new(0),
                            level: Amplitude::UNITY,
                            velocity_sensitivity: NormalizedValue::ZERO,
                            start_offset: NormalizedValue::new(start_frame / ramp_len as f32)
                                .unwrap(),
                            play_mode: PlayMode::Loop,
                            direction,
                            pitch_tracking: PitchTracking::Follow,
                            fine_tune: synth_engine_v2::quantities::Cents::ZERO,
                        },
                        ExecutionScope::Voice,
                    )
                    .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
                    .connect(
                        (NodeId::new(1), SAMPLER_OUT_L),
                        (NodeId::new(5), PortId::FIRST),
                        SignalDomain::Audio,
                    )
                    .tuning(
                        ExecutionScope::Voice,
                        PreparedTuning::equal_temperament().unwrap(),
                    )
                    .build()
                    .unwrap();
                let plan = compile(&ir, &RenderConfig::new(profile))
                    .into_plan()
                    .unwrap();
                let note_slot = plan.resolve_note(NodeId::new(1)).unwrap();
                let pitch_slot = plan
                    .resolve_parameter(
                        NodeId::new(1),
                        synth_engine_v2::ir::parameters::SAMPLER_PITCH,
                    )
                    .unwrap();
                let ev = [
                    PlanEvent::new(
                        PlanPosition::ZERO,
                        CompiledPayload::NoteOn {
                            slot: note_slot,
                            key: MidiNote::new(60).unwrap(),
                            velocity: Velocity::FULL,
                        },
                    ),
                    PlanEvent::new(
                        PlanPosition::ZERO,
                        CompiledPayload::SetParameter {
                            slot: pitch_slot,
                            value: synth_engine_v2::quantities::ParameterValue::new(
                                pitch_val * root_hz,
                            )
                            .unwrap(),
                        },
                    ),
                ];
                let stream = AdmittedCompiledStream::admit(&plan, &ev).unwrap();
                let (mut control, mut renderer) = StreamControl::open(
                    plan,
                    StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
                )
                .unwrap();
                let mut scheduler = CompiledEventScheduler::prepare(&mut control, &stream).unwrap();
                let mut arbiter =
                    synth_engine_v2::publish::PublicationArbiter::prepare(&profile).unwrap();
                let total = 2304_usize;
                let mut interleaved = vec![0.0_f32; (total + 64) * 2];
                for chunk in interleaved.chunks_mut(128) {
                    let block = AudioBlockMut::new(chunk, 64, ChannelLayout::Stereo).unwrap();
                    scheduler
                        .render(&mut renderer, &mut arbiter, block)
                        .unwrap();
                }
                let sig: Vec<f32> = interleaved.as_chunks::<2>().0[64..]
                    .iter()
                    .map(|f| f[0])
                    .collect();
                // Non-vacuity: confirm playback actually started outside the loop and crossed
                // through the fade window to reach the opposite end of the ramp inside the loop.
                match direction {
                    PlayDirection::Forward => {
                        assert!(
                            sig[0] > 0.6 && sig.iter().any(|&v| v < -0.4),
                            "{label}: must start in positive post-loop tail (sig[0]={:.4}) and cross into negative loop body",
                            sig[0]
                        );
                    }
                    PlayDirection::Reverse => {
                        assert!(
                            sig[0] < -0.6 && sig.iter().any(|&v| v > 0.4),
                            "{label}: must start in negative pre-loop head (sig[0]={:.4}) and cross into positive loop body",
                            sig[0]
                        );
                    }
                    PlayDirection::PingPong => unreachable!(),
                }
                let step = max_step(&sig[1..]);
                assert!(
                    step < 0.08,
                    "{label}: signed-pitch entry into fade window must stay click-free (max step={step:.4})"
                );
            }
        }

        // 11. Admission refuses a `LoopRegion` constructed against a wider region when attached
        //     to a narrower `SampleZone` crop (preventing out-of-crop partner reads).
        let narrower_crop =
            PlaybackRegion::new(SampleFrame::new(128), SampleFrame::new(512)).unwrap();
        let mismatched_zone =
            SampleZone::new(SampleRef::new(0), MidiNote::new(60).unwrap(), narrower_crop)
                .looping(cf_loop); // `cf_loop` is `0..512`, outside `128..512`
        let mismatched_err = GraphIr::builder()
            .sample(sample)
            .sample_map(SampleMap::new(vec![mismatched_zone]))
            .node(NodeId::new(5), IrNodeKind::Output, ExecutionScope::Global)
            .build()
            .expect_err("LoopRegion outside its zone's actual PlaybackRegion must be rejected");
        assert!(
            matches!(
                mismatched_err,
                synth_engine_v2::ir::IrError::LoopOutsideRegion {
                    zone: 0,
                    start,
                    end,
                    region_start,
                    region_end,
                    ..
                } if start == SampleFrame::FIRST
                    && end == SampleFrame::new(512)
                    && region_start == SampleFrame::new(128)
                    && region_end == SampleFrame::new(512)
            ),
            "expected IrError::LoopOutsideRegion, got {mismatched_err:?}"
        );
    }
}
