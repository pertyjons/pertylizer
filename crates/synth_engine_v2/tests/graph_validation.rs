//! P02-T002: one refusal case per validation rule, each asserting the fields its own
//! failure class requires.
//!
//! The Phase 2 exit gate asks for "a useful path-local diagnostic for an invalid cable
//! and for a missing output path". Useful is the load-bearing word: a cable error has
//! to name the edge, both endpoints, and both mismatched values, while a fan-in
//! violation names the competing edges and a cycle names the edge that closes it.
//! Those are different fields, so a single shape imposed on all of them would leave
//! some cases naming things a reader cannot act on.

mod common;

use common::{OUTPUT, SOURCE, profile};
use synth_engine_v2::compile::{RenderConfig, compile};
use synth_engine_v2::diagnostics::{CompileError, CompileWarning};
use synth_engine_v2::ir::{
    ChannelTag, EdgeId, ExecutionScope, GraphIr, IrNodeKind, NodeId, PortId, SignalDomain,
};
use synth_engine_v2::offline::render_offline;
use synth_engine_v2::quantities::{
    Amplitude, ChannelLayout, CutoffFrequency, GainFactor, NormalizedLevel, Resonance, Seconds,
};
use synth_engine_v2::time::{FrameCount, PlanPosition};
use synth_engine_v2::validate::PortDirection;

const GAIN: NodeId = NodeId::new(3);
const SECOND_GAIN: NodeId = NodeId::new(4);

fn level(value: f32) -> Amplitude {
    Amplitude::new(value).expect("a finite test amplitude")
}

fn factor(value: f32) -> GainFactor {
    GainFactor::new(value).expect("a finite test gain factor")
}

fn constant(value: f32) -> IrNodeKind {
    IrNodeKind::Constant {
        level: level(value),
    }
}

/// Compile against a mono harness profile, expecting a refusal.
fn refuse(ir: &GraphIr) -> CompileError {
    compile(ir, &RenderConfig::new(profile(256, ChannelLayout::Mono)))
        .into_plan()
        .expect_err("the plan must be refused")
}

#[test]
fn a_port_the_node_does_not_declare_is_refused_and_named() {
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (OUTPUT, PortId::new(7)),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::UnknownPort {
            edge,
            node,
            port,
            needed,
        } => {
            assert_eq!(edge, EdgeId::FIRST);
            assert_eq!(node, OUTPUT);
            assert_eq!(port, PortId::new(7));
            assert_eq!(needed, PortDirection::Input);
        }
        other => panic!("expected an unknown-port refusal, got {other:?}"),
    }
}

#[test]
fn a_cable_into_an_output_port_is_a_direction_mistake_and_says_so() {
    // The port exists; the cable is backwards. Saying "node 2 has no port 0" here would
    // send a reader looking for a missing port that is right there.
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(SECOND_GAIN, constant(0.25), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (SECOND_GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::PortDirection {
            edge,
            node,
            port,
            needed,
            other_node,
            other_port,
        } => {
            assert_eq!(edge, EdgeId::FIRST);
            assert_eq!(node, SECOND_GAIN);
            assert_eq!(port, PortId::FIRST);
            assert_eq!(needed, PortDirection::Input);
            assert_eq!(other_node, SOURCE, "a diagnostic names the whole cable");
            assert_eq!(other_port, PortId::FIRST);
        }
        other => panic!("expected a direction refusal, got {other:?}"),
    }
}

#[test]
fn an_edge_that_declares_another_domain_is_refused_naming_all_three() {
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Control,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::DomainMismatch {
            edge,
            source_node,
            source_domain,
            target_node,
            target_domain,
            declared,
            ..
        } => {
            assert_eq!(edge, EdgeId::FIRST);
            assert_eq!(source_node, SOURCE);
            assert_eq!(target_node, OUTPUT);
            assert_eq!(source_domain, SignalDomain::Audio);
            assert_eq!(target_domain, SignalDomain::Audio);
            assert_eq!(
                declared,
                SignalDomain::Control,
                "the refusal must say what the edge claimed, not only what the ports are"
            );
        }
        other => panic!("expected a domain refusal, got {other:?}"),
    }
}

