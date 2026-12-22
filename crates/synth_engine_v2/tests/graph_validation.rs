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
    Amplitude, ChannelLayout, CutoffFrequency, Gain, NormalizedValue, Resonance, Seconds,
};
use synth_engine_v2::time::{FrameCount, PlanPosition};
use synth_engine_v2::validate::PortDirection;

const GAIN: NodeId = NodeId::new(3);
const SECOND_GAIN: NodeId = NodeId::new(4);

fn level(value: f32) -> Amplitude {
    Amplitude::new(value).expect("a finite test amplitude")
}

fn factor(value: f32) -> Gain {
    Gain::new(value).expect("a finite test gain factor")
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
    IrNodeKind::ControlConstant {
        value: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::ControlConstant { .. },
    IrNodeKind::TransportClock {
        source: synth_engine_v2::ir::TransportClockSource::BeatPhase,
        tempo: synth_engine_v2::tempo::Bpm::DEFAULT,
        bar_beats: synth_engine_v2::ir::BarBeats::FOUR_FOUR,
    } => IrNodeKind::TransportClock { .. },
    IrNodeKind::Sine {
        frequency: synth_engine_v2::quantities::Hertz::new(440.0).expect("finite"),
        amplitude: level(0.5),
    } => IrNodeKind::Sine { .. },
    IrNodeKind::Saw {
        frequency: synth_engine_v2::quantities::Hertz::new(440.0).expect("finite"),
        amplitude: level(0.5),
    } => IrNodeKind::Saw { .. },
    IrNodeKind::Impulse { position: PlanPosition::ZERO } => IrNodeKind::Impulse { .. },
    IrNodeKind::Gain { factor: factor(0.5) } => IrNodeKind::Gain { .. },
    IrNodeKind::VelocityScaler {
        sensitivity: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::VelocityScaler { .. },
    IrNodeKind::Channel {
        fader: level(1.0),
        pan: synth_engine_v2::controller::BipolarValue::ZERO,
        muted: false,
    } => IrNodeKind::Channel { .. },
    IrNodeKind::Mix => IrNodeKind::Mix,
    IrNodeKind::MonoSum => IrNodeKind::MonoSum,
    IrNodeKind::ControlSum => IrNodeKind::ControlSum,
    IrNodeKind::Balance {
        level: level(1.0),
        pan: synth_engine_v2::controller::BipolarValue::ZERO,
        muted: false,
    } => IrNodeKind::Balance { .. },
    IrNodeKind::Trim { level: level(1.0) } => IrNodeKind::Trim { .. },
    IrNodeKind::MasterGain { level: level(1.0) } => IrNodeKind::MasterGain { .. },
    IrNodeKind::Send { level: level(1.0), muted: false } => IrNodeKind::Send { .. },
    IrNodeKind::PostFaderSend {
        fader: level(1.0),
        pan: synth_engine_v2::controller::BipolarValue::ZERO,
        muted: false,
        level: level(1.0),
    } => IrNodeKind::PostFaderSend { .. },
    IrNodeKind::SoftClip => IrNodeKind::SoftClip,
    IrNodeKind::Waveshaper {settings:synth_engine_v2::inserts::WaveshaperSettings {curve:synth_engine_v2::inserts::WaveshaperCurve::SineFold, drive:synth_engine_v2::quantities::NormalizedValue::new(0.65).unwrap(), bias:synth_engine_v2::controller::BipolarValue::new(-0.1).unwrap(), symmetry:synth_engine_v2::controller::BipolarValue::new(0.3).unwrap(), mix:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap()}} => IrNodeKind::Waveshaper { .. },
    IrNodeKind::Phaser {settings:synth_engine_v2::inserts::PhaserSettings {rate:synth_engine_v2::quantities::Hertz::new(0.45).unwrap(), depth:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap(), feedback:synth_engine_v2::controller::BipolarValue::new(-0.4).unwrap(), center_freq:synth_engine_v2::quantities::Hertz::new(1234.5).unwrap(), mix:synth_engine_v2::quantities::NormalizedValue::new(0.65).unwrap()}} => IrNodeKind::Phaser { .. },
    IrNodeKind::Univibe {settings:synth_engine_v2::inserts::UnivibeSettings {rate:synth_engine_v2::quantities::Hertz::new(1.2).unwrap(), depth:synth_engine_v2::quantities::NormalizedValue::new(0.85).unwrap(), feedback:synth_engine_v2::quantities::NormalizedValue::new(0.6).unwrap(), mix:synth_engine_v2::quantities::NormalizedValue::new(0.75).unwrap()}} => IrNodeKind::Univibe { .. },
    IrNodeKind::Flanger {settings:synth_engine_v2::inserts::FlangerSettings {rate:synth_engine_v2::quantities::Hertz::new(1.1).unwrap(), depth:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap(), feedback:synth_engine_v2::controller::BipolarValue::new(-0.55).unwrap(), delay:synth_engine_v2::quantities::Milliseconds::new(2.3).unwrap(), mix:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap()}} => IrNodeKind::Flanger { .. },
    IrNodeKind::EnsembleChorus {settings:synth_engine_v2::inserts::EnsembleChorusSettings {rate:synth_engine_v2::quantities::Hertz::new(0.65).unwrap(), depth:synth_engine_v2::quantities::Milliseconds::new(1.7).unwrap(), base_delay:synth_engine_v2::quantities::Milliseconds::new(15.0).unwrap(), mix:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(), tone:synth_engine_v2::quantities::NormalizedValue::new(0.67).unwrap(), noise:synth_engine_v2::quantities::NormalizedValue::new(0.2).unwrap(), stereo_width:synth_engine_v2::quantities::NormalizedValue::new(0.75).unwrap(), voices:synth_engine_v2::inserts::NodeVoiceCount::DUAL}} => IrNodeKind::EnsembleChorus { .. },
    IrNodeKind::TransientShaper {
        settings: synth_engine_v2::inserts::TransientShaperSettings {
            attack: synth_engine_v2::quantities::Decibels::new(0.0).unwrap(),
            sustain: synth_engine_v2::quantities::Decibels::new(0.0).unwrap(),
            sensitivity: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
            window: synth_engine_v2::quantities::Milliseconds::new(10.0).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::TransientShaper { .. },
    IrNodeKind::CrossoverSplitter {
        settings: synth_engine_v2::inserts::CrossoverSplitterSettings {
            frequency: synth_engine_v2::quantities::Hertz::new(1000.0).unwrap(),
            low_gain: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
            high_gain: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::CrossoverSplitter { .. },
    IrNodeKind::FrequencyShifter {
        settings: synth_engine_v2::inserts::FrequencyShifterSettings {
            shift: synth_engine_v2::quantities::Hertz::new(0.0).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
            mode: synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),
        },
    } => IrNodeKind::FrequencyShifter { .. },
    IrNodeKind::ModalResonator {
        settings: synth_engine_v2::inserts::ModalResonatorSettings {
            base_note: synth_engine_v2::quantities::MidiNote::new(60).unwrap(),
            spread: synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),
            modes: synth_engine_v2::inserts::NodeVoiceCount::new(8),
            decay: synth_engine_v2::quantities::NormalizedValue::new(0.6).unwrap(),
            brightness: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::ModalResonator { .. },
    IrNodeKind::BbdDelay {
        settings: synth_engine_v2::inserts::BbdDelaySettings {
            time: synth_engine_v2::quantities::Seconds::new(0.3).unwrap(),
            feedback: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            tone: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            wow_flutter: synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),
            clock_noise: synth_engine_v2::quantities::NormalizedValue::new(0.2).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
        },
    } => IrNodeKind::BbdDelay { .. },
IrNodeKind::Reverb { settings: synth_engine_v2::inserts::ReverbSettings {
room_size: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
pre_delay: synth_engine_v2::quantities::Seconds::new(0.0).unwrap(),
damping: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
width: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
mix: synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),
decay: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
diffusion: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
low_cut: synth_engine_v2::quantities::Hertz::new(80.0).unwrap(),
}} => IrNodeKind::Reverb { .. },
IrNodeKind::Chorus { settings: synth_engine_v2::inserts::ChorusSettings {
rate: synth_engine_v2::quantities::Hertz::new(0.5).unwrap(),
depth: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
mix: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
voices: synth_engine_v2::inserts::NodeVoiceCount::new(2),
}} => IrNodeKind::Chorus { .. },
IrNodeKind::Eq { settings: synth_engine_v2::inserts::EqSettings {
low_frequency: synth_engine_v2::quantities::Hertz::new(200.0).unwrap(),
low_gain: synth_engine_v2::quantities::Decibels::new(0.0).unwrap(),
mid_frequency: synth_engine_v2::quantities::Hertz::new(1000.0).unwrap(),
mid_gain: synth_engine_v2::quantities::Decibels::new(0.0).unwrap(),
mid_q: synth_engine_v2::quantities::Resonance::new(1.0).unwrap(),
high_frequency: synth_engine_v2::quantities::Hertz::new(4000.0).unwrap(),
high_gain: synth_engine_v2::quantities::Decibels::new(0.0).unwrap(),
mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
}} => IrNodeKind::Eq { .. },
IrNodeKind::Limiter { settings: synth_engine_v2::inserts::LimiterSettings {
ceiling: synth_engine_v2::quantities::Decibels::new(-0.3).unwrap(),
look_ahead: synth_engine_v2::quantities::Milliseconds::new(3.0).unwrap(),
release: synth_engine_v2::quantities::Milliseconds::new(100.0).unwrap(),
mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
}} => IrNodeKind::Limiter { .. },
    IrNodeKind::ReverseGateReverb {
        settings: synth_engine_v2::inserts::ReverseGateReverbSettings {
            window: synth_engine_v2::quantities::Milliseconds::new(600.0).unwrap(),
            mode: synth_engine_v2::inserts::ReverseGateMode::Reverse,
            trigger: synth_engine_v2::inserts::ReverseGateTrigger::Periodic,
            threshold: synth_engine_v2::quantities::Decibels::new(-24.0).unwrap(),
            gate_time: synth_engine_v2::quantities::Milliseconds::new(120.0).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::ReverseGateReverb { .. },
    IrNodeKind::GranularFx {
        settings: synth_engine_v2::inserts::GranularFxSettings {
            buffer: synth_engine_v2::quantities::Seconds::new(2.0).unwrap(),
            grain_size: synth_engine_v2::quantities::Milliseconds::new(40.0).unwrap(),
            density: synth_engine_v2::quantities::NormalizedValue::new(0.6).unwrap(),
            position: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            pos_spread: synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),
            pitch_spread: synth_engine_v2::quantities::NormalizedValue::new(0.2).unwrap(),
            pan_spread: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            freeze: false,
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::GranularFx { .. },
    IrNodeKind::ShimmerReverb {
        settings: synth_engine_v2::inserts::ShimmerReverbSettings {
            room_size: synth_engine_v2::quantities::NormalizedValue::new(0.6).unwrap(),
            decay: synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),
            damping: synth_engine_v2::quantities::NormalizedValue::new(0.4).unwrap(),
            pre_delay: synth_engine_v2::quantities::Seconds::new(0.0).unwrap(),
            pitch: synth_engine_v2::quantities::Semitones::new(12.0).unwrap(),
            shimmer: synth_engine_v2::quantities::NormalizedValue::new(0.35).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(0.4).unwrap(),
        },
    } => IrNodeKind::ShimmerReverb { .. },
    IrNodeKind::Convolver{settings:synth_engine_v2::inserts::ConvolverSettings{ir_type:synth_engine_v2::inserts::ImpulseResponse::Plate,mix:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),pre_delay:synth_engine_v2::quantities::Milliseconds::new(0.0).unwrap(),decay:synth_engine_v2::inserts::ConvolverDecay::FULL,brightness:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap(),dynamic:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap()}} => IrNodeKind::Convolver{..},
    IrNodeKind::PhaseVocoder{settings:synth_engine_v2::inserts::PhaseVocoderSettings{fft_size:synth_engine_v2::inserts::FftSizeOption::Fft1024,mix:synth_engine_v2::quantities::NormalizedValue::MAX,freeze:false,pitch_shift:synth_engine_v2::quantities::Semitones::new(0.0).unwrap()}} => IrNodeKind::PhaseVocoder{..},
    IrNodeKind::SpectralBlur{settings:synth_engine_v2::inserts::SpectralBlurSettings{fft_size:synth_engine_v2::inserts::FftSizeOption::Fft1024,mix:synth_engine_v2::quantities::NormalizedValue::MAX,freeze:false,blur_time:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),blur_freq:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap()}} => IrNodeKind::SpectralBlur{..},
    IrNodeKind::Vocoder {
        settings: synth_engine_v2::inserts::VocoderSettings {
            order: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            window_size: synth_engine_v2::quantities::Milliseconds::new(20.0).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::Vocoder { .. },
    IrNodeKind::BodyResonance {
        settings: synth_engine_v2::voice::BodyResonanceSettings {
            freq: synth_engine_v2::quantities::Hertz::new(200.0).unwrap(),
            resonance: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            size: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            bright: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),
        },
    } => IrNodeKind::BodyResonance { .. },
    IrNodeKind::VectorMixer{x:synth_engine_v2::controller::BipolarValue::CENTER,y:synth_engine_v2::controller::BipolarValue::CENTER} => IrNodeKind::VectorMixer { .. },
    IrNodeKind::LadderFilter {
        settings: synth_engine_v2::voice::LadderFilterSettings {
            cutoff: synth_engine_v2::quantities::Hertz::new(1000.0).unwrap(),
            resonance: synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),
            drive: synth_engine_v2::quantities::Gain::new(1.0).unwrap(),
        },
    } => IrNodeKind::LadderFilter { .. },
    IrNodeKind::FormantFilter {
        settings: synth_engine_v2::voice::FormantFilterSettings {
            vowel: synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),
            cutoff: synth_engine_v2::quantities::Hertz::new(1000.0).unwrap(),
            resonance: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            mix: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
        },
    } => IrNodeKind::FormantFilter { .. },
    IrNodeKind::DriftGenerator {
        settings: synth_engine_v2::voice::DriftGeneratorSettings {
            seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(1),
            rate: synth_engine_v2::quantities::Hertz::new(0.2).unwrap(),
            depth: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            smoothness: synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),
        },
    } => IrNodeKind::DriftGenerator { .. },
    IrNodeKind::SubOscillator {
        settings: synth_engine_v2::voice::SubOscillatorSettings {
            waveform: synth_engine_v2::voice::SubOscWaveform::Square,
            octave: synth_engine_v2::voice::SubOscOctave::MinusOne,
            level: synth_engine_v2::quantities::Gain::new(0.5).unwrap(),
            glide_time: synth_engine_v2::quantities::Seconds::new(0.0).unwrap(),
        },
    } => IrNodeKind::SubOscillator { .. },
    IrNodeKind::AdditiveOsc {
        settings: synth_engine_v2::voice::AdditiveOscSettings {
            tilt: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            odd_even: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            brightness: synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),
            stretch: synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),
            randomize: synth_engine_v2::quantities::NormalizedValue::new(0.1).unwrap(),
            level: synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),
            glide_time: synth_engine_v2::quantities::Seconds::new(0.0).unwrap(),
        },
    } => IrNodeKind::AdditiveOsc { .. },
    IrNodeKind::AmFormant {
        settings: synth_engine_v2::voice::AmFormantSettings {
            vowel: synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),
            carrier_ratio: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            depth: synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap(),
            level: synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap(),
        },
    } => IrNodeKind::AmFormant { .. },
    IrNodeKind::RingMod {
        settings: synth_engine_v2::voice::RingModSettings {
            carrier_freq: synth_engine_v2::quantities::Hertz::new(440.0).unwrap(),
            carrier_wave: synth_engine_v2::voice::Waveform::Sine,
            mix: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            freq_ratio: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            key_track: synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),
        },
    } => IrNodeKind::RingMod { .. },
    IrNodeKind::Noise { settings: synth_engine_v2::voice::NoiseSettings { color: synth_engine_v2::voice::NoiseColor::Pink, seed: synth_engine_v2::voice::VoiceNoiseSeed::new(1), level: synth_engine_v2::quantities::Gain::new(1.0).unwrap() } } => IrNodeKind::Noise { .. },
    IrNodeKind::Mixer { settings: synth_engine_v2::voice::MixerSettings { input_levels: [synth_engine_v2::quantities::Gain::new(1.0).unwrap(); 8], master: synth_engine_v2::quantities::Gain::new(1.0).unwrap(), mute: false, limiter_enabled: false } } => IrNodeKind::Mixer { .. },
    IrNodeKind::ControlMixer { settings: synth_engine_v2::voice::MixerSettings { input_levels: [synth_engine_v2::quantities::Gain::new(1.0).unwrap(); 8], master: synth_engine_v2::quantities::Gain::new(1.0).unwrap(), mute: false, limiter_enabled: false } } => IrNodeKind::ControlMixer { .. },
    IrNodeKind::AudioInput { settings: synth_engine_v2::quantities::Gain::new(1.0).unwrap() } => IrNodeKind::AudioInput { .. },
    IrNodeKind::Wavetable { settings: synth_engine_v2::voice::WavetableSettings { bank: synth_engine_v2::voice::WaveBank::Basic, position: synth_engine_v2::quantities::NormalizedValue::ZERO, detune: synth_engine_v2::quantities::PitchCents::new(0.0).unwrap(), octave: synth_engine_v2::quantities::Semitones::new(0.0).unwrap(), level: synth_engine_v2::quantities::Gain::new(1.0).unwrap(), glide_time: synth_engine_v2::quantities::Seconds::new(0.0).unwrap() } } => IrNodeKind::Wavetable { .. },
    IrNodeKind::Mseg { settings: synth_engine_v2::voice::MsegSettings { segments: [synth_engine_v2::voice::MsegSegment { time: synth_engine_v2::quantities::Seconds::new(0.01).unwrap(),target: synth_engine_v2::quantities::NormalizedValue::MAX, curve: synth_engine_v2::controller::BipolarValue::ZERO };16], active:synth_engine_v2::voice::StepCount::new(4), sustain:synth_engine_v2::voice::MsegSlot::new(2).unwrap(), loop_start:synth_engine_v2::voice::MsegSlot::new(0).unwrap(),loop_end:synth_engine_v2::voice::MsegSlot::new(1).unwrap(), loop_enabled:false,scale:synth_engine_v2::voice::EnvelopeTimeScale::UNITY } } => IrNodeKind::Mseg { .. },
    IrNodeKind::MechanicalNoise {
        settings: synth_engine_v2::voice::MechanicalNoiseSettings {
            seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(1),
            noise_type: synth_engine_v2::voice::MechanicalNoiseType::KeyDown,
            duration: synth_engine_v2::quantities::Milliseconds::new(10.0).unwrap(),
            cutoff: synth_engine_v2::quantities::Hertz::new(3000.0).unwrap(),
            vel_sens: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
            level: synth_engine_v2::quantities::Gain::new(0.1).unwrap(),
        },
    } => IrNodeKind::MechanicalNoise { .. },
    IrNodeKind::KineticModulator{settings:synth_engine_v2::voice::KineticModulatorSettings{duration:synth_engine_v2::quantities::Seconds::new(0.5).unwrap(),curve:synth_engine_v2::voice::EasingCurve::CubicOut,overshoot:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),loop_mode:synth_engine_v2::voice::KineticLoopMode::OneShot,bipolar:false,retrigger:true}} => IrNodeKind::KineticModulator{..},
    IrNodeKind::Fooglers{settings:synth_engine_v2::voice::FooglersSettings{tap1:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),tap2:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),feedback:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap(),damping:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),level:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap()}} => IrNodeKind::Fooglers{..},
    IrNodeKind::LaSynth{settings:synth_engine_v2::voice::LaSynthSettings{attack_type:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),attack_time:synth_engine_v2::quantities::Milliseconds::new(30.0).unwrap(),attack_level:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),x_fade_time:synth_engine_v2::quantities::Milliseconds::new(50.0).unwrap(),brightness:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap()}} => IrNodeKind::LaSynth{..},
    IrNodeKind::PadSynth{settings:synth_engine_v2::voice::PadSynthSettings{bandwidth:synth_engine_v2::quantities::NormalizedValue::new(0.4).unwrap(),tilt:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),detune:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),base_freq:synth_engine_v2::quantities::Hertz::new(261.63).unwrap(),level:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap()}} => IrNodeKind::PadSynth{..},
    IrNodeKind::ChaoticOsc{settings:synth_engine_v2::voice::ChaoticOscSettings{system:synth_engine_v2::voice::ChaoticSystem::Rossler,rate:synth_engine_v2::quantities::Hertz::new(1.0).unwrap(),chaos:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),depth:synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap()}} => IrNodeKind::ChaoticOsc{..},
    IrNodeKind::MathOscillator{settings:synth_engine_v2::voice::MathOscillatorSettings{algorithm:synth_engine_v2::voice::MathAlgo::SineFM,frequency:synth_engine_v2::quantities::Hertz::new(440.0).unwrap(),param_a:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),param_b:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),param_c:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),level:synth_engine_v2::quantities::Gain::new(1.0).unwrap(),glide_time:synth_engine_v2::quantities::Seconds::new(0.0).unwrap()}} => IrNodeKind::MathOscillator{..},
    IrNodeKind::BeatDetector{settings:synth_engine_v2::voice::BeatDetectorSettings{sensitivity:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),filter_freq:synth_engine_v2::quantities::Hertz::new(150.0).unwrap(),hold_time:synth_engine_v2::quantities::Milliseconds::new(50.0).unwrap()}} => IrNodeKind::BeatDetector{..},
    IrNodeKind::PitchTracker{settings:synth_engine_v2::voice::PitchTrackerSettings{sensitivity:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),min_freq:synth_engine_v2::quantities::Hertz::new(50.0).unwrap(),max_freq:synth_engine_v2::quantities::Hertz::new(2000.0).unwrap(),smoothing:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap()}} => IrNodeKind::PitchTracker{..},
    IrNodeKind::KeyboardPanner{settings:synth_engine_v2::voice::KeyboardPannerSettings{spread:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),center:synth_engine_v2::quantities::MidiNote::new(60).unwrap(),curve:synth_engine_v2::controller::BipolarValue::new(0.0).unwrap(),invert:synth_engine_v2::voice::Polarity::Normal}} => IrNodeKind::KeyboardPanner{..},
    IrNodeKind::FractalOsc{settings:synth_engine_v2::voice::FractalOscSettings{roughness:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),spacing:synth_engine_v2::quantities::NormalizedValue::new(0.11).unwrap(),dispersion:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),spread:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),level:synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),glide_time:synth_engine_v2::quantities::Seconds::new(0.0).unwrap()}} => IrNodeKind::FractalOsc{..},
    IrNodeKind::Euclidean{settings:synth_engine_v2::voice::EuclideanSettings{tempo:synth_engine_v2::tempo::Bpm::DEFAULT,steps:synth_engine_v2::voice::StepCount::new(16),pulses:synth_engine_v2::voice::StepCount::new(4),rotation:synth_engine_v2::voice::StepCount::new(0),swing:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap()}} => IrNodeKind::Euclidean{..},
    IrNodeKind::RandomGates{settings:synth_engine_v2::voice::RandomGatesSettings{tempo:synth_engine_v2::tempo::Bpm::DEFAULT,density:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),seed:synth_engine_v2::voice::VoiceNoiseSeed::new(42),burst:synth_engine_v2::quantities::NormalizedValue::new(0.1).unwrap(),gate_len:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap()}} => IrNodeKind::RandomGates{..},
    IrNodeKind::TuringMachine{settings:synth_engine_v2::voice::TuringMachineSettings{tempo:synth_engine_v2::tempo::Bpm::DEFAULT,mutation:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),range:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),scale:synth_engine_v2::voice::TuringScale::Chromatic,length:synth_engine_v2::voice::StepCount::new(16)}} => IrNodeKind::TuringMachine{..},
    IrNodeKind::GranularOsc{settings:synth_engine_v2::voice::GranularOscSettings{grain_size:synth_engine_v2::quantities::Milliseconds::new(50.0).unwrap(),density:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),position:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),pos_spread:synth_engine_v2::quantities::NormalizedValue::new(0.1).unwrap(),pitch_spread:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),pan_spread:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),freeze:false,window:synth_engine_v2::voice::GrainWindow::Hann,source:synth_engine_v2::voice::GrainSource::Saw,level:synth_engine_v2::quantities::Gain::new(1.0).unwrap(),glide_time:synth_engine_v2::quantities::Seconds::new(0.0).unwrap()}} => IrNodeKind::GranularOsc{..},
    IrNodeKind::VocalTract{settings:synth_engine_v2::voice::VocalTractSettings{tongue:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),constriction:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),lips:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),length:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),nasality:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),breathiness:synth_engine_v2::quantities::NormalizedValue::new(0.1).unwrap(),level:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap()}} => IrNodeKind::VocalTract{..},
    IrNodeKind::SpatialPanner{settings:synth_engine_v2::voice::SpatialPannerSettings{x:synth_engine_v2::controller::BipolarValue::new(0.0).unwrap(),y:synth_engine_v2::controller::BipolarValue::new(0.4).unwrap(),z:synth_engine_v2::controller::BipolarValue::new(0.0).unwrap(),diffusion:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),er_level:synth_engine_v2::quantities::NormalizedValue::new(0.4).unwrap(),direct_level:synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap(),absorption:synth_engine_v2::quantities::NormalizedValue::new(0.4).unwrap(),air_absorption:synth_engine_v2::quantities::NormalizedValue::new(0.1).unwrap(),distance:synth_engine_v2::quantities::NormalizedValue::new(1.0).unwrap()}} => IrNodeKind::SpatialPanner{..},
    IrNodeKind::Fof{settings:synth_engine_v2::voice::FofSettings{vowel:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),formant_shift:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),skirt:synth_engine_v2::quantities::NormalizedValue::new(0.3).unwrap(),bandwidth:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),breathiness:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),vibrato_rate:synth_engine_v2::quantities::Hertz::new(5.5).unwrap(),vibrato_depth:synth_engine_v2::quantities::PitchCents::new(0.0).unwrap(),unison_voices:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),unison_detune:synth_engine_v2::quantities::PitchCents::new(15.0).unwrap(),unison_spread:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),level:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap()}} => IrNodeKind::Fof{..},
    IrNodeKind::VoiceSynth{settings:synth_engine_v2::voice::VoiceSynthSettings{vowel:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),formant_shift:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),breathiness:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),open_quotient:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),tilt:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),vibrato_rate:synth_engine_v2::quantities::Hertz::new(5.5).unwrap(),vibrato_depth:synth_engine_v2::quantities::PitchCents::new(0.0).unwrap(),unison_voices:synth_engine_v2::quantities::NormalizedValue::new(0.0).unwrap(),unison_detune:synth_engine_v2::quantities::PitchCents::new(15.0).unwrap(),unison_spread:synth_engine_v2::quantities::NormalizedValue::new(0.7).unwrap(),level:synth_engine_v2::quantities::NormalizedValue::new(0.8).unwrap()}} => IrNodeKind::VoiceSynth{..},
    IrNodeKind::SidOscillator{settings:synth_engine_v2::voice::SidOscillatorSettings{noise_seed:synth_engine_v2::voice::SidNoiseSeed::DEFAULT,freq_reg:synth_engine_v2::voice::SidFrequencyRegister::DEFAULT,pw_reg:synth_engine_v2::voice::SidPulseWidthRegister::DEFAULT,seq_len:synth_engine_v2::voice::SidSequenceLength::DEFAULT,seq_rate:synth_engine_v2::voice::SidSequenceRate::DEFAULT,waveform_steps:[synth_engine_v2::voice::SidWaveformMask::DEFAULT;16],seq_freq_mask:synth_engine_v2::voice::SidFrequencyMask::DEFAULT,frequency_steps:[synth_engine_v2::voice::SidFrequencyRegister::DEFAULT;16],triangle:false,sawtooth:true,pulse:false,noise:false,track_pitch:true,test:false,ring_mod:false,hard_sync:false,model:synth_engine_v2::voice::SidModel::Mos6581,clock:synth_engine_v2::voice::SidClock::Pal,quality:synth_engine_v2::voice::SidQuality::Fast,dc_block:true,level:synth_engine_v2::quantities::Gain::new(1.0).unwrap(),glide_time:synth_engine_v2::quantities::Seconds::new(0.0).unwrap(),seq_loop:false}} => IrNodeKind::SidOscillator{..},
    IrNodeKind::Oscillator{settings:synth_engine_v2::voice::OscillatorSettings{waveform:synth_engine_v2::voice::OscillatorWaveform::Sawtooth,frequency:synth_engine_v2::quantities::Hertz::A4,detune:synth_engine_v2::quantities::PitchCents::ZERO,octave:synth_engine_v2::quantities::Semitones::ZERO,pulse_width:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),level:synth_engine_v2::quantities::Gain::UNITY,phase:synth_engine_v2::quantities::NormalizedValue::ZERO,fm_mode:synth_engine_v2::voice::OscillatorFmMode::Exponential,fm_amount:synth_engine_v2::controller::BipolarValue::MAX,unison_voices:synth_engine_v2::voice::OscillatorUnisonCount::ONE,unison_detune:synth_engine_v2::quantities::PitchCents::new(10.0).unwrap(),unison_spread:synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),unison_phase_random:synth_engine_v2::quantities::NormalizedValue::ZERO,cross_mod_amount:synth_engine_v2::quantities::NormalizedValue::ZERO,anti_alias:synth_engine_v2::voice::OscillatorAntiAlias::PolyBlep,glide_time:synth_engine_v2::quantities::Seconds::ZERO,seed:synth_engine_v2::voice::VoiceNoiseSeed::from_identity(1)}} => IrNodeKind::Oscillator{..},
    IrNodeKind::MultimodeFilter{settings:synth_engine_v2::voice::MultimodeFilterSettings{velocity_sensitivity:synth_engine_v2::quantities::NormalizedValue::ZERO,mode:synth_engine_v2::voice::FilterMode::Lowpass,model:synth_engine_v2::voice::FilterModel::Standard,cutoff:synth_engine_v2::quantities::Hertz::new(2400.0).unwrap(),resonance:synth_engine_v2::quantities::NormalizedValue::new(0.24).unwrap(),key_tracking:synth_engine_v2::quantities::NormalizedValue::ZERO,drive:synth_engine_v2::quantities::Gain::UNITY,envelope_amount:synth_engine_v2::controller::BipolarValue::ZERO,cutoff_mod:synth_engine_v2::controller::BipolarValue::ZERO,morph:synth_engine_v2::quantities::NormalizedValue::ZERO}} => IrNodeKind::MultimodeFilter{..},
    IrNodeKind::EnvelopeFollower {
        settings: synth_engine_v2::voice::EnvelopeFollowerSettings {
            attack: synth_engine_v2::quantities::Milliseconds::new(5.0).unwrap(),
            release: synth_engine_v2::quantities::Milliseconds::new(50.0).unwrap(),
            sensitivity: synth_engine_v2::quantities::NormalizedValue::new(0.5).unwrap(),
        },
    } => IrNodeKind::EnvelopeFollower { .. },
    IrNodeKind::MidSide { width: NormalizedValue::FULL, mid_gain: synth_engine_v2::quantities::Gain::UNITY, side_gain: synth_engine_v2::quantities::Gain::UNITY, rotation: synth_engine_v2::controller::BipolarValue::ZERO, mix: NormalizedValue::FULL } => IrNodeKind::MidSide { .. },
    IrNodeKind::TiltEq {
        tilt: synth_engine_v2::controller::BipolarValue::ZERO,
        center: CutoffFrequency::new(800.0).expect("positive"),
        mix: NormalizedValue::FULL,
    } => IrNodeKind::TiltEq { .. },
    IrNodeKind::HardClamp => IrNodeKind::HardClamp,
    IrNodeKind::Distortion {
        drive: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
        mix: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::Distortion { .. },
    IrNodeKind::HardClipDistortion {
        drive: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
        mix: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::HardClipDistortion { .. },
    IrNodeKind::TubeDistortion {
        drive: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
        mix: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::TubeDistortion { .. },
    IrNodeKind::FoldbackDistortion {
        drive: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
        mix: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::FoldbackDistortion { .. },
    IrNodeKind::BitcrushDistortion {
        drive: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
        mix: synth_engine_v2::quantities::NormalizedValue::FULL,
        bit_depth: synth_engine_v2::quantities::BitDepth::DEFAULT,
    } => IrNodeKind::BitcrushDistortion { .. },
    IrNodeKind::VariableDistortion {
        drive: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
        mix: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::VariableDistortion { .. },
    IrNodeKind::Delay {
        sync_division: None,
        mode: synth_engine_v2::inserts::DelayMode::Mono,
        time_left: synth_engine_v2::quantities::DelayTime::MIN,
        time_right: synth_engine_v2::quantities::DelayTime::MIN,
        feedback: synth_engine_v2::quantities::DelayFeedback::ZERO,
        mix: synth_engine_v2::quantities::NormalizedValue::ZERO,
        tone: synth_engine_v2::quantities::NormalizedValue::FULL,
    } => IrNodeKind::Delay { .. },
    IrNodeKind::Latency { frames: FrameCount::new(7) } => IrNodeKind::Latency { .. },
    IrNodeKind::Compressor { settings: synth_engine_v2::dynamics::CompressorSettings::default() } => IrNodeKind::Compressor { .. },
    IrNodeKind::Sampler {
        pitch_tracking: synth_engine_v2::sample::PitchTracking::Follow,
        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
        map: synth_engine_v2::sample::SampleMapRef::new(0),
        level: level(1.0),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedValue::FULL,
        start_offset: synth_engine_v2::quantities::NormalizedValue::ZERO,
        play_mode: synth_engine_v2::sample::PlayMode::Sustain,
        direction: synth_engine_v2::sample::PlayDirection::Forward,
    } => IrNodeKind::Sampler { .. },
    IrNodeKind::NoteSampler {
        pitch_tracking: synth_engine_v2::sample::PitchTracking::Follow,
        fine_tune: synth_engine_v2::quantities::Cents::ZERO,
        map: synth_engine_v2::sample::SampleMapRef::new(0),
        level: level(1.0),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedValue::FULL,
        start_offset: synth_engine_v2::quantities::NormalizedValue::ZERO,
        play_mode: synth_engine_v2::sample::PlayMode::Sustain,
        direction: synth_engine_v2::sample::PlayDirection::Forward,
    } => IrNodeKind::NoteSampler { .. },
    IrNodeKind::Envelope {
        attack: Seconds::new(0.01).expect("finite"),
        decay: Seconds::new(0.1).expect("finite"),
        sustain: NormalizedValue::new(0.7).expect("in range"),
        release: Seconds::new(0.2).expect("finite"),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedValue::FULL,
        shaping: synth_engine_v2::voice::EnvelopeShaping::LINEAR,
    } => IrNodeKind::Envelope { .. },
    IrNodeKind::AuxEnvelope {
        attack: Seconds::new(0.01).expect("finite"),
        decay: Seconds::new(0.1).expect("finite"),
        sustain: NormalizedValue::new(0.7).expect("in range"),
        release: Seconds::new(0.2).expect("finite"),
        velocity_sensitivity: synth_engine_v2::quantities::NormalizedValue::FULL,
        shaping: synth_engine_v2::voice::EnvelopeShaping::LINEAR,
    } => IrNodeKind::AuxEnvelope { .. },
    IrNodeKind::Filter {
        cutoff: CutoffFrequency::new(1_000.0).expect("positive"),
        resonance: Resonance::BUTTERWORTH,
    } => IrNodeKind::Filter { .. },
    IrNodeKind::Amplifier => IrNodeKind::Amplifier,
    IrNodeKind::Monitor => IrNodeKind::Monitor,
    IrNodeKind::Lfo {
        restart_on_assignment: false,
        waveform: synth_engine_v2::ir::LfoWaveform::Sine,
        rate: synth_engine_v2::quantities::Hertz::ONE,
        depth: NormalizedValue::FULL,
        phase_offset: synth_engine_v2::quantities::PhaseOffset::ZERO,
        polarity: synth_engine_v2::ir::LfoPolarity::Bipolar,
        tempo_sync: None,
        seed: None,
    } => IrNodeKind::Lfo { .. },
    IrNodeKind::FeedbackDelay => IrNodeKind::FeedbackDelay,
    IrNodeKind::VoiceAmplifier { level: synth_engine_v2::quantities::Amplitude::UNITY, pan: synth_engine_v2::controller::BipolarValue::ZERO, cv_bipolar: false } => IrNodeKind::VoiceAmplifier { .. },
    IrNodeKind::VoiceOutput { master: synth_engine_v2::quantities::NormalizedValue::FULL, pan: synth_engine_v2::controller::BipolarValue::ZERO, muted: false, limiting: synth_engine_v2::output::OutputLimiting::SoftKnee, dither: false } => IrNodeKind::VoiceOutput { .. },
    IrNodeKind::StereoVelocityScaler { sensitivity: synth_engine_v2::quantities::NormalizedValue::FULL } => IrNodeKind::StereoVelocityScaler { .. },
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
                | IrNodeKind::MasterGain { .. }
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
                | IrNodeKind::Reverb { .. }
                | IrNodeKind::Chorus { .. }
                | IrNodeKind::Eq { .. }
                | IrNodeKind::Limiter { .. }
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
                pan: synth_engine_v2::controller::BipolarValue::ZERO,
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