#[test]
fn several_edges_into_one_input_are_refused_and_the_competing_ones_are_named() {
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(SECOND_GAIN, constant(0.25), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (SECOND_GAIN, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::UnsupportedFanIn {
            node,
            port,
            edges,
            first,
            second,
        } => {
            assert_eq!(node, OUTPUT);
            assert_eq!(port, PortId::FIRST);
            assert_eq!(edges, 2);
            assert_eq!(first, EdgeId::FIRST);
            assert_eq!(
                second,
                EdgeId::new(1),
                "a count alone does not say which cables to look at"
            );
        }
        other => panic!("expected a fan-in refusal, got {other:?}"),
    }
}

#[test]
fn one_over_subscribed_input_produces_one_diagnostic() {
    // Three edges into one port is one mistake, not three.
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(SECOND_GAIN, constant(0.25), ExecutionScope::Global)
        .node(GAIN, constant(0.125), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (SECOND_GAIN, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (GAIN, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::UnsupportedFanIn { edges, .. } => assert_eq!(edges, 3),
        other => panic!("expected a fan-in refusal, got {other:?}"),
    }
}

#[test]
fn a_cycle_is_refused_and_the_closing_edge_is_named() {
    // Two gains feeding each other. ADR-0033 owns the delay-boundary rule that would
    // let a cycle be scheduled; it is `Proposed`, so every cycle is refused and the
    // diagnostic promises nothing about breaking it.
    let ir = GraphIr::builder()
        .node(
            GAIN,
            IrNodeKind::Gain {
                factor: factor(0.5),
            },
            ExecutionScope::Global,
        )
        .node(
            SECOND_GAIN,
            IrNodeKind::Gain {
                factor: factor(0.5),
            },
            ExecutionScope::Global,
        )
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (GAIN, PortId::FIRST),
            (SECOND_GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (SECOND_GAIN, PortId::FIRST),
            (GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::Cycle { edge, node, nodes } => {
            assert_eq!(
                edge,
                EdgeId::new(1),
                "the closing edge is the one to remove"
            );
            assert_eq!(node, GAIN);
            assert!(
                nodes.get() >= 2,
                "a two-node cycle walks at least two nodes"
            );
        }
        other => panic!("expected a cycle refusal, got {other:?}"),
    }
}

#[test]
fn a_node_feeding_itself_is_a_cycle_too() {
    let ir = GraphIr::builder()
        .node(
            GAIN,
            IrNodeKind::Gain {
                factor: factor(0.5),
            },
            ExecutionScope::Global,
        )
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (GAIN, PortId::FIRST),
            (GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::Cycle { node, .. } => assert_eq!(node, GAIN),
        other => panic!("expected a cycle refusal, got {other:?}"),
    }
}

#[test]
fn sources_with_no_output_node_are_refused_and_counted() {
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(SECOND_GAIN, constant(0.25), ExecutionScope::Global)
        .build()
        .expect("readable plan");

    match refuse(&ir) {
        CompileError::MissingOutput { sources } => assert_eq!(sources.get(), 2),
        other => panic!("expected a missing-output refusal, got {other:?}"),
    }
}

#[test]
fn an_output_nothing_reaches_warns_rather_than_refusing() {
    // Refusing would mean the engine rejects a plan the moment a cable is unplugged,
    // which is a legitimate intermediate state. Saying nothing would leave a silent
    // render unexplained. So: a warning, and the plan still compiles.
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .build()
        .expect("readable plan");

    let outcome = compile(&ir, &RenderConfig::new(profile(256, ChannelLayout::Mono)));
    assert!(
        outcome.plan().is_ok(),
        "an unreached output is a warning, not a refusal"
    );
    let warning = outcome
        .warnings()
        .iter()
        .copied()
        .find(|warning| matches!(warning, CompileWarning::OutputNotReached { .. }))
        .expect("an unreached output must be reported");
    match warning {
        CompileWarning::OutputNotReached { output } => assert_eq!(output, OUTPUT),
        other => panic!("expected the unreached-output warning, got {other:?}"),
    }
    assert!(warning.to_string().contains("renders silence"));
}

#[test]
fn the_empty_plan_stays_legal_and_says_nothing() {
    // The Phase 1 exit gate requires an empty plan to render, so "sources without an
    // output" must not catch a plan that has neither.
    let outcome = compile(
        &GraphIr::empty(),
        &RenderConfig::new(profile(256, ChannelLayout::Mono)),
    );
    assert!(outcome.plan().is_ok());
    assert!(
        outcome.warnings().is_empty(),
        "an empty plan is not an unfinished one"
    );
}

#[test]
fn a_mono_source_into_a_stereo_output_is_converted_rather_than_refused() {
    // ADR-0002 clause 6: mono into stereo is the one implicit conversion this phase
    // inserts, and both channels must carry it.
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.25), ExecutionScope::Global)
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    let plan = compile(&ir, &RenderConfig::new(profile(256, ChannelLayout::Stereo)))
        .into_plan()
        .expect("a mono source into a stereo stream is legal");
    let rendered = render_offline(plan, FrameCount::new(64), PlanPosition::ZERO, &[])
        .expect("the plan renders");

    assert_eq!(rendered.len(), 128, "64 stereo frames are 128 samples");
    for frame in rendered.as_chunks::<2>().0 {
        assert!((frame[0] - 0.25).abs() < f32::EPSILON);
        assert!(
            (frame[1] - frame[0]).abs() < f32::EPSILON,
            "the duplication must reach both channels"
        );
    }
}

/// Every node kind there is, and its pattern, from **one** definition.
///
/// A premise stated over "the catalog" is worth nothing if the catalog is a hand-written
/// list: an earlier form of this held six of the nine kinds and would have kept passing
/// while `Filter`, `Envelope` or `Amplifier` declared whatever they liked. Pairing the
/// value with its pattern here is what closes that. Adding a variant makes `is_covered`'s
/// match non-exhaustive, and the only way to make it compile again is another
/// `value => pattern` pair — which *is* the catalog entry, so the routine fix cannot
/// restore compilation while leaving the new kind untested.
macro_rules! catalog {
    ($($value:expr => $pattern:pat),+ $(,)?) => {
        /// Every `IrNodeKind`, with a representative value for each.
        fn catalog() -> Vec<IrNodeKind> {
            vec![$($value),+]
        }

        /// Exhaustive by construction: one arm per pair above.
        #[expect(dead_code, reason = "its exhaustiveness is the check, not its callers")]
        fn is_covered(kind: IrNodeKind) -> bool {
            match kind {
                $($pattern => true),+
            }
        }
    };
}

fn script_kind(domain: synth_engine_v2::script::ScriptDomain) -> IrNodeKind {
    use synth_engine_v2::script::{ProjectSeed, ScriptIdentity, ScriptStateId};
    let mut identity =
        ScriptIdentity::new(NodeId::new(999), ScriptStateId::new(1), ProjectSeed::new(1));
    let program = if domain == synth_engine_v2::script::ScriptDomain::Note {
        identity.compile_note("out.pitch = note_pitch", common::rate(48_000.0), &[])
    } else if matches!(domain, synth_engine_v2::script::ScriptDomain::Audio(_)) {
        identity.compile_audio("out = 0", common::rate(48_000.0), ChannelLayout::Mono, &[])
    } else {
        identity.compile_control("out = 0", common::rate(48_000.0), &[])
    }
    .expect("program");
    GraphIr::builder()
        .script(program, ExecutionScope::Global)
        .build()
        .expect("IR")
        .nodes()[0]
        .kind()
}

catalog! {
    script_kind(synth_engine_v2::script::ScriptDomain::Note) => IrNodeKind::NoteScript { .. },
    script_kind(synth_engine_v2::script::ScriptDomain::Control) => IrNodeKind::Script { .. },
    script_kind(synth_engine_v2::script::ScriptDomain::Audio(ChannelLayout::Mono)) => IrNodeKind::AudioScript { .. },
    IrNodeKind::Controller { kind: synth_engine_v2::controller::ControllerKind::ModWheel } => IrNodeKind::Controller { .. },
    IrNodeKind::NoteSource { kind: synth_engine_v2::controller::NoteSource::Pressure } => IrNodeKind::NoteSource { .. },
    IrNodeKind::Silence => IrNodeKind::Silence,
    constant(0.5) => IrNodeKind::Constant { .. },
    IrNodeKind::Sine {
        frequency: synth_engine_v2::quantities::Frequency::new(440.0).expect("finite"),
        amplitude: level(0.5),
    } => IrNodeKind::Sine { .. },
    IrNodeKind::Saw {
        frequency: synth_engine_v2::quantities::Frequency::new(440.0).expect("finite"),
        amplitude: level(0.5),
    } => IrNodeKind::Saw { .. },
    IrNodeKind::Impulse { position: PlanPosition::ZERO } => IrNodeKind::Impulse { .. },
    IrNodeKind::Gain { factor: factor(0.5) } => IrNodeKind::Gain { .. },
    IrNodeKind::VelocityScaler {
        sensitivity: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::VelocityScaler { .. },
    IrNodeKind::Channel {
        fader: level(1.0),
        pan: synth_engine_v2::controller::BipolarLevel::ZERO,
        muted: false,
    } => IrNodeKind::Channel { .. },
    IrNodeKind::Mix => IrNodeKind::Mix,
    IrNodeKind::Balance {
        level: level(1.0),
        pan: synth_engine_v2::controller::BipolarLevel::ZERO,
        muted: false,
    } => IrNodeKind::Balance { .. },
    IrNodeKind::Trim { level: level(1.0) } => IrNodeKind::Trim { .. },
    IrNodeKind::Send { level: level(1.0), muted: false } => IrNodeKind::Send { .. },
    IrNodeKind::PostFaderSend {
        fader: level(1.0),
        pan: synth_engine_v2::controller::BipolarLevel::ZERO,
        muted: false,
        level: level(1.0),
    } => IrNodeKind::PostFaderSend { .. },
    IrNodeKind::SoftClip => IrNodeKind::SoftClip,
    IrNodeKind::Waveshaper {settings:synth_engine_v2::inserts::WaveshaperSettings {curve:synth_core::WaveshaperCurve::SineFold, drive:synth_engine_v2::quantities::NormalizedLevel::new(0.65).unwrap(), bias:synth_engine_v2::controller::BipolarLevel::new(-0.1).unwrap(), symmetry:synth_engine_v2::controller::BipolarLevel::new(0.3).unwrap(), mix:synth_engine_v2::quantities::NormalizedLevel::new(0.7).unwrap()}} => IrNodeKind::Waveshaper { .. },
    IrNodeKind::Phaser {settings:synth_engine_v2::inserts::PhaserSettings {rate:synth_core::Hertz::new(0.45), depth:synth_engine_v2::quantities::NormalizedLevel::new(0.8).unwrap(), feedback:synth_engine_v2::controller::BipolarLevel::new(-0.4).unwrap(), center_freq:synth_core::Hertz::new(1234.5), mix:synth_engine_v2::quantities::NormalizedLevel::new(0.65).unwrap()}} => IrNodeKind::Phaser { .. },
    IrNodeKind::Univibe {settings:synth_engine_v2::inserts::UnivibeSettings {rate:synth_core::Hertz::new(1.2), depth:synth_engine_v2::quantities::NormalizedLevel::new(0.85).unwrap(), feedback:synth_engine_v2::quantities::NormalizedLevel::new(0.6).unwrap(), mix:synth_engine_v2::quantities::NormalizedLevel::new(0.75).unwrap()}} => IrNodeKind::Univibe { .. },
    IrNodeKind::Flanger {settings:synth_engine_v2::inserts::FlangerSettings {rate:synth_core::Hertz::new(1.1), depth:synth_engine_v2::quantities::NormalizedLevel::new(0.8).unwrap(), feedback:synth_engine_v2::controller::BipolarLevel::new(-0.55).unwrap(), delay:synth_core::Milliseconds::new(2.3), mix:synth_engine_v2::quantities::NormalizedLevel::new(0.7).unwrap()}} => IrNodeKind::Flanger { .. },
    IrNodeKind::EnsembleChorus {settings:synth_engine_v2::inserts::EnsembleChorusSettings {rate:synth_core::Hertz::new(0.65), depth:synth_core::Milliseconds::new(1.7), base_delay:synth_core::Milliseconds::new(15.0), mix:synth_engine_v2::quantities::NormalizedLevel::new(0.7).unwrap(), tone:synth_engine_v2::quantities::NormalizedLevel::new(0.67).unwrap(), noise:synth_engine_v2::quantities::NormalizedLevel::new(0.2).unwrap(), stereo_width:synth_engine_v2::quantities::NormalizedLevel::new(0.75).unwrap(), voices:synth_core::VoiceCount::DUAL}} => IrNodeKind::EnsembleChorus { .. },
    IrNodeKind::TransientShaper {
        settings: synth_engine_v2::inserts::TransientShaperSettings {
            attack: synth_core::Decibels::new(0.0),
            sustain: synth_core::Decibels::new(0.0),
            sensitivity: synth_core::NormalizedValue::new(1.0),
            window: synth_core::Milliseconds::new(10.0),
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::TransientShaper { .. },
    IrNodeKind::CrossoverSplitter {
        settings: synth_engine_v2::inserts::CrossoverSplitterSettings {
            frequency: synth_core::Hertz::new(1000.0),
            low_gain: synth_core::NormalizedValue::new(1.0),
            high_gain: synth_core::NormalizedValue::new(1.0),
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::CrossoverSplitter { .. },
    IrNodeKind::FrequencyShifter {
        settings: synth_engine_v2::inserts::FrequencyShifterSettings {
            shift: synth_core::Hertz::new(0.0),
            mix: synth_core::NormalizedValue::new(1.0),
            mode: synth_core::NormalizedValue::new(0.0),
        },
    } => IrNodeKind::FrequencyShifter { .. },
    IrNodeKind::ModalResonator {
        settings: synth_engine_v2::inserts::ModalResonatorSettings {
            base_note: synth_core::MidiNote::new(60),
            spread: synth_core::NormalizedValue::new(0.3),
            modes: synth_core::VoiceCount::new(8),
            decay: synth_core::NormalizedValue::new(0.6),
            brightness: synth_core::NormalizedValue::new(0.5),
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::ModalResonator { .. },
    IrNodeKind::BbdDelay {
        settings: synth_engine_v2::inserts::BbdDelaySettings {
            time: synth_core::Seconds::new(0.3),
            feedback: synth_core::NormalizedValue::new(0.5),
            tone: synth_core::NormalizedValue::new(0.5),
            wow_flutter: synth_core::NormalizedValue::new(0.3),
            clock_noise: synth_core::NormalizedValue::new(0.2),
            mix: synth_core::NormalizedValue::new(0.5),
        },
    } => IrNodeKind::BbdDelay { .. },
    IrNodeKind::ReverseGateReverb {
        settings: synth_engine_v2::inserts::ReverseGateReverbSettings {
            window: synth_core::Milliseconds::new(600.0),
            mode: synth_core::ReverseGateMode::Reverse,
            trigger: synth_core::ReverseGateTrigger::Periodic,
            threshold: synth_core::Decibels::new(-24.0),
            gate_time: synth_core::Milliseconds::new(120.0),
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::ReverseGateReverb { .. },
    IrNodeKind::GranularFx {
        settings: synth_engine_v2::inserts::GranularFxSettings {
            buffer: synth_core::Seconds::new(2.0),
            grain_size: synth_core::Milliseconds::new(40.0),
            density: synth_core::NormalizedValue::new(0.6),
            position: synth_core::NormalizedValue::new(0.5),
            pos_spread: synth_core::NormalizedValue::new(0.3),
            pitch_spread: synth_core::NormalizedValue::new(0.2),
            pan_spread: synth_core::NormalizedValue::new(0.5),
            freeze: false,
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::GranularFx { .. },
    IrNodeKind::ShimmerReverb {
        settings: synth_engine_v2::inserts::ShimmerReverbSettings {
            room_size: synth_core::NormalizedValue::new(0.6),
            decay: synth_core::NormalizedValue::new(0.7),
            damping: synth_core::NormalizedValue::new(0.4),
            pre_delay: synth_core::Seconds::new(0.0),
            pitch: synth_core::Semitones::new(12.0),
            shimmer: synth_core::NormalizedValue::new(0.35),
            mix: synth_core::NormalizedValue::new(0.4),
        },
    } => IrNodeKind::ShimmerReverb { .. },
    IrNodeKind::Convolver{settings:synth_engine_v2::inserts::ConvolverSettings{ir_type:synth_core::ImpulseResponse::Plate,mix:synth_core::NormalizedValue::new(0.3),pre_delay:synth_core::Milliseconds::new(0.0),decay:synth_core::DecayTrim::new(1.0),brightness:synth_core::NormalizedValue::new(0.8),dynamic:synth_core::NormalizedValue::new(0.0)}} => IrNodeKind::Convolver{..},
    IrNodeKind::PhaseVocoder{settings:synth_engine_v2::inserts::PhaseVocoderSettings{fft_size:synth_core::FftSizeOption::Fft1024,mix:synth_core::NormalizedValue::MAX,freeze:false,pitch_shift:synth_core::Semitones::new(0.0)}} => IrNodeKind::PhaseVocoder{..},
    IrNodeKind::SpectralBlur{settings:synth_engine_v2::inserts::SpectralBlurSettings{fft_size:synth_core::FftSizeOption::Fft1024,mix:synth_core::NormalizedValue::MAX,freeze:false,blur_time:synth_core::NormalizedValue::new(0.7),blur_freq:synth_core::NormalizedValue::new(0.3)}} => IrNodeKind::SpectralBlur{..},
    IrNodeKind::Vocoder {
        settings: synth_engine_v2::inserts::VocoderSettings {
            order: synth_core::NormalizedValue::new(0.5),
            window_size: synth_core::Milliseconds::new(20.0),
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::Vocoder { .. },
    IrNodeKind::BodyResonance {
        settings: synth_engine_v2::voice::BodyResonanceSettings {
            freq: synth_core::Hertz::new(200.0),
            resonance: synth_core::NormalizedValue::new(0.5),
            size: synth_core::NormalizedValue::new(0.5),
            bright: synth_core::NormalizedValue::new(0.5),
            mix: synth_core::NormalizedValue::new(0.3),
        },
    } => IrNodeKind::BodyResonance { .. },
    IrNodeKind::VectorMixer{x:synth_core::BipolarValue::CENTER,y:synth_core::BipolarValue::CENTER} => IrNodeKind::VectorMixer { .. },
    IrNodeKind::LadderFilter {
        settings: synth_engine_v2::voice::LadderFilterSettings {
            cutoff: synth_core::Hertz::new(1000.0),
            resonance: synth_core::NormalizedValue::new(0.0),
            drive: synth_core::Gain::new(1.0),
        },
    } => IrNodeKind::LadderFilter { .. },
    IrNodeKind::FormantFilter {
        settings: synth_engine_v2::voice::FormantFilterSettings {
            vowel: synth_core::NormalizedValue::new(0.0),
            cutoff: synth_core::Hertz::new(1000.0),
            resonance: synth_core::NormalizedValue::new(0.5),
            mix: synth_core::NormalizedValue::new(1.0),
        },
    } => IrNodeKind::FormantFilter { .. },
    IrNodeKind::DriftGenerator {
        settings: synth_engine_v2::voice::DriftGeneratorSettings {
            seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(1),
            rate: synth_core::Hertz::new(0.2),
            depth: synth_core::NormalizedValue::new(0.5),
            smoothness: synth_core::NormalizedValue::new(0.7),
        },
    } => IrNodeKind::DriftGenerator { .. },
    IrNodeKind::SubOscillator {
        settings: synth_engine_v2::voice::SubOscillatorSettings {
            waveform: synth_core::SubOscWaveform::Square,
            octave: synth_core::SubOscOctave::MinusOne,
            level: synth_core::Gain::new(0.5),
            glide_time: synth_core::Seconds::new(0.0),
        },
    } => IrNodeKind::SubOscillator { .. },
    IrNodeKind::AdditiveOsc {
        settings: synth_engine_v2::voice::AdditiveOscSettings {
            tilt: synth_core::NormalizedValue::new(0.5),
            odd_even: synth_core::NormalizedValue::new(0.5),
            brightness: synth_core::NormalizedValue::new(0.7),
            stretch: synth_core::NormalizedValue::new(0.0),
            randomize: synth_core::NormalizedValue::new(0.1),
            level: synth_core::NormalizedValue::new(1.0),
            glide_time: synth_core::Seconds::new(0.0),
        },
    } => IrNodeKind::AdditiveOsc { .. },
    IrNodeKind::AmFormant {
        settings: synth_engine_v2::voice::AmFormantSettings {
            vowel: synth_core::NormalizedValue::new(0.0),
            carrier_ratio: synth_core::NormalizedValue::new(0.5),
            depth: synth_core::NormalizedValue::new(0.8),
            level: synth_core::NormalizedValue::new(0.8),
        },
    } => IrNodeKind::AmFormant { .. },
    IrNodeKind::RingMod {
        settings: synth_engine_v2::voice::RingModSettings {
            carrier_freq: synth_core::Hertz::new(440.0),
            carrier_wave: synth_core::Waveform::Sine,
            mix: synth_core::NormalizedValue::new(0.5),
            freq_ratio: synth_core::NormalizedValue::new(0.5),
            key_track: synth_core::NormalizedValue::new(0.0),
        },
    } => IrNodeKind::RingMod { .. },
    IrNodeKind::MechanicalNoise {
        settings: synth_engine_v2::voice::MechanicalNoiseSettings {
            seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(1),
            noise_type: synth_core::MechanicalNoiseType::KeyDown,
            duration: synth_core::Milliseconds::new(10.0),
            cutoff: synth_core::Hertz::new(3000.0),
            vel_sens: synth_core::NormalizedValue::new(0.5),
            level: synth_core::Gain::new(0.1),
        },
    } => IrNodeKind::MechanicalNoise { .. },
    IrNodeKind::KineticModulator{settings:synth_engine_v2::voice::KineticModulatorSettings{duration:synth_core::Seconds::new(0.5),curve:synth_core::EasingCurve::CubicOut,overshoot:synth_core::NormalizedValue::new(0.5),loop_mode:synth_core::KineticLoopMode::OneShot,bipolar:false,retrigger:true}} => IrNodeKind::KineticModulator{..},
    IrNodeKind::Fooglers{settings:synth_engine_v2::voice::FooglersSettings{tap1:synth_core::NormalizedValue::new(0.3),tap2:synth_core::NormalizedValue::new(0.7),feedback:synth_core::NormalizedValue::new(0.8),damping:synth_core::NormalizedValue::new(0.3),level:synth_core::NormalizedValue::new(0.5)}} => IrNodeKind::Fooglers{..},
    IrNodeKind::LaSynth{settings:synth_engine_v2::voice::LaSynthSettings{attack_type:synth_core::NormalizedValue::new(0.0),attack_time:synth_core::Milliseconds::new(30.0),attack_level:synth_core::NormalizedValue::new(0.7),x_fade_time:synth_core::Milliseconds::new(50.0),brightness:synth_core::NormalizedValue::new(0.5)}} => IrNodeKind::LaSynth{..},
    IrNodeKind::PadSynth{settings:synth_engine_v2::voice::PadSynthSettings{bandwidth:synth_core::NormalizedValue::new(0.4),tilt:synth_core::NormalizedValue::new(0.5),detune:synth_core::NormalizedValue::new(0.0),base_freq:synth_core::Hertz::new(261.63),level:synth_core::NormalizedValue::new(0.8)}} => IrNodeKind::PadSynth{..},
    IrNodeKind::ChaoticOsc{settings:synth_engine_v2::voice::ChaoticOscSettings{system:synth_core::ChaoticSystem::Rossler,rate:synth_core::Hertz::new(1.0),chaos:synth_core::NormalizedValue::new(0.5),depth:synth_core::NormalizedValue::new(1.0)}} => IrNodeKind::ChaoticOsc{..},
    IrNodeKind::MathOscillator{settings:synth_engine_v2::voice::MathOscillatorSettings{algorithm:synth_core::MathAlgo::SineFM,frequency:synth_core::Hertz::new(440.0),param_a:synth_core::NormalizedValue::new(0.5),param_b:synth_core::NormalizedValue::new(0.5),param_c:synth_core::NormalizedValue::new(0.5),level:synth_core::Gain::new(1.0),glide_time:synth_core::Seconds::new(0.0)}} => IrNodeKind::MathOscillator{..},
    IrNodeKind::BeatDetector{settings:synth_engine_v2::voice::BeatDetectorSettings{sensitivity:synth_core::NormalizedValue::new(0.5),filter_freq:synth_core::Hertz::new(150.0),hold_time:synth_core::Milliseconds::new(50.0)}} => IrNodeKind::BeatDetector{..},
    IrNodeKind::PitchTracker{settings:synth_engine_v2::voice::PitchTrackerSettings{sensitivity:synth_core::NormalizedValue::new(0.5),min_freq:synth_core::Hertz::new(50.0),max_freq:synth_core::Hertz::new(2000.0),smoothing:synth_core::NormalizedValue::new(0.3)}} => IrNodeKind::PitchTracker{..},
    IrNodeKind::KeyboardPanner{settings:synth_engine_v2::voice::KeyboardPannerSettings{spread:synth_core::NormalizedValue::new(0.5),center:synth_core::MidiNote::new(60),curve:synth_core::BipolarValue::new(0.0),invert:synth_core::Polarity::Normal}} => IrNodeKind::KeyboardPanner{..},
    IrNodeKind::FractalOsc{settings:synth_engine_v2::voice::FractalOscSettings{roughness:synth_core::NormalizedValue::new(0.5),spacing:synth_core::NormalizedValue::new(0.11),dispersion:synth_core::NormalizedValue::new(0.0),spread:synth_core::NormalizedValue::new(0.5),level:synth_core::NormalizedValue::new(1.0),glide_time:synth_core::Seconds::new(0.0)}} => IrNodeKind::FractalOsc{..},
    IrNodeKind::Euclidean{settings:synth_engine_v2::voice::EuclideanSettings{tempo:synth_core::Bpm::DEFAULT,steps:synth_core::StepCount::new(16),pulses:synth_core::StepCount::new(4),rotation:synth_core::StepCount::new(0),swing:synth_core::NormalizedValue::new(0.0)}} => IrNodeKind::Euclidean{..},
    IrNodeKind::RandomGates{settings:synth_engine_v2::voice::RandomGatesSettings{tempo:synth_core::Bpm::DEFAULT,density:synth_core::NormalizedValue::new(0.5),seed:synth_engine_v2::voice::VoiceNoiseSeed::new(42),burst:synth_core::NormalizedValue::new(0.1),gate_len:synth_core::NormalizedValue::new(0.5)}} => IrNodeKind::RandomGates{..},
    IrNodeKind::TuringMachine{settings:synth_engine_v2::voice::TuringMachineSettings{tempo:synth_core::Bpm::DEFAULT,mutation:synth_core::NormalizedValue::new(0.5),range:synth_core::NormalizedValue::new(0.5),scale:synth_core::TuringScale::Chromatic,length:synth_core::StepCount::new(16)}} => IrNodeKind::TuringMachine{..},
    IrNodeKind::GranularOsc{settings:synth_engine_v2::voice::GranularOscSettings{grain_size:synth_core::Milliseconds::new(50.0),density:synth_core::NormalizedValue::new(0.5),position:synth_core::NormalizedValue::new(0.0),pos_spread:synth_core::NormalizedValue::new(0.1),pitch_spread:synth_core::NormalizedValue::new(0.0),pan_spread:synth_core::NormalizedValue::new(0.0),freeze:false,window:synth_core::GrainWindow::Hann,source:synth_core::GrainSource::Saw,level:synth_core::Gain::new(1.0),glide_time:synth_core::Seconds::new(0.0)}} => IrNodeKind::GranularOsc{..},
    IrNodeKind::VocalTract{settings:synth_engine_v2::voice::VocalTractSettings{tongue:synth_core::NormalizedValue::new(0.5),constriction:synth_core::NormalizedValue::new(0.3),lips:synth_core::NormalizedValue::new(0.5),length:synth_core::NormalizedValue::new(0.5),nasality:synth_core::NormalizedValue::new(0.0),breathiness:synth_core::NormalizedValue::new(0.1),level:synth_core::NormalizedValue::new(0.8)}} => IrNodeKind::VocalTract{..},
    IrNodeKind::SpatialPanner{settings:synth_engine_v2::voice::SpatialPannerSettings{x:synth_core::BipolarValue::new(0.0),y:synth_core::BipolarValue::new(0.4),z:synth_core::BipolarValue::new(0.0),diffusion:synth_core::NormalizedValue::new(0.3),er_level:synth_core::NormalizedValue::new(0.4),direct_level:synth_core::NormalizedValue::new(1.0),absorption:synth_core::NormalizedValue::new(0.4),air_absorption:synth_core::NormalizedValue::new(0.1),distance:synth_core::NormalizedValue::new(1.0)}} => IrNodeKind::SpatialPanner{..},
    IrNodeKind::Fof{settings:synth_engine_v2::voice::FofSettings{vowel:synth_core::NormalizedValue::new(0.0),formant_shift:synth_core::NormalizedValue::new(0.5),skirt:synth_core::NormalizedValue::new(0.3),bandwidth:synth_core::NormalizedValue::new(0.5),breathiness:synth_core::NormalizedValue::new(0.0),vibrato_rate:synth_core::Hertz::new(5.5),vibrato_depth:synth_core::Cents::new(0.0),unison_voices:synth_core::NormalizedValue::new(0.0),unison_detune:synth_core::Cents::new(15.0),unison_spread:synth_core::NormalizedValue::new(0.7),level:synth_core::NormalizedValue::new(0.8)}} => IrNodeKind::Fof{..},
    IrNodeKind::VoiceSynth{settings:synth_engine_v2::voice::VoiceSynthSettings{vowel:synth_core::NormalizedValue::new(0.0),formant_shift:synth_core::NormalizedValue::new(0.5),breathiness:synth_core::NormalizedValue::new(0.0),open_quotient:synth_core::NormalizedValue::new(0.5),tilt:synth_core::NormalizedValue::new(0.0),vibrato_rate:synth_core::Hertz::new(5.5),vibrato_depth:synth_core::Cents::new(0.0),unison_voices:synth_core::NormalizedValue::new(0.0),unison_detune:synth_core::Cents::new(15.0),unison_spread:synth_core::NormalizedValue::new(0.7),level:synth_core::NormalizedValue::new(0.8)}} => IrNodeKind::VoiceSynth{..},
    IrNodeKind::SidOscillator{settings:synth_engine_v2::voice::SidOscillatorSettings{noise_seed:synth_core::SidNoiseSeed::DEFAULT,freq_reg:synth_core::SidFrequencyRegister::DEFAULT,pw_reg:synth_core::SidPulseWidthRegister::DEFAULT,seq_len:synth_core::SidSequenceLength::DEFAULT,seq_rate:synth_core::SidSequenceRate::DEFAULT,waveform_steps:[synth_core::SidWaveformMask::DEFAULT;16],seq_freq_mask:synth_core::SidFrequencyMask::DEFAULT,frequency_steps:[synth_core::SidFrequencyRegister::DEFAULT;16],triangle:false,sawtooth:true,pulse:false,noise:false,track_pitch:true,test:false,ring_mod:false,hard_sync:false,model:synth_core::SidModel::Mos6581,clock:synth_core::SidClock::Pal,quality:synth_core::SidQuality::Fast,dc_block:true,level:synth_core::Gain::new(1.0),glide_time:synth_core::Seconds::new(0.0),seq_loop:false}} => IrNodeKind::SidOscillator{..},
    IrNodeKind::EnvelopeFollower {
        settings: synth_engine_v2::voice::EnvelopeFollowerSettings {
            attack: synth_core::Milliseconds::new(5.0),
            release: synth_core::Milliseconds::new(50.0),
            sensitivity: synth_core::NormalizedValue::new(0.5),
        },
    } => IrNodeKind::EnvelopeFollower { .. },
    IrNodeKind::MidSide { width: NormalizedLevel::FULL, mid_gain: synth_engine_v2::quantities::GainFactor::UNITY, side_gain: synth_engine_v2::quantities::GainFactor::UNITY, rotation: synth_engine_v2::controller::BipolarLevel::ZERO, mix: NormalizedLevel::FULL } => IrNodeKind::MidSide { .. },
    IrNodeKind::TiltEq {
        tilt: synth_engine_v2::controller::BipolarLevel::ZERO,
        center: CutoffFrequency::new(800.0).expect("positive"),
        mix: NormalizedLevel::FULL,
    } => IrNodeKind::TiltEq { .. },
    IrNodeKind::HardClamp => IrNodeKind::HardClamp,
    IrNodeKind::Distortion {
        drive: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
        mix: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::Distortion { .. },
    IrNodeKind::HardClipDistortion {
        drive: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
        mix: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::HardClipDistortion { .. },
    IrNodeKind::TubeDistortion {
        drive: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
        mix: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::TubeDistortion { .. },
    IrNodeKind::FoldbackDistortion {
        drive: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
        mix: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::FoldbackDistortion { .. },
    IrNodeKind::BitcrushDistortion {
        drive: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
        mix: synth_engine_v2::quantities::NormalizedLevel::FULL,
        bit_depth: synth_engine_v2::quantities::BitDepth::DEFAULT,
    } => IrNodeKind::BitcrushDistortion { .. },
    IrNodeKind::VariableDistortion {
        drive: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
        mix: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::VariableDistortion { .. },
    IrNodeKind::Delay {
        time_left: synth_engine_v2::quantities::DelayTime::MIN,
        time_right: synth_engine_v2::quantities::DelayTime::MIN,
        feedback: synth_engine_v2::quantities::DelayFeedback::ZERO,
        mix: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        tone: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::Delay { .. },
    IrNodeKind::Latency { frames: FrameCount::new(7) } => IrNodeKind::Latency { .. },
    IrNodeKind::Compressor { settings: synth_engine_v2::dynamics::CompressorSettings::default() } => IrNodeKind::Compressor { .. },
    IrNodeKind::Sampler {
        pitch_tracking: synth_engine_v2::sample::PitchTracking::Follow,
        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
        map: synth_engine_v2::sample::SampleMapRef::new(0),
        level: level(1.0),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedLevel::FULL,
        start_offset: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        play_mode: synth_engine_v2::sample::PlayMode::Sustain,
        direction: synth_engine_v2::sample::PlayDirection::Forward,
    } => IrNodeKind::Sampler { .. },
    IrNodeKind::NoteSampler {
        pitch_tracking: synth_engine_v2::sample::PitchTracking::Follow,
        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
        map: synth_engine_v2::sample::SampleMapRef::new(0),
        level: level(1.0),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedLevel::FULL,
        start_offset: synth_engine_v2::quantities::NormalizedLevel::ZERO,
        play_mode: synth_engine_v2::sample::PlayMode::Sustain,
        direction: synth_engine_v2::sample::PlayDirection::Forward,
    } => IrNodeKind::NoteSampler { .. },
    IrNodeKind::Envelope {
        attack: Seconds::new(0.01).expect("finite"),
        decay: Seconds::new(0.1).expect("finite"),
        sustain: NormalizedLevel::new(0.7).expect("in range"),
        release: Seconds::new(0.2).expect("finite"),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedLevel::FULL,
    } => IrNodeKind::Envelope { .. },
    IrNodeKind::Filter {
        cutoff: CutoffFrequency::new(1_000.0).expect("positive"),
        resonance: Resonance::BUTTERWORTH,
    } => IrNodeKind::Filter { .. },
    IrNodeKind::Amplifier => IrNodeKind::Amplifier,
    IrNodeKind::Monitor => IrNodeKind::Monitor,
    IrNodeKind::Lfo {
        restart_on_assignment: false,
        waveform: synth_engine_v2::ir::LfoWaveform::Sine,
        rate: synth_engine_v2::quantities::Frequency::ONE,
        depth: NormalizedLevel::FULL,
        phase_offset: synth_engine_v2::quantities::PhaseOffset::ZERO,
        polarity: synth_engine_v2::ir::LfoPolarity::Bipolar,
    } => IrNodeKind::Lfo { .. },
    IrNodeKind::FeedbackDelay => IrNodeKind::FeedbackDelay,
    IrNodeKind::VoiceAmplifier { pan: synth_engine_v2::controller::BipolarLevel::ZERO } => IrNodeKind::VoiceAmplifier { .. },
    IrNodeKind::VoiceOutput { master: synth_engine_v2::quantities::NormalizedLevel::FULL, pan: synth_engine_v2::controller::BipolarLevel::ZERO, muted: false, limiting: synth_engine_v2::output::OutputLimiting::SoftKnee } => IrNodeKind::VoiceOutput { .. },
    IrNodeKind::StereoVelocityScaler { sensitivity: synth_engine_v2::quantities::NormalizedLevel::FULL } => IrNodeKind::StereoVelocityScaler { .. },
    IrNodeKind::StereoMonitor => IrNodeKind::StereoMonitor,
    IrNodeKind::StereoToMono => IrNodeKind::StereoToMono,
    IrNodeKind::Output => IrNodeKind::Output,
}

#[test]
fn every_kernel_admits_exactly_one_channel_on_every_port() {
    // ADR-0041 clause 12's exemption, **checked** rather than assumed: a kernel whose
    // ports admit only one channel is tested at one, with a test asserting that its port
    // table admits only one. That is every authored kind but two — the compiler's own
    // widening is the one operation that writes more — so the obligation to test at two
    // channels does not reach them, and this is what says so. The exceptions are the mixer
    // stages — the mix channel and the sum (`SOUND-INV-031`), the balance, the trim, the
    // soft clip and the hard clamp (`SOUND-INV-032`) — whose every port admits exactly two:
    // `tests/mix_channel.rs` and `tests/mix_stages.rs` test those kernels at two and hold
    // their port tables to two, which is the same shape of check in the other direction.
    for kind in catalog() {
        // The output node has no kernel: it declares one input port carrying the
        // **stream's** layout, and what reads that region is the boundary copy rather
        // than a kernel that would have to step frames. Clause 12 is an obligation on
        // kernels, so this is the one kind it does not reach.
        if matches!(kind, IrNodeKind::Output) {
            continue;
        }
        if kind == IrNodeKind::StereoToMono {
            for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
                let ports = synth_engine_v2::node::ports(kind, layout);
                assert_eq!(ports.len(), 2);
                for port in ports {
                    assert_eq!(
                        port.layout(),
                        match port.direction() {
                            PortDirection::Input => ChannelLayout::Stereo,
                            PortDirection::Output => ChannelLayout::Mono,
                        }
                    );
                }
            }
            continue;
        }
        if matches!(kind, IrNodeKind::VoiceOutput { .. }) {
            use ChannelLayout::{Mono, Stereo};
            use PortDirection::{Input, Output};
            for stream in [Mono, Stereo] {
                let ports: Vec<_> = synth_engine_v2::node::ports(kind, stream)
                    .iter()
                    .map(|port| (port.direction(), port.id(), port.layout()))
                    .collect();
                assert_eq!(
                    ports,
                    [
                        (Input, PortId::FIRST, Stereo),
                        (Input, PortId::new(1), Mono),
                        (Input, PortId::new(2), Mono),
                        (Output, PortId::FIRST, Stereo),
                    ]
                );
            }
            continue;
        }
        let admitted = if matches!(
            kind,
            IrNodeKind::Channel { .. }
                | IrNodeKind::Mix
                | IrNodeKind::Balance { .. }
                | IrNodeKind::Trim { .. }
                | IrNodeKind::Send { .. }
                | IrNodeKind::PostFaderSend { .. }
                | IrNodeKind::SoftClip
                | IrNodeKind::HardClamp
                | IrNodeKind::Waveshaper { .. }
                | IrNodeKind::Phaser { .. }
                | IrNodeKind::Univibe { .. }
                | IrNodeKind::Flanger { .. }
                | IrNodeKind::EnsembleChorus { .. }
                | IrNodeKind::TransientShaper { .. }
                | IrNodeKind::CrossoverSplitter { .. }
                | IrNodeKind::FrequencyShifter { .. }
                | IrNodeKind::ModalResonator { .. }
                | IrNodeKind::BbdDelay { .. }
                | IrNodeKind::ReverseGateReverb { .. }
                | IrNodeKind::GranularFx { .. }
                | IrNodeKind::ShimmerReverb { .. }
                | IrNodeKind::Convolver { .. }
                | IrNodeKind::PhaseVocoder { .. }
                | IrNodeKind::SpectralBlur { .. }
                | IrNodeKind::Vocoder { .. }
                | IrNodeKind::MidSide { .. }
                | IrNodeKind::TiltEq { .. }
                | IrNodeKind::Distortion { .. }
                | IrNodeKind::HardClipDistortion { .. }
                | IrNodeKind::TubeDistortion { .. }
                | IrNodeKind::FoldbackDistortion { .. }
                | IrNodeKind::BitcrushDistortion { .. }
                | IrNodeKind::VariableDistortion { .. }
                | IrNodeKind::Delay { .. }
                | IrNodeKind::Compressor { .. }
                | IrNodeKind::FeedbackDelay
                | IrNodeKind::StereoMonitor
                | IrNodeKind::StereoVelocityScaler { .. }
        ) {
            ChannelLayout::Stereo
        } else {
            ChannelLayout::Mono
        };
        for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
            for port in synth_engine_v2::node::ports(kind, layout) {
                assert_eq!(
                    port.layout(),
                    admitted,
                    "{kind:?} declares a {:?} port in a {layout:?} stream; it now admits \
                     another channel count and owes a test at every count its ports admit",
                    port.layout()
                );
            }
        }
    }

    // And the output node's own premise, stated rather than skipped: its port follows
    // the stream, which is the signal the widening produces.
    for layout in [ChannelLayout::Mono, ChannelLayout::Stereo] {
        let ports = synth_engine_v2::node::ports(IrNodeKind::Output, layout);
        assert_eq!(ports.len(), 1, "the output declares one input port");
        assert_eq!(
            ports.first().map(|port| port.layout()),
            Some(layout),
            "and it carries the stream's layout"
        );
    }
}

#[test]
fn a_stereo_output_into_a_narrower_port_is_refused_as_a_layout_mismatch() {
    // Until `P08-S001` every node kind produced mono, so the *refusing* direction of the
    // layout rule — anything into a narrower port — could not be built, and a test held that
    // premise so the day a kind declared a stereo output the case would be written with it.
    // That day is the mix channel's (`SOUND-INV-031`): its stereo output into a **mono**
    // stream's output port is exactly the edge `SOUND-INV-014` refuses rather than
    // down-mixing, and the refusal names the edge, both endpoints and both layouts.
    const CHANNEL: NodeId = NodeId::new(40);
    let stereo_into_mono = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(
            CHANNEL,
            IrNodeKind::Channel {
                fader: level(1.0),
                pan: synth_engine_v2::controller::BipolarLevel::ZERO,
                muted: false,
            },
            ExecutionScope::Channel(ChannelTag::FIRST),
        )
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (CHANNEL, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (CHANNEL, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable, and refused at compilation");
    let error = common::refuse(&stereo_into_mono, profile(256, ChannelLayout::Mono));
    match error {
        CompileError::LayoutMismatch {
            source_node,
            source_layout,
            target_node,
            target_layout,
            ..
        } => {
            assert_eq!(
                (source_node, source_layout),
                (CHANNEL, ChannelLayout::Stereo)
            );
            assert_eq!((target_node, target_layout), (OUTPUT, ChannelLayout::Mono));
        }
        other => panic!("refused as {other:?}, not as a layout mismatch"),
    }
    // And the same plan into a stereo stream is admitted: the mismatch is the stream's.
    let _ = common::admit(&stereo_into_mono, profile(256, ChannelLayout::Stereo));
    // The premise the old test held still holds for every other kind, in
    // `every_kernel_admits_exactly_one_channel_on_every_port` above.
}

#[test]
fn a_gain_scales_the_signal_patched_into_it() {
    let ir = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(
            GAIN,
            IrNodeKind::Gain {
                factor: factor(0.25),
            },
            ExecutionScope::Global,
        )
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (GAIN, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    let plan = compile(&ir, &RenderConfig::new(profile(256, ChannelLayout::Mono)))
        .into_plan()
        .expect("a source through a gain into an output is admissible");
    let rendered = render_offline(plan, FrameCount::new(64), PlanPosition::ZERO, &[])
        .expect("the plan renders");

    assert!(
        rendered
            .iter()
            .all(|sample| (*sample - 0.125).abs() < f32::EPSILON),
        "0.5 through a gain of 0.25 is 0.125, which also proves the gain ran *after* its source"
    );
}

#[test]
fn the_schedule_is_a_function_of_identity_not_declaration_order() {
    // ADR-0005 clause 3 needs the assignment to be a pure function of the plan, and the
    // schedule is what it is computed from. Two declaration orders of one graph must
    // therefore render the same bytes.
    let forward = GraphIr::builder()
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .node(
            GAIN,
            IrNodeKind::Gain {
                factor: factor(0.25),
            },
            ExecutionScope::Global,
        )
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (SOURCE, PortId::FIRST),
            (GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (GAIN, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");
    let reversed = GraphIr::builder()
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .node(
            GAIN,
            IrNodeKind::Gain {
                factor: factor(0.25),
            },
            ExecutionScope::Global,
        )
        .node(SOURCE, constant(0.5), ExecutionScope::Global)
        .connect(
            (GAIN, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .connect(
            (SOURCE, PortId::FIRST),
            (GAIN, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    let render = |ir: &GraphIr| {
        let plan = compile(ir, &RenderConfig::new(profile(256, ChannelLayout::Mono)))
            .into_plan()
            .expect("admissible");
        render_offline(plan, FrameCount::new(64), PlanPosition::ZERO, &[]).expect("renders")
    };

    assert_eq!(
        render(&forward).as_slice(),
        render(&reversed).as_slice(),
        "reordering the node list must not change a single sample"
    );
}

#[test]
fn a_long_chain_compiles_without_scanning_the_graph_per_node() {
    // Four thousand gains in a line — well inside the default `max_nodes` of 16 384.
    // The naive form of these passes scans every edge for every node, which is sixteen
    // million comparisons per pass for a graph the profile explicitly admits. Indexed,
    // it is linear. This test asserts the result rather than the time, because a timing
    // assertion on this machine measures the background load; what it does is make a
    // regression to the quadratic form take minutes instead of milliseconds.
    const LINKS: u32 = 4_096;

    let mut builder = GraphIr::builder().node(SOURCE, constant(0.5), ExecutionScope::Global);
    let mut previous = SOURCE;
    for step in 0..LINKS {
        let id = NodeId::new(100 + step);
        builder = builder
            .node(
                id,
                IrNodeKind::Gain {
                    factor: factor(1.0),
                },
                ExecutionScope::Global,
            )
            .connect(
                (previous, PortId::FIRST),
                (id, PortId::FIRST),
                SignalDomain::Audio,
            );
        previous = id;
    }
    let ir = builder
        .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global)
        .connect(
            (previous, PortId::FIRST),
            (OUTPUT, PortId::FIRST),
            SignalDomain::Audio,
        )
        .build()
        .expect("readable plan");

    let plan = compile(&ir, &RenderConfig::new(profile(256, ChannelLayout::Mono)))
        .into_plan()
        .expect("a long chain is admissible");
    let rendered = render_offline(plan, FrameCount::new(64), PlanPosition::ZERO, &[])
        .expect("the plan renders");

    assert!(
        rendered
            .iter()
            .all(|sample| (*sample - 0.5).abs() < f32::EPSILON),
        "unity gains pass the source through, which also proves the schedule ordered all \
         {LINKS} of them"
    );
}

#[test]
fn fan_out_order_is_identity_ordered_too() {
    // One source feeding two gains, with the two cables declared in both orders. If the
    // schedule followed edge declaration order, these would assign different buffer
    // slots and emit a different operation list for the same graph.
    let plan_for = |swapped: bool| {
        let mut builder = GraphIr::builder()
            .node(SOURCE, constant(0.5), ExecutionScope::Global)
            .node(
                GAIN,
                IrNodeKind::Gain {
                    factor: factor(0.25),
                },
                ExecutionScope::Global,
            )
            .node(
                SECOND_GAIN,
                IrNodeKind::Gain {
                    factor: factor(0.5),
                },
                ExecutionScope::Global,
            )
            .node(OUTPUT, IrNodeKind::Output, ExecutionScope::Global);
        let first = (SOURCE, PortId::FIRST);
        let (a, b) = if swapped {
            (SECOND_GAIN, GAIN)
        } else {
            (GAIN, SECOND_GAIN)
        };
        builder = builder
            .connect(first, (a, PortId::FIRST), SignalDomain::Audio)
            .connect(first, (b, PortId::FIRST), SignalDomain::Audio)
            .connect(
                (GAIN, PortId::FIRST),
                (OUTPUT, PortId::FIRST),
                SignalDomain::Audio,
            );
        let ir = builder.build().expect("readable plan");
        compile(&ir, &RenderConfig::new(profile(256, ChannelLayout::Mono)))
            .into_plan()
            .expect("admissible")
    };

    assert_eq!(
        plan_for(false).ops(),
        plan_for(true).ops(),
        "swapping two equivalent cables must not change the compiled operation list"
    );
}
