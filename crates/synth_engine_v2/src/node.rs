//! The node registry: what a node kind declares, and which kernel runs it.
//!
//! [ADR-0004](../../plans/v2/decisions/ADR-0004-native-node-representation.md) selects a
//! **closed kernel registry dispatched through a prepared function table**, and this is
//! the table. Everything a node kind says about itself lives here — its ports, its
//! controls, the prepared data admission builds for it, and the kernel that renders it —
//! so that adding a node kind is a descriptor and a kernel rather than an edit to the
//! compiler, the arena, the validator, or the render loop.
//!
//! # The split, and which side of it this file is on
//!
//! This file runs **at admission only**. It allocates, it reads [`IrNodeKind`], and it
//! knows about the profile. [`kernels`] is the other side: the per-quantum work, scanned
//! by `tests/render_loop_purity.rs` together with the render loop, and holding nothing a
//! compiler would need. The registry below is the seam, and it is resolved once — the
//! renderer is handed function pointers and slots.

pub mod kernels;
pub(crate) mod metadata;
use metadata::DescriptorValues;

use crate::diagnostics::{CompileError, PreparationFault};
use crate::ir::{IrNodeKind, NodeId, ParameterId, SignalDomain, parameters};
use crate::plan::ControlRate;
use crate::quantities::{
    ChannelLayout, CutoffFrequency, NormalizedValue, Resonance, SampleRate, Seconds, SegmentFrames,
};
use crate::time::FrameCount;
use crate::validate::{PortDirection, PortSpec};
use kernels::{ControlIndex, Kernel, PreparedNode};

/// Which magnitude of a note payload a control is the destination of.
///
/// `SOUND-INV-021`: a note-on carries exactly two magnitudes beside its gate, and a node
/// **kind** declares which of its controls each one lands on. A producer names a node and
/// never a destination, so this is what lets a key reach an oscillator that is not the node
/// the note was sent to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteMagnitude {
    /// Original MIDI key, normalized by 127 for sample-positioned note tracking.
    KeyNumber,
    /// The key identity, resolved to a frequency through the node's prepared tuning.
    Pitch,
    /// The velocity, as the normalized magnitude it was validated as.
    Velocity,
    /// The note's edges through its expansion. An ordinary sampler receives them
    /// indirectly; an explicitly addressed NoteSampler uses the same trigger and
    /// suppresses a separate scalar gate (ADR-0026).
    Trigger,
    /// An occurrence's quantum-rate source, separate from sample-positioned magnitudes.
    Source(crate::controller::NoteSource),
}

impl std::fmt::Display for NoteMagnitude {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::KeyNumber => f.write_str("key number"),
            Self::Pitch => f.write_str("pitch"),
            Self::Velocity => f.write_str("velocity"),
            Self::Trigger => f.write_str("trigger"),
            Self::Source(source) => write!(f, "{source:?} source"),
        }
    }
}

/// The unit a parameter is stated in, and with it the domain its values may take.
///
/// `P05-S006`. A unit names the quantity, and the quantity's own newtype already states the
/// domain — so this carries no second range that could disagree with the type: a
/// [`Self::Hertz`] value is any finite number, negative included, because
/// [`crate::quantities::Hertz`] says a negative frequency runs the phase backwards;
/// a [`Self::NormalizedValue`] is `[0, 1]` because [`crate::quantities::NormalizedValue`]
/// refuses anything else. A narrower range than the type's would be a semantic change to
/// what the IR admits, which no declaration may make on its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ParameterUnit {
    /// A YAMS scalar knob, linear in its authored finite range.
    ScriptScalar(crate::script::ScriptRange),
    /// A bipolar normalized value in [-1, 1].
    BipolarValue,
    /// Cycles per second; any finite value, negative runs backwards.
    Hertz,
    /// A linear amplitude; any finite value, negative inverts.
    LinearAmplitude,
    /// A signed linear gain under `PhysicalLinearAdditive` (can be zero or negative).
    LinearGain,
    /// A level in `[0, 1]`.
    NormalizedValue,
    /// A gate: zero or below is released, above zero is held.
    ///
    /// The slot resolves a gate under [`ModulationLaw::ThresholdedBoolean`], so what a kernel
    /// reads is exactly zero or exactly one, and its own test — above zero — agrees with
    /// the law's threshold on every value the slot can hand it.
    Gate,
    /// A filter's quality factor; any finite value, and the kernel holds its coefficients
    /// where one is not above zero (`P07-S002`).
    QualityFactor,
    /// A duration in seconds; held at or above zero by the slot, since a segment cannot last
    /// a negative time (`P07-S002`).
    Seconds,
    /// A delay's feedback in `[0, 0.95]`, V1's own domain, held there by the slot so no write
    /// carries a loop to unity (`SOUND-INV-033`).
    DelayFeedback,
    /// A delay's time in `[0.001, 2]` seconds, V1's own domain, held there by the slot
    /// (`SOUND-INV-033`).
    DelayTime,
}

/// How long a parameter takes to reach a new resolved value — `SOUND-INV-024`'s
/// smoothing policy, declared per parameter.
///
/// ADR-0006 decides the ramp's shape and leaves its duration to the declaration. The policy
/// is `None` for a gate and for every `ControlRate::Sample` destination, whose timing
/// `SOUND-INV-016` owns; `a_sample_positioned_control_declares_no_smoothing` holds every
/// declaration to that. `VoiceAmplifier`'s `level` declares `Smoothing::Quantum`
/// (`P05-R001`, closed in ADR-0104 Stage 5); oscillator amplitudes, mix channel faders,
/// filter corner/quality, and envelope times/sustain remain `Smoothing::None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Smoothing {
    /// A step: the new value is read on its first frame.
    None,
    /// A linear segment over exactly one quantum, ADR-0006's de-zipper length.
    Quantum,
}

impl Smoothing {
    /// The segment length in frames.
    #[must_use]
    pub const fn frames(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Quantum => crate::time::QUANTUM_FRAMES,
        }
    }
}

/// How a parameter's layers combine into the one value a kernel reads.
///
/// [ADR-0007](../../../plans/v2/decisions/ADR-0007-parameter-modulation-laws.md)'s closed
/// set, stated by `SOUND-INV-023`. A declaration names exactly one per addressable
/// parameter; the parameter slot applies it in one place — `render::slot` — and a kernel
/// never composes. The arithmetic of each, over a resolved base `b` and a modulation sum
/// `m` in the law's own units, is the record's and lives on `ModulationLaw::resolve` in
/// that module; the identity `m` each law has — the sum an unmodulated slot holds — is
/// [`Self::identity`].
///
/// Not exhaustive by intention: adding a law is an amendment to the record with its
/// arithmetic stated, and every match over this enum is exhaustive so that the amendment
/// cannot be half made.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ModulationLaw {
    /// `clamp(b + m, 0, 1)`, `m` in normalized units.
    NormalizedAdditive,
    /// `clamp(b + m, −1, 1)`, `m` in bipolar units.
    BipolarAdditive,
    /// `b × 2^(m / 12)`, `b` in hertz and `m` in semitones. Pitch and cutoff, as V1
    /// computes them.
    SemitoneAdditive,
    /// `b × 10^(m / 20)`, `b` a linear amplitude and `m` in decibels.
    DecibelAdditive,
    /// `b + m` in the parameter's physical unit, then the type's clamp.
    PhysicalLinearAdditive,
    /// `b × m`, `m` a linear factor.
    MultiplicativeGain,
    /// `b + m ≥ 0.5`, resolved to exactly one or exactly zero. Only where the declaration
    /// explicitly supports it; a boolean without that support is [`Self::NotModulatable`].
    ThresholdedBoolean,
    /// A choice, a reference, or an unsupported boolean: the base is the value, and a write
    /// from any other layer is refused at admission — the compiler gives such a parameter
    /// no slot, so no event can address it.
    NotModulatable,
}

/// A modulation sum `m`, in the units of the law it is composed under.
///
/// Its own type rather than a bare `f32` because it is a persistent field of the parameter
/// slot, not an intermediate: a semitone offset and a decibel offset are both sums, and
/// neither is a parameter value. Finite by construction, so the one way composition can
/// leave the finite domain is a law's exponential of a finite sum, which the slot
/// saturates.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct ModulationSum(f32);

impl ModulationSum {
    /// A sum. Must be finite.
    pub fn new(sum: f32) -> Result<Self, crate::quantities::QuantityError> {
        if sum.is_finite() {
            Ok(Self(sum))
        } else {
            Err(crate::quantities::QuantityError::NotFinite {
                quantity: "ModulationSum",
                value: sum,
            })
        }
    }

    /// The raw sum, for the law's arithmetic.
    #[must_use]
    pub const fn as_f32(self) -> f32 {
        self.0
    }

    /// A per-note bend as the semitone law's modulation (`SOUND-INV-021`, ADR-0058 clause 5's
    /// expression). Infallible: a [`Cents`](crate::quantities::Cents) is finite and bounded.
    pub const fn from_bend(cents: crate::quantities::Cents) -> Self {
        Self(cents.as_semitones())
    }

    /// A sum computed in the loop from two finite sums: infinite only on overflow, held to
    /// the largest finite value rather than refused where nothing can refuse.
    pub(crate) fn saturating(sum: f32) -> Self {
        if sum.is_finite() {
            Self(sum)
        } else if sum.is_sign_negative() {
            Self(f32::MIN)
        } else {
            Self(f32::MAX)
        }
    }
}

impl ModulationLaw {
    /// The modulation sum under which the law resolves to its base: what an unmodulated
    /// slot holds, and what every modulator contributes when it contributes nothing.
    pub const fn identity(self) -> ModulationSum {
        match self {
            Self::MultiplicativeGain => ModulationSum(1.0),
            Self::NormalizedAdditive
            | Self::BipolarAdditive
            | Self::SemitoneAdditive
            | Self::DecibelAdditive
            | Self::PhysicalLinearAdditive
            | Self::ThresholdedBoolean
            | Self::NotModulatable => ModulationSum(0.0),
        }
    }

    /// Whether a layer other than the base may write the parameter at all.
    ///
    /// `false` only for [`Self::NotModulatable`], and the compiler reads it: a control whose
    /// law refuses every write gets no parameter slot, which is how "refused at admission"
    /// is spelled — an address that does not resolve, rather than an event that is ignored.
    #[must_use]
    pub const fn admits_writes(self) -> bool {
        !matches!(self, Self::NotModulatable)
    }

    /// The unit a modulation edge into a parameter under this law states its depth in, or
    /// `None` where no edge may reach it (`SOUND-INV-027`; ADR-0007 clause 5's "validation
    /// refuses an edge whose units do not match the target's law").
    #[must_use]
    pub const fn depth_unit(self) -> Option<crate::ir::ModulationUnit> {
        match self {
            Self::NormalizedAdditive => Some(crate::ir::ModulationUnit::Normalized),
            Self::BipolarAdditive => Some(crate::ir::ModulationUnit::Bipolar),
            Self::SemitoneAdditive => Some(crate::ir::ModulationUnit::Semitones),
            Self::DecibelAdditive => Some(crate::ir::ModulationUnit::Decibels),
            Self::PhysicalLinearAdditive => Some(crate::ir::ModulationUnit::Physical),
            Self::MultiplicativeGain => Some(crate::ir::ModulationUnit::Factor),
            Self::ThresholdedBoolean => Some(crate::ir::ModulationUnit::Boolean),
            Self::NotModulatable => None,
        }
    }
}

/// A parameter's resting value, carried in its own quantity type.
///
/// The value and its unit are one thing: a `Hertz` default is a [`crate::quantities::Hertz`]
/// and cannot be read as a level, which a bare `f32` beside a unit field could — an
/// independent review found that shape. The unit is derived from the variant, so the two
/// cannot disagree.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum ParameterDefault {
    /// A YAMS knob default validated against its authored range.
    ScriptScalar(crate::script::ScriptDefault),
    /// A bipolar normalized value.
    BipolarValue(crate::controller::BipolarValue),
    /// A frequency in hertz.
    Hertz(crate::quantities::Hertz),
    /// A linear amplitude.
    LinearAmplitude(crate::quantities::Amplitude),
    /// A signed linear gain.
    LinearGain(crate::quantities::Gain),
    /// A level in `[0, 1]`.
    NormalizedValue(crate::quantities::NormalizedValue),
    /// A gate value: zero or below released, above zero held.
    Gate(crate::quantities::ParameterValue),
    /// A filter's quality factor.
    QualityFactor(crate::quantities::Resonance),
    /// A duration in seconds.
    Seconds(crate::quantities::Seconds),
    /// A delay's feedback (`SOUND-INV-033`).
    DelayFeedback(crate::quantities::DelayFeedback),
    /// A delay's time (`SOUND-INV-033`).
    DelayTime(crate::quantities::DelayTime),
}

impl ParameterDefault {
    /// The unit this default is stated in, and so the parameter's domain.
    #[must_use]
    pub const fn unit(self) -> ParameterUnit {
        match self {
            Self::ScriptScalar(value) => ParameterUnit::ScriptScalar(value.range()),
            Self::BipolarValue(_) => ParameterUnit::BipolarValue,
            Self::Hertz(_) => ParameterUnit::Hertz,
            Self::LinearAmplitude(_) => ParameterUnit::LinearAmplitude,
            Self::LinearGain(_) => ParameterUnit::LinearGain,
            Self::NormalizedValue(_) => ParameterUnit::NormalizedValue,
            Self::Gate(_) => ParameterUnit::Gate,
            Self::QualityFactor(_) => ParameterUnit::QualityFactor,
            Self::Seconds(_) => ParameterUnit::Seconds,
            Self::DelayFeedback(_) => ParameterUnit::DelayFeedback,
            Self::DelayTime(_) => ParameterUnit::DelayTime,
        }
    }

    /// The value as the number it is, for a consumer that has already read the unit.
    #[must_use]
    pub fn as_f32(self) -> f32 {
        match self {
            Self::ScriptScalar(value) => value.value().as_f32(),
            Self::BipolarValue(value) => value.as_f32(),
            Self::Hertz(value) => value.as_f32(),
            Self::LinearAmplitude(value) => value.as_f32(),
            Self::LinearGain(value) => value.as_f32(),
            Self::NormalizedValue(value) => value.as_f32(),
            Self::Gate(value) => value.as_f32(),
            Self::QualityFactor(value) => value.as_f32(),
            Self::Seconds(value) => value.as_f32(),
            Self::DelayFeedback(value) => value.as_f32(),
            Self::DelayTime(value) => value.as_f32(),
        }
    }

    /// The value as a control write carries it. Infallible: each quantity type is finite by
    /// construction, and every widening is the type's own.
    pub const fn as_parameter_value(self) -> crate::quantities::ParameterValue {
        match self {
            Self::ScriptScalar(value) => value.value(),
            Self::BipolarValue(value) => crate::quantities::ParameterValue::from_bipolar(value),
            Self::Hertz(value) => crate::quantities::ParameterValue::from_frequency(value),
            Self::LinearAmplitude(value) => {
                crate::quantities::ParameterValue::from_amplitude(value)
            }
            Self::LinearGain(value) => crate::quantities::ParameterValue::from_gain(value),
            Self::NormalizedValue(value) => crate::quantities::ParameterValue::from_level(value),
            Self::Gate(value) => value,
            Self::QualityFactor(value) => crate::quantities::ParameterValue::from_resonance(value),
            Self::Seconds(value) => crate::quantities::ParameterValue::from_seconds(value),
            Self::DelayFeedback(value) => {
                crate::quantities::ParameterValue::from_delay_feedback(value)
            }
            Self::DelayTime(value) => crate::quantities::ParameterValue::from_delay_time(value),
        }
    }
}

/// What an observation tap carries.
///
/// `SOUND-INV-022`: a tap declares its data type; one quantum of that type per quantum is
/// its rate, and its cost follows from the tapped port's layout at compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TapData {
    /// The audio samples of the tapped output port, one quantum at a time.
    Audio,
}

/// One observation tap a node kind declares — `SOUND-INV-022`'s single source.
///
/// A tap names one of the kind's **output** ports; a tap not declared here does not exist,
/// and a declared one exists in every compiled plan that carries the kind, whether or not
/// anything subscribes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(crate) struct TapSpec {
    /// The output port whose signal the tap names.
    pub(crate) port: crate::ir::PortId,
    /// What it carries.
    pub(crate) data: TapData,
}

/// One control a node kind exposes, and the parameter identity that addresses it.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub(crate) struct ControlSpec<'a> {
    /// Whether a validated controller replacement may mask this parameter's override.
    pub(crate) controller: bool,
    /// What a caller names.
    pub(crate) parameter: ParameterId,
    /// What discovery calls it. Unique within its kind; a test holds it to that.
    pub(crate) name: &'a str,
    /// The value discovery presents when nothing has been authored, in its own quantity
    /// type, which also states the unit and so the domain.
    ///
    /// Dynamic Script descriptors carry the installed initial value here for
    /// execution; public installed discovery keeps its source declaration separate.
    /// For static native declarations this is not what the IR uses — every IR
    /// field is authored — and not what the lowerer uses,
    /// which takes V1's own descriptor default for a key V1 omits. It is the declaration's
    /// statement of the kind's resting value, which is also what its state starts at where
    /// the state has a resting value at all: a gate released, a velocity full.
    pub(crate) default: ParameterDefault,
    /// How its layers combine — `SOUND-INV-023`'s one law per parameter.
    ///
    /// Beside the default because the two state the parameter's domain together: the
    /// default's type is the unit the law's base is in, and the law's `m` is in the units
    /// the record pairs with it. `a_declared_control_pairs_its_law_with_its_unit` holds the
    /// pairing, so a law whose arithmetic is meaningless for the unit — a semitone offset on
    /// a level — cannot be declared by mistake.
    pub(crate) law: ModulationLaw,
    /// How long it takes to reach a new resolved value — `SOUND-INV-024`'s policy.
    pub(crate) smoothing: Smoothing,
    /// What the node's state calls it.
    pub(crate) control: ControlIndex,
    /// When moving it takes effect, per ADR-0001 clause 14.
    ///
    /// Declared by the kind rather than chosen by the caller: the clause splits on the
    /// *effect*, so a gate is sample-positioned whichever payload addressed it.
    pub(crate) rate: ControlRate,
    /// Which note magnitude this control is the destination of, where it is one.
    ///
    /// Pitch, velocity and trigger destinations are sample-positioned (`SOUND-INV-021`).
    /// A `Source` is instead the note's quantum-rate modulation source (`P07-S004`), sampled
    /// at the next boundary. The declaration test holds each category to its own rate.
    pub(crate) magnitude: Option<NoteMagnitude>,
}

impl<'a> ControlSpec<'a> {
    /// Discovery and installed interfaces project the same admitted declaration.
    pub(crate) const fn description(self) -> ParameterDescription<'a> {
        ParameterDescription {
            controller: self.controller,
            id: self.parameter,
            name: self.name,
            unit: self.default.unit(),
            default: self.default,
            law: self.law,
            smoothing: self.smoothing,
            rate: self.rate,
            magnitude: self.magnitude,
        }
    }
}

/// Everything the compiler needs to know about a node kind.
///
/// Read at admission and nowhere else: the plan carries the kernel pointer and the
/// prepared data, and the render loop carries neither this nor the kind it came from.
#[derive(Debug, Clone)]
#[must_use]
pub(crate) struct NodeDescriptor<'a> {
    /// The kernel that renders it.
    pub(crate) kernel: Kernel,
    /// The ports it declares, given the stream the plan renders into.
    pub(crate) ports: DescriptorValues<'a, PortSpec>,
    /// The controls a parameter event can move.
    pub(crate) controls: DescriptorValues<'a, ControlSpec<'a>>,
    /// Whether writing its output over its first input changes its result.
    ///
    /// ADR-0005 clause 5's *first* condition. The arena's second condition — that the
    /// input is not read again — is not a property of the node and stays there.
    pub(crate) in_place_safe: bool,
    /// The control a note edge moves, where the kind can be played at all.
    ///
    /// `None` for every kind that is not playable, which is what makes
    /// [`crate::plan::CompiledPlan::resolve_note`] able to refuse a node a caller cannot
    /// send a note to instead of accepting an event that would do nothing.
    pub(crate) note_control: Option<ControlIndex>,
}

/// An amplifier's control port, which is its second input.
pub const AMPLIFIER_CONTROL: crate::ir::PortId = crate::ir::PortId::new(1);
/// The stereo left audio input port on a [`VOICE_AMPLIFIER`].
pub const AMPLIFIER_IN_L: crate::ir::PortId = crate::ir::PortId::new(2);
/// The stereo right audio input port on a [`VOICE_AMPLIFIER`].
pub const AMPLIFIER_IN_R: crate::ir::PortId = crate::ir::PortId::new(3);
/// Pre-evaluated input-slice indices bound to the named amplifier ports above so hot
/// kernels address ports symbolically without calling cold accessors.
pub(crate) const AMPLIFIER_CONTROL_INDEX: usize = AMPLIFIER_CONTROL.as_raw() as usize;
pub(crate) const AMPLIFIER_IN_L_INDEX: usize = AMPLIFIER_IN_L.as_raw() as usize;
pub(crate) const AMPLIFIER_IN_R_INDEX: usize = AMPLIFIER_IN_R.as_raw() as usize;
/// A sampler's left-channel auxiliary audio output port (`out_l`).
pub const SAMPLER_OUT_L: crate::ir::PortId = crate::ir::PortId::new(1);
/// A sampler's right-channel auxiliary audio output port (`out_r`).
pub const SAMPLER_OUT_R: crate::ir::PortId = crate::ir::PortId::new(2);

/// The audio output every source declares.
const AUDIO_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::FIRST,
    PortDirection::Output,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);

/// The audio output every source declares, for the arms not yet moved to a declaration.
const fn audio_out() -> PortSpec {
    AUDIO_OUT
}

/// A declared kind's preparation: its prepared record from its IR fields and the rate.
pub(crate) type PrepareFn =
    fn(NodeId, IrNodeKind, &mut PrepareContext<'_>) -> Result<PreparedNode, CompileError>;

/// What a kind's prepared data is built against: the stream's rate, and the plan's tables
/// for the kinds that reference one (ADR-0026).
///
/// A prepare function takes this rather than the rate alone because a sampler's prepared
/// record names a **plan** slot for its sample, and only admission knows which slot the
/// IR's reference resolved to once the table was deduplicated.
pub(crate) struct PrepareContext<'a> {
    /// The stream's base sample rate.
    pub(crate) base_rate: SampleRate,
    /// The effective sample rate of this node's processing scope.
    pub(crate) rate: SampleRate,
    /// The IR, for the sample maps and samples a sampler's zone names.
    pub(crate) ir: &'a crate::ir::GraphIr,
    /// The plan slot each IR sample reference resolved to, by reference index; `None` for
    /// a sample no sampler reaches, which the plan does not prepare.
    pub(crate) samples: &'a [Option<crate::plan::SampleSlot>],
    pub(crate) plan: crate::plan::PlanId,
    pub(crate) tuning: Option<&'a crate::tuning::PreparedTuning>,
    pub(crate) sampler_maps: &'a mut Vec<crate::sample::prepared::PreparedSamplerMap>,
    pub(crate) sampler_preparation: &'a mut dyn crate::sample::preparation::SamplerPreparation,
}

/// What a declaration answers when handed a kind that is not its own.
fn declared_for_another_kind(node: NodeId) -> CompileError {
    CompileError::DeclaredForAnotherKind { node }
}

/// A frame as a fraction of a second, so a frequency becomes a phase step by one
/// multiply instead of a divide per quantum.
fn seconds_per_frame(rate: SampleRate) -> f64 {
    1.0 / f64::from(rate.as_f32())
}

/// Resolve the scope-level instrument pitch glide duration for `node` (zero when unset).
fn scope_glide_for_node(node: NodeId, ctx: &PrepareContext<'_>) -> crate::quantities::Seconds {
    ctx.ir
        .scope_of(node)
        .map_or(crate::quantities::Seconds::ZERO, |scope| {
            ctx.ir.scope_glide(scope)
        })
}

/// Prepare a per-sample log2-frequency one-pole glide decay factor for `glide_time`.
///
/// `Seconds` guarantees a finite non-negative duration at construction.
fn prepare_pitch_glide(
    node: NodeId,
    glide_time: crate::quantities::Seconds,
    rate: SampleRate,
) -> Result<crate::voice::PreparedPitchGlide, CompileError> {
    let seconds = glide_time.as_f32();
    if seconds == 0.0 {
        return Ok(crate::voice::PreparedPitchGlide::SNAP);
    }
    let tau_samples = f64::from(seconds) * f64::from(rate.as_f32());
    let decay = if tau_samples.is_finite() && tau_samples > 0.0 {
        (-1.0 / tau_samples).exp().clamp(0.0, 1.0)
    } else {
        1.0
    };
    crate::voice::PreparedPitchGlide::try_from_decay(decay)
        .ok_or_else(|| insert_range(node, "glide_time"))
}

/// Prepare pitch glide for an oscillator: a positive per-oscillator `glide_time`
/// overrides the scope's instrument glide; `0.0` inherits the scope glide.
fn prepare_oscillator_glide(
    node: NodeId,
    osc_glide: crate::quantities::Seconds,
    ctx: &PrepareContext<'_>,
) -> Result<crate::voice::PreparedPitchGlide, CompileError> {
    let effective = if osc_glide.as_f32() > 0.0 {
        osc_glide
    } else {
        scope_glide_for_node(node, ctx)
    };
    prepare_pitch_glide(node, effective, ctx.rate)
}

fn prepare_silence(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Silence = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Silence)
}

fn prepare_constant(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Constant { level } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Constant { level })
}

fn prepare_controlconstant(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ControlConstant { value } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::ControlConstant { value })
}

fn prepare_transportclock(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::TransportClock {
        source,
        tempo,
        bar_beats,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::TransportClock {
        source,
        fallback_bpm: tempo.as_f64(),
        sample_rate: ctx.rate.as_f32(),
        bar_beats: bar_beats.as_f64(),
    })
}

fn prepare_impulse(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Impulse { position } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Impulse { position })
}

fn prepare_sine(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let rate = ctx.rate;
    let IrNodeKind::Sine {
        frequency,
        amplitude,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Sine {
        seconds_per_frame: seconds_per_frame(rate),
        frequency,
        amplitude,
    })
}

fn prepare_saw(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let rate = ctx.rate;
    let IrNodeKind::Saw {
        frequency,
        amplitude,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Saw {
        seconds_per_frame: seconds_per_frame(rate),
        frequency,
        amplitude,
    })
}

fn prepare_lfo(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Lfo {
        restart_on_assignment,
        waveform,
        rate,
        depth,
        phase_offset,
        polarity,
        tempo_sync,
        seed,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    let spf = seconds_per_frame(ctx.rate);
    let (synced_cycles_per_frame, sync_division) = if let Some(sync) = tempo_sync {
        let division = sync.division().as_f64();
        let hz = (sync.tempo().as_f64() / 60.0) / division;
        let step = hz * spf;
        if !hz.is_finite() || !step.is_finite() || step <= 0.0 {
            return Err(CompileError::NodeNotPreparable {
                node,
                fault: PreparationFault::LfoSyncRateUnrepresentable {
                    tempo: sync.tempo(),
                    division: sync.division(),
                },
            });
        }
        (Some(step), Some(division))
    } else {
        (None, None)
    };
    Ok(PreparedNode::Lfo {
        assignment_scope: ctx
            .ir
            .scope_of(node)
            .filter(|scope| restart_on_assignment && scope.is_voice()),
        retrigger_enabled: restart_on_assignment,
        seconds_per_frame: spf,
        sample_rate: ctx.rate.as_f32(),
        synced_cycles_per_frame,
        sync_division,
        waveform,
        polarity,
        phase_offset: f64::from(phase_offset.as_f32()),
        rate,
        depth,
        seed,
    })
}

fn prepare_gain(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Gain { factor } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Gain { factor })
}

fn prepare_amplifier(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Amplifier = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Amplifier)
}

/// The monitor, declared once — `P05-S008`. A pass-through with one declared tap on its
/// output: `SOUND-INV-022`'s single source of tap capability. Nothing prepared, nothing
/// kept, and in-place safe because its output is its input.
pub(crate) static MONITOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Monitor,
    name: "monitor",
    kernel: kernels::MONITOR,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[TapSpec {
        port: crate::ir::PortId::FIRST,
        data: TapData::Audio,
    }],
    prepare: prepare_monitor,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

fn prepare_monitor(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Monitor = kind else {
        return Err(declared_for_another_kind(node));
    };
    // The copy record: a monitor carries nothing of its own, and its kernel reads none.
    Ok(PreparedNode::Copy)
}

fn prepare_filter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let rate = ctx.rate;
    let IrNodeKind::Filter { cutoff, resonance } = kind else {
        return Err(declared_for_another_kind(node));
    };
    low_pass(node, cutoff, resonance, rate)
}

fn validate_envelope_durations(
    node: NodeId,
    attack: Seconds,
    decay: Seconds,
    release: Seconds,
    shaping: crate::voice::EnvelopeShaping,
    rate: SampleRate,
) -> Result<(), CompileError> {
    // `EnvelopeTimeScale::new` already enforces finite `> 0.0` at construction.
    // Each authored segment (after `time_scale`, ADR-0105) has to be a frame count the
    // counter holds, which is where a plan is refused rather than given a segment that
    // never advances. The frames themselves are derived by the kernel where a segment
    // starts, from the duration its slot holds at that frame (`P07-S002`), by the same
    // arithmetic.
    for duration in [attack, decay, release] {
        if frames_in_scaled(duration, shaping.time_scale, rate).is_none() {
            return Err(CompileError::NodeNotPreparable {
                node,
                fault: PreparationFault::SegmentTooLong {
                    duration,
                    limit: u32::MAX,
                },
            });
        }
    }
    Ok(())
}

fn prepare_envelope(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let rate = ctx.rate;
    let IrNodeKind::Envelope {
        attack,
        decay,
        sustain,
        release,
        velocity_sensitivity,
        shaping,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    validate_envelope_durations(node, attack, decay, release, shaping, rate)?;
    Ok(PreparedNode::Envelope {
        attack,
        decay,
        release,
        sustain,
        velocity_sensitivity,
        shaping,
        rate: f64::from(rate.as_f32()),
    })
}

fn prepare_auxenvelope(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let rate = ctx.rate;
    let IrNodeKind::AuxEnvelope {
        attack,
        decay,
        sustain,
        release,
        velocity_sensitivity,
        shaping,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    validate_envelope_durations(node, attack, decay, release, shaping, rate)?;
    Ok(PreparedNode::AuxEnvelope {
        attack,
        decay,
        release,
        sustain,
        velocity_sensitivity,
        shaping,
        rate: f64::from(rate.as_f32()),
    })
}

/// Prepare a velocity scaler: its sensitivity, as authored (ADR-0059).
fn prepare_velocityscaler(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VelocityScaler { sensitivity } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::VelocityScaler { sensitivity })
}

/// Prepare a mix channel: its fader, pan and mute, as authored (`SOUND-INV-031`).
fn prepare_channel(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Channel { fader, pan, muted } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Channel { fader, pan, muted })
}

/// Prepare an explicit sum: nothing, the compiler sums its cables (`SOUND-INV-031`).
fn prepare_mix(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Mix = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Mix)
}

fn prepare_monosum(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::MonoSum = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Mix)
}

fn prepare_controlsum(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ControlSum = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Mix)
}

/// Prepare a balance stage: its level, pan and mute, as authored (`SOUND-INV-032`).
fn prepare_balance(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Balance { level, pan, muted } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Balance { level, pan, muted })
}

/// Prepare a trim: its level, as authored (`SOUND-INV-032`).
fn prepare_trim(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Trim { level } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Trim { level })
}

/// Prepare a master gain stage: linear-additive modulation clamped to `[0, 2]`.
fn prepare_mastergain(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::MasterGain { level } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::MasterGain { level })
}

/// Prepare a send: its level and mute, as authored (`SOUND-INV-034`).
fn prepare_send(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Send { level, muted } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Send { level, muted })
}

/// Prepare a post-fader send: the channel's fader, pan and mute and its own level, as
/// authored (`SOUND-INV-034`).
fn prepare_postfadersend(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::PostFaderSend {
        fader,
        pan,
        muted,
        level,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::PostFaderSend {
        fader,
        pan,
        muted,
        level,
    })
}

/// Prepare a soft clipper: nothing, its law has no parameter (`SOUND-INV-032`).
fn prepare_softclip(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::SoftClip = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::SoftClip)
}

/// Prepare a hard clamp: nothing, its bounds are full scale (`SOUND-INV-032`).
fn prepare_hardclamp(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::HardClamp = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::HardClamp)
}

/// Prepare a distortion: its three authored levels and the rate its tone corner is derived at
/// (`SOUND-INV-033`).
fn prepare_distortion(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Distortion { drive, tone, mix } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Distortion {
        drive,
        tone,
        mix,
        rate: ctx.rate.as_f32(),
    })
}

fn prepare_hardclipdistortion(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::HardClipDistortion { drive, tone, mix } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::HardClipDistortion {
        drive,
        tone,
        mix,
        rate: ctx.rate.as_f32(),
    })
}

fn prepare_tubedistortion(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::TubeDistortion { drive, tone, mix } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::TubeDistortion {
        drive,
        tone,
        mix,
        rate: ctx.rate.as_f32(),
    })
}

fn prepare_foldbackdistortion(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::FoldbackDistortion { drive, tone, mix } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::FoldbackDistortion {
        drive,
        tone,
        mix,
        rate: ctx.rate.as_f32(),
    })
}

fn prepare_bitcrushdistortion(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::BitcrushDistortion {
        drive,
        tone,
        mix,
        bit_depth,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::BitcrushDistortion {
        drive,
        tone,
        mix,
        rate: ctx.rate.as_f32(),
        bit_depth,
        levels: 2.0_f32.powf(bit_depth.as_f32().max(1.0)),
    })
}

fn prepare_variabledistortion(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VariableDistortion { drive, tone, mix } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::VariableDistortion {
        drive,
        tone,
        mix,
        rate: ctx.rate.as_f32(),
    })
}

/// Prepare a delay: its five authored values, the rate, and the line length V1 keeps per side
/// (`SOUND-INV-033`). Nothing to refuse: the feedback and the times arrive in their own
/// types, whose domains are V1's, and the slot holds every later write to the same.
fn prepare_delay(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Delay {
        mode,
        sync_division,
        time_left,
        time_right,
        feedback,
        mix,
        tone,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    if sync_division.is_some()
        && ctx
            .ir
            .declarations()
            .delay_clock
            .as_deref()
            .is_none_or(|clock| clock.sample_rate() != ctx.rate)
    {
        return Err(insert_range(node, "delay tempo map"));
    }
    Ok(PreparedNode::Delay {
        mode,
        sync_division,
        time_left,
        time_right,
        feedback,
        mix,
        tone,
        rate: ctx.rate.as_f32(),
        line: delay_line_frames(ctx.rate),
    })
}

/// The frames V1 keeps per delay side: `2 s` at the rate, truncated as V1 truncates it.
///
/// V1's own expression, `(MAX_DELAY_SECONDS * rate) as usize`, so a fractional-frame delay
/// wraps at the same index on both engines. `as` because V1's is: the value is at most
/// `2 × 192 000`, which every index type holds.
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "V1's own truncation, on a value bounded by the accepted sample rates"
)]
pub(crate) fn delay_line_frames(rate: SampleRate) -> usize {
    (kernels::MAX_DELAY_SECONDS * rate.as_f32()) as usize
}

/// Prepare a latency: its frames as the line's length, in this platform's index type
/// (`SOUND-INV-035`).
fn prepare_latency(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Latency { frames } = kind else {
        return Err(declared_for_another_kind(node));
    };
    let Some(frames) = frames.as_usize() else {
        return Err(CompileError::LatencyUnrepresentable { node, frames });
    };
    Ok(PreparedNode::Latency { frames })
}

/// A latency's timing (`SOUND-INV-035`): the authored frames as its latency — the lookahead
/// every path through it carries — as its tail, since its output outlasts its input by
/// exactly that, and as its history, the line the renderer keeps for it.
fn timing_latency(kind: IrNodeKind, _: SampleRate) -> NodeTiming {
    let IrNodeKind::Latency { frames } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        latency: frames,
        tail: Some(frames),
        history: frames,
    }
}

/// A distortion's timing (`SOUND-INV-033`): no latency, no history, and a tail of the
/// frames its tone filter takes to decay by 60 dB at the authored tone — the one state it
/// keeps, a one-pole whose coefficient is `e^(−2π f / rate)` for `f = 200 + tone² × 15000`.
fn timing_distortion(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Distortion { tone, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let p = f64::from(kernels::distortion_tone_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(p))),
        history: FrameCount::ZERO,
    }
}

fn timing_hardclipdistortion(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::HardClipDistortion { tone, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let p = f64::from(kernels::distortion_tone_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(p))),
        history: FrameCount::ZERO,
    }
}

fn timing_tubedistortion(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::TubeDistortion { tone, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let p = f64::from(kernels::distortion_tone_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(p))),
        history: FrameCount::ZERO,
    }
}

fn timing_foldbackdistortion(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::FoldbackDistortion { tone, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let p = f64::from(kernels::distortion_tone_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(p))),
        history: FrameCount::ZERO,
    }
}

fn timing_bitcrushdistortion(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::BitcrushDistortion { tone, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let p = f64::from(kernels::distortion_tone_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(p))),
        history: FrameCount::ZERO,
    }
}

fn timing_variabledistortion(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::VariableDistortion { tone, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let p = f64::from(kernels::distortion_tone_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(p))),
        history: FrameCount::ZERO,
    }
}

/// A delay's timing (`SOUND-INV-033`): no latency, a history of one line, and a tail of the
/// frames its loop takes to decay by 60 dB at the authored values.
///
/// The rule is V2's own and it is stated so a test can falsify it. After the input stops
/// the loop is `y = tanh(feedback × s)`, `s = (1 − p) × d + p × s'` per side and `d` a
/// two-tap read of `y` a side's time ago, averaged over the sides; `tanh` and the two-tap
/// read are magnitude contractions and the one-pole a convex combination, so the loop is
/// majorised by the positive linear system with those coefficients, whose slowest mode is
/// the real `r` in `(p, 1)` solving `feedback × (1 − p) / (1 − p / r) × (r^−L + r^−R) / 2 = 1`
/// for the two sides' delays `L` and `R` in frames — found by bisection, since the left side
/// falls from above one at `r → p` to `feedback` below one at `r → 1`. That root lies above
/// `p`, so the filter's own decay is inside the mode's and needs no term of its own. The
/// mode alone is not the whole transient, so the tail adds one traversal of the longer side:
/// `ln 1000 / −ln r + max(L, R)`. **Checked, not proved tight**:
/// `a_delay_decays_below_60_db_within_its_declared_tail` renders the loop from an impulse
/// and from sustained input at the corpus's values, at a short dark loop where the filter's
/// memory outlasts a traversal, and at V1's feedback ceiling; a mutation run showed the
/// traversal term needed at those points and a filter-decay term not. The naive count of
/// repeats, `⌈ln 1000 / −ln feedback⌉ × delay`, was falsified at the short dark loop by an
/// independent read before this rule was written.
fn timing_delay(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Delay {
        mode,
        time_left,
        time_right,
        feedback,
        tone,
        ..
    } = kind
    else {
        return NodeTiming::UNDECLARED;
    };
    let line = delay_line_frames(rate);
    let frames_of = |time: crate::quantities::DelayTime| {
        // The kernel's own clamp, in the kernel's own arithmetic, then the frames the read
        // reaches back: the two taps sit at the floor and the frame before.
        let frames = (time.as_f32() * rate.as_f32()).min(line.saturating_sub(1) as f32);
        f64::from(frames).ceil().max(1.0)
    };
    let (left, right) = if matches!(
        kind,
        IrNodeKind::Delay {
            sync_division: Some(_),
            ..
        }
    ) {
        (line as f64, line as f64)
    } else {
        (frames_of(time_left), frames_of(time_right))
    };
    let p = f64::from(kernels::delay_high_cut_coefficient(
        tone.as_f32(),
        rate.as_f32(),
    ));
    let feedback = f64::from(feedback.as_f32());
    let mode = if mode == crate::inserts::DelayMode::Mono {
        delay_loop_mode(feedback, p, left, right)
    } else {
        // Bound both independent returns, and either leg of a cross-feedback loop.
        delay_loop_mode(feedback, p, left.max(right), left.max(right))
    };
    let asymptotic = if mode <= 0.0 {
        0.0
    } else {
        (1_000.0_f64.ln() / -mode.ln()).ceil()
    };
    let transient = left.max(right);
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a ceiling of a finite positive count, held to u64 by the clamp"
    )]
    let tail = (asymptotic + transient).clamp(0.0, 1e15) as u64;
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(tail)),
        history: FrameCount::new(line as u64),
    }
}

/// The slowest decay per frame of a delay loop's majorant, or zero where the loop has no
/// feedback and its output is the one repeat.
///
/// Bisection over `(p, 1)` on `g(r) = feedback × (1 − p) / (1 − p / r) × (r^−L + r^−R) / 2`,
/// which exceeds one as `r` approaches `p` from above and equals `feedback` at one; sixty
/// halvings of the interval place `r` within `2^−60`, far below what a frame count reads.
fn delay_loop_mode(feedback: f64, p: f64, left: f64, right: f64) -> f64 {
    if feedback <= 0.0 {
        return 0.0;
    }
    let g = |r: f64| {
        let filter = (1.0 - p) / (1.0 - p / r);
        feedback * filter * (r.powf(-left) + r.powf(-right)) / 2.0
    };
    let (mut low, mut high) = (p.max(0.0), 1.0_f64);
    for _ in 0..60 {
        let mid = (low + high) / 2.0;
        if mid <= low || mid >= high {
            break;
        }
        if g(mid) > 1.0 {
            low = mid;
        } else {
            high = mid;
        }
    }
    high
}

/// Prepare a singleton or explicit FirstMatch map after validating its admission policy.
/// Root frequency is resolved through this node's scope tuning off the audio thread.
fn prepare_sampler(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let (IrNodeKind::Sampler {
        map,
        level,
        velocity_sensitivity,
        start_offset,
        play_mode,
        direction,
        pitch_tracking,
        fine_tune,
    }
    | IrNodeKind::NoteSampler {
        map,
        level,
        velocity_sensitivity,
        start_offset,
        play_mode,
        direction,
        pitch_tracking,
        fine_tune,
    }) = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    let Some(map) = ctx.ir.map_of(map) else {
        return Err(CompileError::NodeNotPreparable {
            node,
            fault: PreparationFault::SampleMapMissing { map },
        });
    };
    let zones = map.zones();
    let selection = map.selection_policy() == crate::sample::SampleSelectionPolicy::FirstMatch;
    let fault = |message: &'static str| CompileError::SamplerSelection { node, message };
    if !selection && zones.len() != 1 {
        return Err(CompileError::MapBeyondOneZone {
            node,
            zones: zones.len(),
        });
    }
    if zones.is_empty() {
        return Err(fault("an empty map has no playable zone"));
    }
    if selection {
        let islands = ctx.ir.note_islands();
        let island = islands.get(&node);
        let playable = ctx.ir.nodes().iter().any(|candidate| {
            islands.get(&candidate.id()) == island
                && declaration(candidate.kind()).is_some_and(|kind| kind.note_control.is_some())
        });
        if !ctx
            .ir
            .declarations()
            .note_producers
            .iter()
            .any(|producer| producer.simultaneous_notes.get() > 0)
            || !ctx
                .ir
                .scope_of(node)
                .is_some_and(crate::ir::ExecutionScope::is_voice)
            || !playable
            || ctx.tuning.is_none()
        {
            return Err(fault(
                "FirstMatch requires an allocator-backed playable voice island and scope tuning",
            ));
        }
    }
    let mut resolved = Vec::new();
    ctx.sampler_preparation
        .reserve_zones(node, &mut resolved, zones.len())
        .map_err(|_error| fault("resolved-zone allocation failed"))?;
    if resolved.capacity() != zones.len() {
        return Err(fault("zone reservation exceeds preflight layout"));
    }
    let instrument_rate = ctx
        .ir
        .scope_of(node)
        .map_or(crate::oversampling::InstrumentRate::Base, |scope| {
            ctx.ir.scope_rate(scope)
        });
    for zone in zones {
        let Some(sample) = ctx.samples.get(zone.sample().index()).copied().flatten() else {
            return Err(CompileError::NodeNotPreparable {
                node,
                fault: PreparationFault::SampleMissing {
                    sample: zone.sample(),
                },
            });
        };
        if let Some(audio) = ctx.ir.samples().get(zone.sample().index())
            && audio.rate().as_f32() * f32::from(instrument_rate.multiplier()) != ctx.rate.as_f32()
        {
            return Err(CompileError::NodeNotPreparable {
                node,
                fault: PreparationFault::SampleRateMismatch {
                    sample: zone.sample(),
                    recorded: audio.rate(),
                    stream: ctx.rate,
                },
            });
        }
        if play_mode == crate::sample::PlayMode::Loop && zone.loop_region().is_none() {
            return Err(CompileError::NodeNotPreparable {
                node,
                fault: PreparationFault::LoopWithoutRegion,
            });
        }
        let root = ctx.tuning.map_or(crate::quantities::Hertz::ZERO, |tuning| {
            tuning.frequency_of(zone.root())
        });
        resolved.push(
            crate::sample::prepared::PreparedSamplerZone::prepare_with_offset(
                sample, zone, root, fine_tune,
            ),
        );
    }
    let prepared_map = if selection {
        ctx.sampler_preparation
            .first_match(node, resolved.into_boxed_slice(), map)
            .map_err(|error| fault(crate::sample::preparation::selection_message(&error)))?
    } else {
        crate::sample::prepared::PreparedSamplerMap::try_singleton(resolved.into_boxed_slice())
            .map_err(|_error| fault("singleton zone missing"))?
    };
    let map = crate::sample::prepared::SamplerMapSlot::new(ctx.plan, ctx.sampler_maps.len());
    ctx.sampler_maps.push(prepared_map);
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;

    Ok(if matches!(kind, IrNodeKind::NoteSampler { .. }) {
        PreparedNode::NoteSampler {
            pitch_tracking,
            map,
            level,
            velocity_sensitivity,
            start_offset,
            play_mode,
            direction,
            glide,
        }
    } else {
        PreparedNode::Sampler {
            pitch_tracking,
            map,
            level,
            velocity_sensitivity,
            start_offset,
            play_mode,
            direction,
            glide,
        }
    })
}

/// A node kind's stable identity, for discovery and for anything that persists a choice.
///
/// Distinct from the kind's display name, which may be renamed, and from [`IrNodeKind`],
/// which carries a node's authored values. An independent review found discovery exposing
/// only the label, so that renaming `"low-pass filter"` would have changed its identity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum NodeKindId {
    /// A control-rate YAMS program with a program-specific interface.
    Script,
    /// A per-sample YAMS program with a program-specific interface.
    AudioScript,
    NoteScript,
    /// Mod wheel source.
    ModWheel,
    /// Aftertouch source.
    Aftertouch,
    /// Pitch bend source.
    PitchBend,
    /// Midi cc source.
    MidiCc,
    /// Note velocity source.
    Velocity,
    /// Note number source.
    NoteNumber,
    /// Polyphonic pressure source.
    PolyPressure,
    /// Release velocity source.
    ReleaseVelocity,

    /// A pass-through with a declared observation tap on its output.
    Monitor,
    /// Zeros.
    Silence,
    /// A constant level.
    Constant,
    /// A constant control-domain level.
    ControlConstant,
    /// A transport-derived control signal.
    TransportClock,
    /// One click at a plan position.
    Impulse,
    /// A sine.
    Sine,
    /// A band-limited sawtooth.
    Saw,
    /// A fixed gain.
    Gain,
    /// V1's voice-output velocity stage (ADR-0059).
    VelocityScaler,
    /// Stereo velocity stage.
    StereoVelocityScaler,
    /// V1 mono amplifier output.
    VoiceAmplifier,
    /// V1 terminating stereo stage.
    VoiceOutput,
    /// Stereo observation point.
    StereoMonitor,
    /// A mix channel: fader, pan and mute over one stereo signal (`SOUND-INV-031`).
    Channel,
    /// An explicit stereo sum whose input declares fan-in (`SOUND-INV-031`).
    Mix,
    /// A one-zone sampler on the prepared map/zone contract (ADR-0026).
    Sampler,
    /// A sampler explicitly addressed by note events.
    NoteSampler,
    /// A balance stage: level, balance pan and mute over one stereo signal
    /// (`SOUND-INV-032`).
    Balance,
    /// A trim: one declared level over one stereo signal (`SOUND-INV-032`).
    Trim,
    /// A master gain stage with linear-additive modulation clamped to `[0, 2]`.
    MasterGain,
    /// A send: one declared level and a mute over one tapped stereo signal, into a bus
    /// (`SOUND-INV-034`).
    Send,
    /// V1's post-fader channel send: the channel's gain times the level, in V1's order
    /// (`SOUND-INV-034`).
    PostFaderSend,
    /// V1's channel-stage soft clipper, explicit (`SOUND-INV-032`).
    SoftClip,
    /// V1's output clamp as an explicit sink policy (`SOUND-INV-032`).
    HardClamp,
    /// Stereo Waveshaper insert.
    Waveshaper,
    /// Stereo Phaser insert.
    Phaser,
    /// Stereo Univibe insert.
    Univibe,
    /// Stereo Flanger insert.
    Flanger,
    /// Stereo EnsembleChorus insert.
    EnsembleChorus,
    /// Stereo TransientShaper insert.
    TransientShaper,
    /// Stereo CrossoverSplitter insert.
    CrossoverSplitter,
    /// Stereo FrequencyShifter insert.
    FrequencyShifter,
    /// Stereo ModalResonator insert.
    ModalResonator,
    /// Stereo BbdDelay insert.
    BbdDelay,
    /// Stereo reverb insert.
    Reverb,
    /// Stereo chorus insert.
    Chorus,
    /// Stereo eq insert.
    Eq,
    /// Stereo limiter insert.
    Limiter,
    /// Stereo ReverseGateReverb insert.
    ReverseGateReverb,
    /// Stereo GranularFx insert.
    GranularFx,
    /// Stereo ShimmerReverb insert.
    ShimmerReverb,
    /// Stereo convolution reverb.
    Convolver,
    /// Stereo PhaseVocoder insert.
    PhaseVocoder,
    /// Stereo SpectralBlur insert.
    SpectralBlur,
    /// Stereo Vocoder insert.
    Vocoder,
    /// Native BodyResonance module.
    BodyResonance,
    /// Four-corner voice mixer.
    VectorMixer,
    /// Native LadderFilter module.
    LadderFilter,
    /// Native FormantFilter module.
    FormantFilter,
    /// Native DriftGenerator module.
    DriftGenerator,
    /// Native SubOscillator module.
    SubOscillator,
    /// Native AdditiveOsc module.
    AdditiveOsc,
    /// Native AmFormant module.
    AmFormant,
    /// Native RingMod module.
    RingMod,
    /// Native Noise module.
    Noise,
    /// Native Mixer module (audio domain).
    Mixer,
    /// Native ControlMixer module (control domain).
    ControlMixer,
    /// Native Wavetable module.
    Wavetable,
    /// Native Mseg module.
    Mseg,
    /// Native AudioInput module.
    AudioInput,
    /// Native MechanicalNoise module.
    MechanicalNoise,
    /// Native KineticModulator module.
    KineticModulator,
    /// Native Fooglers module.
    Fooglers,
    /// Native LaSynth module.
    LaSynth,
    /// Native PadSynth module.
    PadSynth,
    /// Native ChaoticOsc module.
    ChaoticOsc,
    /// Native MathOscillator module.
    MathOscillator,
    /// Native BeatDetector module.
    BeatDetector,
    /// Native PitchTracker module.
    PitchTracker,
    /// Native KeyboardPanner module.
    KeyboardPanner,
    /// Native FractalOsc module.
    FractalOsc,
    /// Native Euclidean module.
    Euclidean,
    /// Native RandomGates module.
    RandomGates,
    /// Native TuringMachine module.
    TuringMachine,
    /// Native GranularOsc module.
    GranularOsc,
    /// Native VocalTract module.
    VocalTract,
    /// Native SpatialPanner module.
    SpatialPanner,
    /// Native Fof module.
    Fof,
    /// Native VoiceSynth module.
    VoiceSynth,
    /// Native SidOscillator module.
    SidOscillator,
    /// Native multi-waveform Oscillator module.
    Oscillator,
    /// Native multimode and character Filter module.
    MultimodeFilter,
    /// Native EnvelopeFollower module.
    EnvelopeFollower,
    /// Mid/side stereo field processor.
    MidSide,
    /// Stereo tilt equalizer.
    TiltEq,
    /// V1's distortion insert, soft-clip mode (`P08-S003`, `SOUND-INV-033`).
    Distortion,
    /// Fixed V1 HardClipDistortion processing law.
    HardClipDistortion,
    /// Fixed V1 TubeDistortion processing law.
    TubeDistortion,
    /// Fixed V1 FoldbackDistortion processing law.
    FoldbackDistortion,
    /// Fixed V1 BitcrushDistortion processing law.
    BitcrushDistortion,
    /// Fixed V1 VariableDistortion processing law.
    VariableDistortion,
    /// V1's delay insert, mono mode, the first kind with a tail (`P08-S003`, `SOUND-INV-033`).
    Delay,
    /// A declared latency and nothing else, the first kind with one (`P08-S005`,
    /// `SOUND-INV-035`).
    Latency,
    /// Stereo dynamics with a current-quantum sidechain input.
    Compressor,
    /// Explicit shared feedback history.
    FeedbackDelay,
    /// An amplifier driven by a control input.
    Amplifier,
    /// A low-pass filter.
    Filter,
    /// An envelope.
    Envelope,
    /// A low-frequency oscillator, the first native modulation source (`SOUND-INV-027`).
    Lfo,
    /// Explicit stereo-to-mono half-sum. Appended to preserve existing kind identities.
    StereoToMono,
    /// Secondary non-playable voice envelope driven by trigger/velocity magnitudes.
    AuxEnvelope,
    /// Explicit mono audio fan-in sum.
    MonoSum,
    /// Explicit mono control fan-in sum.
    ControlSum,
}

/// The stable identity of a node's kind, or `None` for the output node, which has none.
#[must_use]
pub fn kind_id(kind: IrNodeKind) -> Option<NodeKindId> {
    declaration(kind).map(|declared| declared.id)
}

/// What a kind imposes on time and keeps across it — the declaration's **latency**, **tail**
/// and **history** fields, owed by Phase 5 to their first reader and given one by `P08-S003`
/// (`SOUND-INV-033`).
///
/// A function of the kind's authored values and the stream's rate, so the resource report
/// can state the figure before anything is prepared and the renderer can size its slab from
/// the same one. Every count is in frames of plan time, independent of the host's block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub struct NodeTiming {
    /// The lookahead the kind imposes on every path through it: its output at frame `n`
    /// answers its input at frame `n − latency`. Reported per node by the plan; summed along
    /// paths and compensated by `P08-S005`, until which no declared kind declares one and
    /// `no_declared_kind_declares_latency_until_p08_s005_compensates_it` holds them to zero.
    pub latency: FrameCount,
    /// How long the kind's output outlasts its audio input: the frames after the input
    /// falls silent within which the kind's own rule says its output has decayed below
    /// −60 dB of what it was — `Some(0)` for a kind whose output is a function of its
    /// input frame, or which has no audio input to outlast; `None` for a kind that keeps
    /// signal and has not stated its rule (the filter, the envelope, the sampler and the
    /// scripts), which is owed to the first reader that needs a bound over such a kind.
    /// The delay and the distortion state theirs (`timing_delay`, `timing_distortion`).
    /// A stated tail is for the **authored** values; a write that moves a feedback or a time
    /// moves the true tail, and the reader that needs a bound over every admitted write
    /// takes it at the unit's ceiling.
    pub tail: Option<FrameCount>,
    /// The frames of signal the kind keeps between quanta — a delay line — which the renderer
    /// allocates per scheduled step at the kind's output width and hands the kernel as
    /// [`kernels::NodeIo::history`]. Charged to `mutable_state_bytes`.
    pub history: FrameCount,
}

impl NodeTiming {
    /// No latency, no tail, no history: a kind whose output is a function of its input frame,
    /// or a source, which has no audio input to outlast.
    pub const STATELESS: Self = Self {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::ZERO),
        history: FrameCount::ZERO,
    };

    /// No latency and no history, and a tail the kind has not stated.
    pub const UNDECLARED: Self = Self {
        latency: FrameCount::ZERO,
        tail: None,
        history: FrameCount::ZERO,
    };
}

/// A declared kind's timing, from its IR fields and the stream's rate.
pub(crate) type TimingFn = fn(IrNodeKind, SampleRate) -> NodeTiming;

/// The timing of a kind whose output is a per-frame function of its input, or a source.
fn stateless_timing(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming::STATELESS
}

/// The timing of a kind that keeps signal in its state and has not stated a decay rule.
fn undeclared_timing(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming::UNDECLARED
}

/// The frames a one-pole low-pass with coefficient `p` takes to decay by 60 dB: its state
/// is multiplied by `p` per frame, so `n` frames leave `p^n`, and `n = ln 1000 / −ln p`.
/// One frame where `p` is zero, where the state is gone at the next frame.
fn one_pole_decay_frames(p: f64) -> u64 {
    if p <= 0.0 {
        return 1;
    }
    let frames = (1_000.0_f64.ln() / -p.ln()).ceil();
    // `as`: a finite positive count; `p` below one bounds it, and a `p` at one is not a
    // coefficient either kernel derives from a finite corner.
    #[allow(
        clippy::cast_possible_truncation,
        clippy::cast_sign_loss,
        reason = "a ceiling of a finite positive count, held to u64 by the clamp"
    )]
    let frames = frames.clamp(1.0, 1e15) as u64;
    frames
}

/// What one node kind declares about itself, in one place.
///
/// Phase 5's first slice, `P05-S001`, and the shape every later kind moves to. Before it,
/// what a kind said about itself was spread over one `match` arm per registry function —
/// its descriptor, its prepared and mutable byte attribution — so a kind's facts could
/// disagree with each other and nothing asked. A declaration is one value the registry
/// functions **derive** from through [`declaration`], so the facts cannot disagree. The
/// descriptor and the two byte attributions still match exhaustively over every kind, so
/// a declared kind keeps an arm in each — but that arm **defers** to the declaration and
/// states nothing, and `tests/node_representation.rs` holds every arm of a declared kind
/// to that form; [`prepare`] has no arm at all and forwards to the declaration's entry.
///
/// Preparation is here too, as `P05-S005` moved it: each declaration names the function
/// that builds its prepared record from its own IR fields, so [`prepare`] has no arm per
/// kind and the four registry functions all derive from one value. The IR still carries
/// a kind's stored base as typed variant fields; when parameters become slots the
/// preparation reads them there, and the declaration's entry stays where it is.
#[derive(Debug)]
#[must_use]
pub(crate) struct NodeDeclaration {
    /// The kind's stable identity. Unique across kinds; a test holds it to that.
    pub(crate) id: NodeKindId,
    /// What discovery calls the kind — a display label, renamable. Unique too.
    pub(crate) name: &'static str,
    /// The kernel that renders it.
    pub(crate) kernel: Kernel,
    /// The ports it declares. Stream-independent for every kind but the output node,
    /// which has no declaration because it has no kernel.
    pub(crate) ports: &'static [PortSpec],
    /// The controls a parameter event can move, with the note magnitude each carries.
    pub(crate) controls: &'static [ControlSpec<'static>],
    /// ADR-0005 clause 5's first condition, as [`NodeDescriptor::in_place_safe`].
    pub(crate) in_place_safe: bool,
    /// The control a note edge moves, where the kind can be played at all.
    pub(crate) note_control: Option<ControlIndex>,
    /// The observation taps it declares, `SOUND-INV-022`'s only source; empty for every
    /// kind but the monitor.
    pub(crate) taps: &'static [TapSpec],
    /// How this kind's prepared data is built from its IR fields, against the stream's
    /// rate — the master plan's *off-thread preparation*, as the kind's own entry.
    ///
    /// Takes the kind by value and reads its own variant's fields — a fieldless kind still
    /// matches its variant — and a kind that is not this declaration's is refused as
    /// [`CompileError::DeclaredForAnotherKind`], which [`declaration`]'s pairing makes
    /// unreachable and a test holds it to.
    pub(crate) prepare: PrepareFn,
    /// The immutable payload this kind is charged for, per node, in the resource report.
    pub(crate) prepared_bytes: u64,
    /// The mutable payload this kind is charged for, per node, in the resource report.
    pub(crate) state_bytes: u64,
    /// The latency, tail and history the kind imposes, from its IR fields and the rate
    /// (`SOUND-INV-033`): [`stateless_timing`] for a per-frame kind or a source,
    /// [`undeclared_timing`] for a kind that keeps signal and has not stated its decay.
    pub(crate) timing: TimingFn,
}

impl NodeDeclaration {
    /// The bytes the renderer holds for this kind's parameter slots: one `SlotState` and
    /// one buffer-offset index per control that admits a write, since a not-modulatable
    /// control compiles to no slot, plus one quantum of control values per such control at
    /// quantum rate — the buffer a kernel reads its per-frame value from
    /// (`SOUND-INV-024`). Charged to `mutable_state_bytes` through
    /// [`slot_payload_bytes`], so the report's figure and preparation's allocation are one
    /// count; the per-node run table the renderer keeps beside these is charged there too,
    /// per scheduled record.
    #[must_use]
    pub(crate) fn slot_bytes(&self) -> u64 {
        control_slot_bytes(self.controls.iter().copied())
    }

    /// The descriptor admission reads, derived rather than restated.
    fn descriptor(&self) -> NodeDescriptor<'_> {
        NodeDescriptor {
            kernel: self.kernel,
            ports: DescriptorValues::borrowed(self.ports),
            controls: DescriptorValues::borrowed(self.controls),
            in_place_safe: self.in_place_safe,
            note_control: self.note_control,
        }
    }
}

/// The sawtooth, declared once.
///
/// A pitch destination on its frequency, as the sine's is and for the same reason: a
/// note's key has to be in force at the sample its gate rises, so the destination is
/// sample-positioned. The byte attributions name the kernel's prepared and state layouts
/// — a phase accumulator beside its frequency and amplitude — as the report charges them.
pub(crate) static SAW: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Saw,
    name: "sawtooth",
    kernel: kernels::SAW,
    ports: &[AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::SAW_FREQUENCY,
            name: "frequency",
            default: ParameterDefault::Hertz(crate::quantities::Hertz::A4),
            law: ModulationLaw::SemitoneAdditive,
            smoothing: Smoothing::None,
            control: kernels::SAW_FREQUENCY,
            rate: ControlRate::Sample,
            magnitude: Some(NoteMagnitude::Pitch),
        },
        ControlSpec {
            controller: false,
            parameter: parameters::SAW_AMPLITUDE,
            name: "amplitude",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::SAW_AMPLITUDE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_saw,
    timing: stateless_timing,
    prepared_bytes: size_of::<(f64, crate::quantities::Hertz, crate::quantities::Amplitude)>()
        as u64,
    state_bytes: size_of::<(f64, crate::quantities::Hertz)>() as u64,
};

/// The control-rate output an envelope declares.
const SECOND_CONTROL_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::new(1),
    PortDirection::Output,
    SignalDomain::Control,
    ChannelLayout::Mono,
);
const THIRD_CONTROL_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::new(2),
    PortDirection::Output,
    SignalDomain::Control,
    ChannelLayout::Mono,
);
const FOURTH_CV_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(3),
    PortDirection::Input,
    SignalDomain::Control,
    ChannelLayout::Mono,
);
const FIFTH_CV_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(4),
    PortDirection::Input,
    SignalDomain::Control,
    ChannelLayout::Mono,
);
const THIRD_CV_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(2),
    PortDirection::Input,
    SignalDomain::Control,
    ChannelLayout::Mono,
);
const THIRD_AUDIO_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::new(2),
    PortDirection::Output,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const FOURTH_AUDIO_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::new(3),
    PortDirection::Output,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const OSC_SYNC_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(4),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const OSC_FM_AUDIO_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(5),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const OSC_PM_AUDIO_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(6),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const OSC_PWM_AUDIO_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(7),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const OSC_CROSS_MOD_AUDIO_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(8),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const SID_SYNC_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(2),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const SID_RING_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::new(3),
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const SECOND_AUDIO_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::new(1),
    PortDirection::Output,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const CONTROL_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::FIRST,
    PortDirection::Output,
    SignalDomain::Control,
    ChannelLayout::Mono,
);

/// The envelope, declared once — `P05-S002`, the first **playable** declared kind.
///
/// Its gate is the control a note edge moves, so `note_control` names it and the gate is
/// sample-positioned (ADR-0001 clause 14): addressing it as a parameter and playing the node
/// as a note reach the same control under the same timing law. Its velocity is
/// `SOUND-INV-021`'s velocity destination, and the reason it is the envelope's rather than
/// an oscillator's: the invariant requires the played node's scope to declare a destination
/// that **scales** the rendered amplitude, and an envelope's output is what an amplifier
/// multiplies its audio by. The byte attributions name the kernel's layouts: three segment
/// lengths and a sustain level prepared; a segment, three levels, a remaining count, the
/// gate and the velocity kept between quanta.
pub(crate) static ENVELOPE: NodeDeclaration = envelope_declaration(
    NodeKindId::Envelope,
    "envelope",
    Some(kernels::ENVELOPE_GATE),
    &ENVELOPE_PRIMARY_CONTROLS,
    prepare_envelope,
);
static AUX_ENVELOPE: NodeDeclaration = envelope_declaration(
    NodeKindId::AuxEnvelope,
    "aux_envelope",
    None,
    &ENVELOPE_AUX_CONTROLS,
    prepare_auxenvelope,
);
const ENVELOPE_PRIMARY_CONTROLS: [ControlSpec<'static>; 7] = envelope_controls(None);
const ENVELOPE_AUX_CONTROLS: [ControlSpec<'static>; 7] =
    envelope_controls(Some(NoteMagnitude::Trigger));
const fn envelope_controls(gate_magnitude: Option<NoteMagnitude>) -> [ControlSpec<'static>; 7] {
    [
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_GATE,
            name: "gate",
            default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
            law: ModulationLaw::ThresholdedBoolean,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_GATE,
            rate: ControlRate::Sample,
            magnitude: gate_magnitude,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_VELOCITY,
            name: "velocity",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_VELOCITY,
            rate: ControlRate::Sample,
            magnitude: Some(NoteMagnitude::Velocity),
        },
        // ADR-0059: how much the velocity scales the level, V1's `vel_sens`. Quantum-rate,
        // authored, and read per frame by the kernel that computes `1 − s × (1 − v)`.
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_VELOCITY_SENSITIVITY,
            name: "velocity_sensitivity",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_VELOCITY_SENSITIVITY,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        // `P07-S002`: the segment times and the sustain level as addressable, quantum-rate
        // controls — V1's automation targets. A time is read where its segment starts, the
        // sustain where it is held; each is the physical-additive law over seconds or the
        // normalized law over a level.
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_ATTACK,
            name: "attack",
            default: ParameterDefault::Seconds(Seconds::ZERO),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_ATTACK,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_DECAY,
            name: "decay",
            default: ParameterDefault::Seconds(Seconds::ZERO),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_DECAY,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_SUSTAIN,
            name: "sustain",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_SUSTAIN,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::ENVELOPE_RELEASE,
            name: "release",
            default: ParameterDefault::Seconds(Seconds::ZERO),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::ENVELOPE_RELEASE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ]
}
const fn envelope_declaration(
    id: NodeKindId,
    name: &'static str,
    note_control: Option<ControlIndex>,
    controls: &'static [ControlSpec<'static>],
    prepare: PrepareFn,
) -> NodeDeclaration {
    NodeDeclaration {
        id,
        name,
        kernel: kernels::ENVELOPE,
        ports: &[CONTROL_OUT],
        controls,
        in_place_safe: false,
        note_control,
        taps: &[],
        prepare,
        timing: undeclared_timing,
        prepared_bytes: size_of::<(
            Seconds,
            Seconds,
            Seconds,
            NormalizedValue,
            NormalizedValue,
            crate::voice::EnvelopeShaping,
            f64,
        )>() as u64,
        state_bytes: size_of::<(
            kernels::Segment,
            f32,
            f32,
            f32,
            f32,
            f32,
            u32,
            u32,
            bool,
            crate::quantities::Velocity,
        )>() as u64,
    }
}

/// The sine, declared once — `P05-S003`. The sawtooth's shape with the sine's kernel.
pub(crate) static SINE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Sine,
    name: "sine",
    kernel: kernels::SINE,
    ports: &[AUDIO_OUT],
    controls: &[
        // `SOUND-INV-021`'s pitch destination. Sample-positioned because it is one: a
        // note's key describes the note its gate starts, so a frequency that waited for
        // the next boundary would sound the previous note's pitch for up to a quantum.
        ControlSpec {
            controller: false,
            parameter: parameters::SINE_FREQUENCY,
            name: "frequency",
            default: ParameterDefault::Hertz(crate::quantities::Hertz::A4),
            law: ModulationLaw::SemitoneAdditive,
            smoothing: Smoothing::None,
            control: kernels::SINE_FREQUENCY,
            rate: ControlRate::Sample,
            magnitude: Some(NoteMagnitude::Pitch),
        },
        ControlSpec {
            controller: false,
            parameter: parameters::SINE_AMPLITUDE,
            name: "amplitude",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::SINE_AMPLITUDE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_sine,
    timing: stateless_timing,
    prepared_bytes: size_of::<(f64, crate::quantities::Hertz, crate::quantities::Amplitude)>()
        as u64,
    state_bytes: size_of::<(f64, crate::quantities::Hertz)>() as u64,
};

fn prepare_control_source(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    match kind {
        IrNodeKind::Controller { kind } => Ok(PreparedNode::Controller { kind }),
        IrNodeKind::NoteSource { .. } => Ok(PreparedNode::NoteSource),
        _ => Err(declared_for_another_kind(node)),
    }
}

pub(crate) static MOD_WHEEL: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ModWheel,
    name: "mod wheel",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: true,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::controller::ControllerKind>() as u64,
    state_bytes: 0,
};

pub(crate) static AFTERTOUCH: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Aftertouch,
    name: "aftertouch",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: true,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::controller::ControllerKind>() as u64,
    state_bytes: 0,
};

pub(crate) static PITCH_BEND: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::PitchBend,
    name: "pitch bend",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: true,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::BipolarValue(crate::controller::BipolarValue::ZERO),
        law: ModulationLaw::BipolarAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::controller::ControllerKind>() as u64,
    state_bytes: 0,
};

pub(crate) static MIDI_CC: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MidiCc,
    name: "MIDI CC",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: true,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::controller::ControllerKind>() as u64,
    state_bytes: 0,
};

pub(crate) static NOTE_VELOCITY: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Velocity,
    name: "note velocity",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: Some(NoteMagnitude::Source(
            crate::controller::NoteSource::Velocity,
        )),
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

pub(crate) static NOTE_NUMBER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::NoteNumber,
    name: "note number",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: Some(NoteMagnitude::Source(
            crate::controller::NoteSource::NoteNumber,
        )),
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

pub(crate) static POLY_PRESSURE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::PolyPressure,
    name: "polyphonic pressure",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: Some(NoteMagnitude::Source(
            crate::controller::NoteSource::Pressure,
        )),
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

pub(crate) static RELEASE_VELOCITY: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ReleaseVelocity,
    name: "release velocity",
    kernel: kernels::CONTROL_SOURCE,
    ports: &[CONTROL_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::SOURCE_VALUE,
        name: "value",
        default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
        law: ModulationLaw::NormalizedAdditive,
        smoothing: Smoothing::None,
        control: kernels::SOURCE_VALUE,
        rate: ControlRate::Quantum,
        magnitude: Some(NoteMagnitude::Source(
            crate::controller::NoteSource::ReleaseVelocity,
        )),
    }],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_control_source,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

/// The low-frequency oscillator, declared once — `P07-S001`, `SOUND-INV-027`'s first
/// modulation source.
///
/// One control-domain output and two quantum-rate controls, and **no** input port and no
/// sample-positioned control: that is what lets the renderer evaluate it before the
/// quantum's positioned writes are placed, so the value a modulation edge composes into a
/// target is this quantum's. Its rate pairs with the semitone law as every frequency does,
/// and its depth with the normalized law; both are ordinary slots, so an LFO is itself a
/// target — V1's `LfoRate` and `LfoDepth` destinations. The byte attributions name the
/// kernel's layouts: a phase step, a shape, a polarity, an offset and two bases prepared;
/// one phase kept.
pub(crate) static LFO: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Lfo,
    name: "lfo",
    kernel: kernels::LFO,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, CONTROL_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::LFO_RATE,
            name: "rate",
            default: ParameterDefault::Hertz(crate::quantities::Hertz::ONE),
            law: ModulationLaw::SemitoneAdditive,
            smoothing: Smoothing::None,
            control: kernels::LFO_RATE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::LFO_DEPTH,
            name: "depth",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::LFO_DEPTH,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_lfo,
    timing: stateless_timing,
    prepared_bytes: size_of::<(
        f64,
        Option<f64>,
        crate::ir::LfoWaveform,
        crate::ir::LfoPolarity,
        Option<crate::ir::ExecutionScope>,
        bool,
        f64,
        crate::quantities::Hertz,
        NormalizedValue,
        Option<crate::ir::LfoSeed>,
    )>() as u64,
    state_bytes: size_of::<kernels::LfoState>() as u64,
};

/// Zeros, declared once — `P05-S003`. No control, nothing prepared, nothing kept.
pub(crate) static SILENCE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Silence,
    name: "silence",
    kernel: kernels::SILENCE,
    ports: &[AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_silence,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

/// A constant level, declared once — `P05-S003`. The level is prepared; nothing is kept.
pub(crate) static CONSTANT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Constant,
    name: "constant",
    kernel: kernels::CONSTANT,
    ports: &[AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_constant,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::quantities::Amplitude>() as u64,
    state_bytes: 0,
};

/// A constant normalized value in the control domain.
pub(crate) static CONTROL_CONSTANT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ControlConstant,
    name: "control_constant",
    kernel: kernels::CONTROL_CONSTANT,
    ports: &[CONTROL_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_controlconstant,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::quantities::NormalizedValue>() as u64,
    state_bytes: 0,
};

/// A transport-derived control signal (beat phase, bar phase, tempo, or beat position).
pub(crate) static TRANSPORT_CLOCK: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::TransportClock,
    name: "transport_clock",
    kernel: kernels::TRANSPORT_CLOCK,
    ports: &[CONTROL_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_transportclock,
    timing: stateless_timing,
    prepared_bytes: (size_of::<crate::ir::TransportClockSource>()
        + size_of::<f64>()
        + size_of::<f32>()
        + size_of::<f64>()) as u64,
    state_bytes: 0,
};

/// One click at a plan position, declared once — `P05-S003`. The position is prepared.
pub(crate) static IMPULSE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Impulse,
    name: "impulse",
    kernel: kernels::IMPULSE,
    ports: &[AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_impulse,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::time::PlanPosition>() as u64,
    state_bytes: 0,
};

/// The mono audio input on the first port, for the kinds that take one.
const VOICE_CV_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::FIRST,
    PortDirection::Input,
    SignalDomain::Control,
    ChannelLayout::Mono,
);
const AUDIO_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::FIRST,
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);

/// The amplifier's control input, on [`AMPLIFIER_CONTROL`].
const AMPLIFIER_CONTROL_IN: PortSpec = PortSpec::new(
    AMPLIFIER_CONTROL,
    PortDirection::Input,
    SignalDomain::Control,
    ChannelLayout::Mono,
);

/// The amplifier, declared once — `P05-S004`. Audio in, control in, audio out, and nothing
/// prepared or kept: each output sample is its input sample times its control sample, so
/// writing the result over the audio input changes nothing about it (ADR-0005 clause 5).
pub(crate) static AMPLIFIER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Amplifier,
    name: "amplifier",
    kernel: kernels::AMPLIFIER,
    ports: &[AUDIO_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_amplifier,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

/// A fixed gain, declared once — `P05-S004`. The factor is prepared; nothing is kept; and a
/// gain scales each sample independently, so one buffer serves as input and output.
pub(crate) static GAIN: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Gain,
    name: "gain",
    kernel: kernels::GAIN,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_gain,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::quantities::Gain>() as u64,
    state_bytes: 0,
};

/// The low-pass filter, declared once — `P05-S004`. Three coefficients prepared, two
/// history samples kept. A biquad reads each input sample before it writes that sample's
/// output and its history is in its state rather than in the buffer, so writing over its
/// input changes nothing about its result.
pub(crate) static FILTER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Filter,
    name: "low-pass filter",
    kernel: kernels::FILTER,
    ports: &[AUDIO_IN, AUDIO_OUT],
    // `P07-S002`: the corner and the quality as addressable, quantum-rate controls — V1's
    // `FilterCutoff` and `FilterResonance` targets. The corner is a frequency under the
    // semitone law, as V1 modulates it; the quality is its own unit under the physical law.
    // The kernel re-derives its coefficients where the pair moves and holds them where the
    // pair has no usable filter.
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::FILTER_CUTOFF,
            name: "cutoff",
            default: ParameterDefault::Hertz(crate::quantities::Hertz::A4),
            law: ModulationLaw::SemitoneAdditive,
            smoothing: Smoothing::None,
            control: kernels::FILTER_CUTOFF,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::FILTER_RESONANCE,
            name: "resonance",
            default: ParameterDefault::QualityFactor(Resonance::BUTTERWORTH),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::FILTER_RESONANCE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_filter,
    timing: undeclared_timing,
    prepared_bytes: size_of::<([f32; 3], CutoffFrequency, Resonance, f64)>() as u64,
    state_bytes: size_of::<(f32, f32, f32, f32, [f32; 3])>() as u64,
};

/// Generic template; the installed program supplies its concrete ports and controls.
static SCRIPT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Script,
    name: "script",
    kernel: kernels::SCRIPT,
    ports: &[CONTROL_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_script,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::script::ScriptSlot,
        crate::script::ScriptSeed,
        f32,
        usize,
    )>() as u64,
    state_bytes: size_of::<(
        synth_script_v2::RegisterFile,
        crate::script::ScriptSeed,
        bool,
        crate::script::ScriptVoiceId,
        bool,
        [f32; synth_script_v2::MAX_SOURCES],
        bool,
    )>() as u64,
};

static AUDIO_SCRIPT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::AudioScript,
    name: "audio_script",
    kernel: kernels::AUDIO_SCRIPT,
    ports: &[AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_audioscript,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::script::ScriptSlot,
        crate::script::ScriptSeed,
        f32,
        usize,
    )>() as u64,
    state_bytes: size_of::<(
        synth_script_v2::RegisterFile,
        crate::script::ScriptSeed,
        bool,
        crate::script::ScriptVoiceId,
        bool,
        [f32; synth_script_v2::MAX_SOURCES],
        bool,
    )>() as u64,
};

static NOTE_SCRIPT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::NoteScript,
    name: "note_script",
    kernel: kernels::NOTE_SCRIPT,
    ports: &[],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_notescript,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::script::ScriptSlot,
        crate::script::ScriptSeed,
        f32,
        usize,
    )>() as u64,
    state_bytes: size_of::<(
        synth_script_v2::RegisterFile,
        crate::script::ScriptSeed,
        bool,
        crate::script::ScriptVoiceId,
        bool,
        [f32; synth_script_v2::MAX_SOURCES],
        bool,
    )>() as u64,
};

fn prepare_script(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Script { program: reference } = kind else {
        return Err(declared_for_another_kind(node));
    };
    prepare_script_program(node, reference, ctx)
}

fn prepare_audioscript(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::AudioScript { program: reference } = kind else {
        return Err(declared_for_another_kind(node));
    };
    prepare_script_program(node, reference, ctx)
}

fn prepare_notescript(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::NoteScript { program: reference } = kind else {
        return Err(declared_for_another_kind(node));
    };
    prepare_script_program(node, reference, ctx)
}

fn prepare_script_program(
    node: NodeId,
    reference: crate::script::ScriptRef,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let fault = |fault| CompileError::Script { node, fault };
    let program = ctx
        .ir
        .script_program(reference)
        .ok_or_else(|| fault(crate::script::ScriptFault::Missing))?;
    if program.node() != node {
        return Err(fault(crate::script::ScriptFault::WrongNode {
            actual: program.node(),
        }));
    }
    let script_rate = match program.domain() {
        crate::script::ScriptDomain::Audio(_) => ctx.rate,
        _ => ctx.base_rate,
    };
    if program.rate() != script_rate {
        return Err(fault(crate::script::ScriptFault::RateMismatch {
            compiled: program.rate(),
            stream: script_rate,
        }));
    }
    Ok(PreparedNode::Script {
        program: crate::script::ScriptSlot::new(reference.index()),
        seed: program.seed(),
        rate: program.domain().evaluation_rate(script_rate),
        delay_frames: program.delay_history_frames(),
    })
}

/// Every declaration, for the surfaces that walk kinds rather than resolve one.
///
/// Discovery reads this; `declaration` resolves a kind to one of these. A test holds the
/// two together — every kind's declaration is one of these, **by address**, which is why
/// the declarations are `static` rather than `const`: a `const` is materialised at each
/// use and has no single address to compare — so a kind declared but left out here cannot
/// be discovered, and one listed here but not resolvable cannot compile.
/// Borrow the closed registry for cold metadata accounting.
pub(crate) fn declarations() -> &'static [&'static NodeDeclaration] {
    &DECLARED
}

static DECLARED: [&NodeDeclaration; 115] = [
    &SCRIPT,
    &AUDIO_SCRIPT,
    &NOTE_SCRIPT,
    &MONO_SUM,
    &CONTROL_SUM,
    &SILENCE,
    &CONSTANT,
    &CONTROL_CONSTANT,
    &TRANSPORT_CLOCK,
    &IMPULSE,
    &SINE,
    &SAW,
    &GAIN,
    &AMPLIFIER,
    &FILTER,
    &ENVELOPE,
    &AUX_ENVELOPE,
    &MONITOR,
    &STEREO_MONITOR,
    &STEREO_TO_MONO,
    &STEREO_VELOCITY_SCALER,
    &VOICE_AMPLIFIER,
    &VOICE_OUTPUT,
    &VELOCITY_SCALER,
    &CHANNEL,
    &MIX,
    &BALANCE,
    &TRIM,
    &MASTER_GAIN,
    &SEND,
    &POST_FADER_SEND,
    &SOFT_CLIP,
    &HARD_CLAMP,
    &WAVESHAPER,
    &PHASER,
    &UNIVIBE,
    &FLANGER,
    &ENSEMBLE_CHORUS,
    &TRANSIENT_SHAPER,
    &CROSSOVER_SPLITTER,
    &FREQUENCY_SHIFTER,
    &MODAL_RESONATOR,
    &BBD_DELAY,
    &REVERB,
    &CHORUS,
    &EQ,
    &LIMITER,
    &REVERSE_GATE_REVERB,
    &GRANULAR_FX,
    &SHIMMER_REVERB,
    &CONVOLVER,
    &PHASE_VOCODER,
    &SPECTRAL_BLUR,
    &VOCODER,
    &BODY_RESONANCE,
    &VECTOR_MIXER,
    &LADDER_FILTER,
    &FORMANT_FILTER,
    &DRIFT_GENERATOR,
    &SUB_OSCILLATOR,
    &ADDITIVE_OSC,
    &AM_FORMANT,
    &RING_MOD,
    &NOISE,
    &MIXER,
    &CONTROL_MIXER,
    &WAVETABLE,
    &MSEG,
    &AUDIO_INPUT,
    &MECHANICAL_NOISE,
    &KINETIC_MODULATOR,
    &FOOGLERS,
    &PAD_SYNTH,
    &CHAOTIC_OSC,
    &MATH_OSCILLATOR,
    &BEAT_DETECTOR,
    &PITCH_TRACKER,
    &KEYBOARD_PANNER,
    &FRACTAL_OSC,
    &EUCLIDEAN,
    &RANDOM_GATES,
    &TURING_MACHINE,
    &GRANULAR_OSC,
    &VOCAL_TRACT,
    &SPATIAL_PANNER,
    &FOF,
    &VOICE_SYNTH,
    &SID_OSCILLATOR,
    &OSCILLATOR,
    &MULTIMODE_FILTER,
    &LA_SYNTH,
    &ENVELOPE_FOLLOWER,
    &MID_SIDE,
    &TILT_EQ,
    &DISTORTION,
    &HARD_CLIP_DISTORTION,
    &TUBE_DISTORTION,
    &FOLDBACK_DISTORTION,
    &BITCRUSH_DISTORTION,
    &VARIABLE_CLIP_DISTORTION,
    &DELAY,
    &LATENCY,
    &COMPRESSOR,
    &FEEDBACK_DELAY,
    &SAMPLER,
    &NOTE_SAMPLER,
    &LFO,
    &MOD_WHEEL,
    &AFTERTOUCH,
    &PITCH_BEND,
    &MIDI_CC,
    &NOTE_VELOCITY,
    &NOTE_NUMBER,
    &POLY_PRESSURE,
    &RELEASE_VELOCITY,
];

/// V1's voice-output velocity stage, declared once — ADR-0059. Its sensitivity is prepared;
/// the velocity its destination last received is kept; and it scales each sample
/// independently, so one buffer serves as input and output.
pub(crate) static VELOCITY_SCALER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VelocityScaler,
    name: "velocity_scaler",
    kernel: kernels::VELOCITY_SCALER,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::VELOCITY_SCALER_VELOCITY,
            name: "velocity",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::VELOCITY_SCALER_VELOCITY,
            rate: ControlRate::Sample,
            magnitude: Some(NoteMagnitude::Velocity),
        },
        ControlSpec {
            controller: false,
            parameter: parameters::VELOCITY_SCALER_SENSITIVITY,
            name: "sensitivity",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::VELOCITY_SCALER_SENSITIVITY,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_velocityscaler,
    timing: stateless_timing,
    prepared_bytes: size_of::<NormalizedValue>() as u64,
    state_bytes: size_of::<crate::quantities::Velocity>() as u64,
};

/// A stereo audio input, the mix channel's.
const STEREO_AUDIO_IN: PortSpec = PortSpec::new(
    crate::ir::PortId::FIRST,
    PortDirection::Input,
    SignalDomain::Audio,
    ChannelLayout::Stereo,
);

/// A stereo audio output, the mix channel's and the sum's.
const STEREO_AUDIO_OUT: PortSpec = PortSpec::new(
    crate::ir::PortId::FIRST,
    PortDirection::Output,
    SignalDomain::Audio,
    ChannelLayout::Stereo,
);

/// A stereo audio input whose cables are summed, the sum's (`SOUND-INV-031`).
const SUMMED_STEREO_AUDIO_IN: PortSpec = PortSpec::summing(
    crate::ir::PortId::FIRST,
    SignalDomain::Audio,
    ChannelLayout::Stereo,
);
const SUMMED_MONO_AUDIO_IN: PortSpec = PortSpec::summing(
    crate::ir::PortId::FIRST,
    SignalDomain::Audio,
    ChannelLayout::Mono,
);
const SUMMED_CONTROL_IN: PortSpec = PortSpec::summing(
    crate::ir::PortId::FIRST,
    SignalDomain::Control,
    ChannelLayout::Mono,
);

/// The mix channel, declared once — `P08-S001`, `SOUND-INV-031`.
///
/// Stereo in and stereo out, so a mono voice sum reaching it is widened by the compiler's
/// scheduled conversion and a stereo insert chain, when one exists, reaches it as it is.
/// Three controls: the **fader**, a linear amplitude under the decibel law, quantum-rate
/// and unsmoothed — V1 applies its channel fader as one gain per block, measured in
/// `mix_channel_busses`, so a step is parity and `P05-R001`'s trigger is discharged here
/// by that reading rather than by a ramp; the **pan**, bipolar and quantum-rate; and the
/// **mute**, a thresholded boolean and sample-positioned, held from the frame it lands on.
/// In-place safe: every output sample is its own input sample times a gain. The byte
/// attributions name the kernel's layouts: the three authored bases, and the held mute.
pub(crate) static CHANNEL: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Channel,
    name: "channel",
    kernel: kernels::CHANNEL,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::CHANNEL_FADER,
            name: "fader",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::CHANNEL_FADER,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::CHANNEL_PAN,
            name: "pan",
            default: ParameterDefault::BipolarValue(crate::controller::BipolarValue::ZERO),
            law: ModulationLaw::BipolarAdditive,
            smoothing: Smoothing::None,
            control: kernels::CHANNEL_PAN,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::CHANNEL_MUTE,
            name: "mute",
            default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
            law: ModulationLaw::ThresholdedBoolean,
            smoothing: Smoothing::None,
            control: kernels::CHANNEL_MUTE,
            rate: ControlRate::Sample,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: MONITOR.taps,
    prepare: prepare_channel,
    timing: stateless_timing,
    prepared_bytes: size_of::<(
        crate::quantities::Amplitude,
        crate::controller::BipolarValue,
        bool,
    )>() as u64,
    state_bytes: size_of::<bool>() as u64,
};

/// The explicit sum, declared once — `P08-S001`, `SOUND-INV-031`.
///
/// One stereo input that declares fan-in and one stereo output, no control: every cable
/// into the input is summed by operations the compiler schedules, and the node's own step
/// passes that region through. In-place safe, so the arena may hand the step the summed
/// region and the pass writes nothing. Nothing is prepared and nothing kept.
pub(crate) static MIX: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Mix,
    name: "mix",
    kernel: kernels::MIX,
    ports: &[SUMMED_STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_mix,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

static MONO_SUM: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MonoSum,
    name: "mono_sum",
    kernel: kernels::MIX,
    ports: &[SUMMED_MONO_AUDIO_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_monosum,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

static CONTROL_SUM: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ControlSum,
    name: "control_sum",
    kernel: kernels::MIX,
    ports: &[SUMMED_CONTROL_IN, CONTROL_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_controlsum,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

/// The balance stage, declared once — `P08-S002`, `SOUND-INV-032`.
///
/// V1's per-voice track control as one stage: stereo in and stereo out, three controls in
/// the mix channel's shape — a **level**, a linear amplitude under the decibel law,
/// quantum-rate and unsmoothed, because V1 refreshes a track's control once per block and
/// never ramps it; a **pan**, bipolar and quantum-rate, under the **balance** law whose
/// centre is unity; and a **mute**, a thresholded boolean and sample-positioned. In-place
/// safe: every output sample is its own input sample times a gain, or zero.
pub(crate) static BALANCE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Balance,
    name: "balance",
    kernel: kernels::BALANCE,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::BALANCE_LEVEL,
            name: "level",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::BALANCE_LEVEL,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::BALANCE_PAN,
            name: "pan",
            default: ParameterDefault::BipolarValue(crate::controller::BipolarValue::ZERO),
            law: ModulationLaw::BipolarAdditive,
            smoothing: Smoothing::None,
            control: kernels::BALANCE_PAN,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::BALANCE_MUTE,
            name: "mute",
            default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
            law: ModulationLaw::ThresholdedBoolean,
            smoothing: Smoothing::None,
            control: kernels::BALANCE_MUTE,
            rate: ControlRate::Sample,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_balance,
    timing: stateless_timing,
    prepared_bytes: size_of::<(
        crate::quantities::Amplitude,
        crate::controller::BipolarValue,
        bool,
    )>() as u64,
    state_bytes: size_of::<bool>() as u64,
};

/// The trim, declared once — `P08-S002`, `SOUND-INV-032`.
///
/// Stereo in and stereo out and one control, the **level**: a linear amplitude under the
/// decibel law, quantum-rate and unsmoothed — V1 applies its master volume as one gain per
/// callback and never ramps it. In-place safe for the reason the balance stage is.
pub(crate) static TRIM: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Trim,
    name: "trim",
    kernel: kernels::TRIM,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::TRIM_LEVEL,
        name: "level",
        default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
        law: ModulationLaw::DecibelAdditive,
        smoothing: Smoothing::None,
        control: kernels::TRIM_LEVEL,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_trim,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::quantities::Amplitude>() as u64,
    state_bytes: 0,
};

/// A stereo master gain stage using linear-additive modulation clamped to `[0, 2]`.
pub(crate) static MASTER_GAIN: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MasterGain,
    name: "master_gain",
    kernel: kernels::MASTER_GAIN,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::TRIM_LEVEL,
        name: "level",
        default: ParameterDefault::LinearGain(crate::quantities::Gain::UNITY),
        law: ModulationLaw::PhysicalLinearAdditive,
        smoothing: Smoothing::None,
        control: kernels::TRIM_LEVEL,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_mastergain,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::quantities::Amplitude>() as u64,
    state_bytes: 0,
};

/// The send, declared once — `P08-S004`, `SOUND-INV-034`.
///
/// Stereo in and stereo out and two controls: the **level**, a linear amplitude under the
/// decibel law, quantum-rate and unsmoothed — V1 reads a send's level once per block and
/// multiplies the tapped signal by it in `apply_send_tap`, so a step at quantum grain is
/// parity — and the **mute**, a thresholded boolean, sample-positioned, which is V1 tapping
/// nothing from a channel that is not audible. V1's pre-fader channel tap and its bus tap;
/// the post-fader channel tap is its own kind because its arithmetic is. The tap point and
/// the target are cables rather than fields, and the scope's tag says whose send it is;
/// the compiler holds the shape (`validate::mixer_scopes`). In-place safe for the reason
/// the trim is. The byte attributions name the kernel's layouts: the authored level and
/// mute, and the held mute.
pub(crate) static SEND: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Send,
    name: "send",
    kernel: kernels::SEND,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::SEND_LEVEL,
            name: "level",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::SEND_LEVEL,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::SEND_MUTE,
            name: "mute",
            default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
            law: ModulationLaw::ThresholdedBoolean,
            smoothing: Smoothing::None,
            control: kernels::SEND_MUTE,
            rate: ControlRate::Sample,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_send,
    timing: stateless_timing,
    prepared_bytes: size_of::<(crate::quantities::Amplitude, bool)>() as u64,
    state_bytes: size_of::<bool>() as u64,
};

/// V1's post-fader channel send, declared once — `P08-S004`, `SOUND-INV-034`.
///
/// Stereo in and stereo out and four controls: the channel's **fader**, **pan** and **mute**,
/// with the mix channel's laws and rates, and the send's **level**, a linear amplitude under
/// the decibel law, quantum-rate and unsmoothed. Per frame the kernel forms each side's gain
/// as V1's `apply_send_tap` forms it — the pan coefficient times the fader, **then** times
/// the level — and multiplies the signal the channel reads by that; a channel followed by a
/// send would round the other way. In-place safe for the reason the channel is. The byte
/// attributions name the kernel's layouts: the four authored bases, and the held mute.
pub(crate) static POST_FADER_SEND: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::PostFaderSend,
    name: "post-fader send",
    kernel: kernels::POST_FADER_SEND,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::POST_FADER_SEND_FADER,
            name: "fader",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::POST_FADER_SEND_FADER,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::POST_FADER_SEND_PAN,
            name: "pan",
            default: ParameterDefault::BipolarValue(crate::controller::BipolarValue::ZERO),
            law: ModulationLaw::BipolarAdditive,
            smoothing: Smoothing::None,
            control: kernels::POST_FADER_SEND_PAN,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::POST_FADER_SEND_MUTE,
            name: "mute",
            default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
            law: ModulationLaw::ThresholdedBoolean,
            smoothing: Smoothing::None,
            control: kernels::POST_FADER_SEND_MUTE,
            rate: ControlRate::Sample,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::POST_FADER_SEND_LEVEL,
            name: "level",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::None,
            control: kernels::POST_FADER_SEND_LEVEL,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_postfadersend,
    timing: stateless_timing,
    prepared_bytes: size_of::<(
        crate::quantities::Amplitude,
        crate::controller::BipolarValue,
        bool,
        crate::quantities::Amplitude,
    )>() as u64,
    state_bytes: size_of::<bool>() as u64,
};

/// V1's soft clipper, declared once — `P08-S002`, `SOUND-INV-032`.
///
/// Stereo in and stereo out, no control, nothing prepared and nothing kept: the law is a
/// fixed function of each sample. In-place safe.
pub(crate) static SOFT_CLIP: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::SoftClip,
    name: "soft clip",
    kernel: kernels::SOFT_CLIP,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_softclip,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

fn insert_range(node: NodeId, field: &'static str) -> CompileError {
    CompileError::NodeNotPreparable {
        node,
        fault: PreparationFault::InsertRange { field },
    }
}
fn prepare_waveshaper(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Waveshaper { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Waveshaper { settings })
}
static WAVESHAPER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Waveshaper,
    name: "waveshaper",
    kernel: kernels::WAVESHAPER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_waveshaper,
    timing: stateless_timing,
    prepared_bytes: size_of::<(crate::inserts::WaveshaperSettings,)>() as u64,
    state_bytes: 0,
};
fn prepare_phaser(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Phaser { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.05..=5.0).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(-0.95..=0.95).contains(&settings.feedback.as_f32()) {
        return Err(insert_range(node, "feedback"));
    }
    if !(100.0..=4000.0).contains(&settings.center_freq.as_f32()) {
        return Err(insert_range(node, "center_freq"));
    }
    if ctx.rate.as_f32() * 0.45 < 100.0 {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::Phaser {
        settings,
        rate: ctx.rate,
    })
}
static PHASER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Phaser,
    name: "phaser",
    kernel: kernels::PHASER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_phaser,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::inserts::PhaserSettings, SampleRate)>() as u64,
    state_bytes: size_of::<(
        [[crate::dsp::AllpassState; 2]; 6],
        crate::dsp::Phase,
        [f32; 2],
    )>() as u64,
};
fn prepare_univibe(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Univibe { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.1..=10.0).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(0.0..=0.95).contains(&settings.feedback.as_f32()) {
        return Err(insert_range(node, "feedback"));
    }
    if ctx.rate.as_f32() * 0.45 < 20.0 {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::Univibe {
        settings,
        rate: ctx.rate,
    })
}
static UNIVIBE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Univibe,
    name: "univibe",
    kernel: kernels::UNIVIBE,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_univibe,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::inserts::UnivibeSettings, SampleRate)>() as u64,
    state_bytes: size_of::<([[f32; 2]; 4], crate::dsp::Phase, [f32; 2])>() as u64,
};
fn prepare_flanger(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Flanger { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.05..=5.0).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(-0.95..=0.95).contains(&settings.feedback.as_f32()) {
        return Err(insert_range(node, "feedback"));
    }
    if !(0.1..=10.0).contains(&settings.delay.as_f32()) {
        return Err(insert_range(node, "delay"));
    }
    if !(settings.rate.as_f32() / ctx.rate.as_f32()).is_finite()
        || ctx.rate.as_f32() > SampleRate::MAX_SUPPORTED.as_f32()
    {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::Flanger {
        settings,
        rate: ctx.rate,
        line: flanger_line(ctx.rate),
    })
}
fn flanger_line(rate: SampleRate) -> usize {
    ((20.0 / 1000.0 * rate.as_f32()).ceil() as usize).saturating_add(1)
}
fn timing_flanger(_: IrNodeKind, rate: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(flanger_line(rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
static FLANGER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Flanger,
    name: "flanger",
    kernel: kernels::FLANGER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_flanger,
    timing: timing_flanger,
    prepared_bytes: size_of::<(crate::inserts::FlangerSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(crate::dsp::BufferIndex, crate::dsp::Phase, [f32; 2])>() as u64,
};
fn prepare_ensemblechorus(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::EnsembleChorus { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.2..=1.5).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(0.2..=2.5).contains(&settings.depth.as_f32()) {
        return Err(insert_range(node, "depth"));
    }
    if !(5.0..=20.0).contains(&settings.base_delay.as_f32()) {
        return Err(insert_range(node, "base_delay"));
    }
    if !(2..=3).contains(&settings.voices.as_u8()) {
        return Err(insert_range(node, "voices"));
    }
    if !(settings.rate.as_f32() / ctx.rate.as_f32()).is_finite()
        || ctx.rate.as_f32() > SampleRate::MAX_SUPPORTED.as_f32()
    {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::EnsembleChorus {
        settings,
        rate: ctx.rate,
        line: ensemblechorus_line(ctx.rate),
    })
}
fn ensemblechorus_line(rate: SampleRate) -> usize {
    ((25.0 / 1000.0 * rate.as_f32()) as usize).saturating_add(2)
}
fn timing_ensemblechorus(_: IrNodeKind, rate: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(ensemblechorus_line(rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
static ENSEMBLE_CHORUS: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::EnsembleChorus,
    name: "ensemble_chorus",
    kernel: kernels::ENSEMBLE_CHORUS,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_ensemblechorus,
    timing: timing_ensemblechorus,
    prepared_bytes: size_of::<(crate::inserts::EnsembleChorusSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(
        crate::dsp::BufferIndex,
        [crate::dsp::Phase; 3],
        [[f32; 2]; 3],
        crate::dsp::NoiseState,
    )>() as u64,
};

fn prepare_transientshaper(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::TransientShaper { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(-24.0..=24.0).contains(&settings.attack.as_f32()) {
        return Err(insert_range(node, "attack"));
    }
    if !(-24.0..=24.0).contains(&settings.sustain.as_f32()) {
        return Err(insert_range(node, "sustain"));
    }
    if !(0.0..=1.0).contains(&settings.sensitivity.as_f32()) {
        return Err(insert_range(node, "sensitivity"));
    }
    if !(1.0..=50.0).contains(&settings.window.as_f32()) {
        return Err(insert_range(node, "window"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::TransientShaper {
        settings,
        rate: ctx.rate,
    })
}
static TRANSIENT_SHAPER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::TransientShaper,
    name: "transient_shaper",
    kernel: kernels::TRANSIENT_SHAPER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_transientshaper,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::inserts::TransientShaperSettings, SampleRate)>() as u64,
    state_bytes: size_of::<([f32; 2],)>() as u64,
};
fn prepare_crossoversplitter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::CrossoverSplitter { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(20.0..=20000.0).contains(&settings.frequency.as_f32()) {
        return Err(insert_range(node, "frequency"));
    }
    if !(0.0..=1.0).contains(&settings.low_gain.as_f32()) {
        return Err(insert_range(node, "low_gain"));
    }
    if !(0.0..=1.0).contains(&settings.high_gain.as_f32()) {
        return Err(insert_range(node, "high_gain"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if settings.frequency.as_f32() >= 0.5 * ctx.rate.as_f32() {
        return Err(insert_range(node, "sample rate"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::CrossoverSplitter {
        settings,
        rate: ctx.rate,
    })
}
static CROSSOVER_SPLITTER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::CrossoverSplitter,
    name: "crossover_splitter",
    kernel: kernels::CROSSOVER_SPLITTER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_crossoversplitter,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::inserts::CrossoverSplitterSettings, SampleRate)>() as u64,
    state_bytes: size_of::<([[[f32; 4]; 4]; 2],)>() as u64,
};
fn prepare_frequencyshifter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::FrequencyShifter { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(-1000.0..=1000.0).contains(&settings.shift.as_f32()) {
        return Err(insert_range(node, "shift"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(0.0..=1.0).contains(&settings.mode.as_f32()) {
        return Err(insert_range(node, "mode"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::FrequencyShifter {
        settings,
        rate: ctx.rate,
    })
}
static FREQUENCY_SHIFTER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::FrequencyShifter,
    name: "frequency_shifter",
    kernel: kernels::FREQUENCY_SHIFTER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_frequencyshifter,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::inserts::FrequencyShifterSettings, SampleRate)>() as u64,
    state_bytes: size_of::<([[[[f32; 4]; 4]; 2]; 2], [f32; 2], crate::dsp::Phase)>() as u64,
};
fn modal_resonator_line(
    _settings: crate::inserts::ModalResonatorSettings,
    _rate: SampleRate,
) -> usize {
    64
}
fn timing_modalresonator(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::ModalResonator { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(modal_resonator_line(settings, rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_modalresonator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ModalResonator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(24..=96).contains(&settings.base_note.as_u8()) {
        return Err(insert_range(node, "base_note"));
    }
    if !(0.0..=1.0).contains(&settings.spread.as_f32()) {
        return Err(insert_range(node, "spread"));
    }
    if !(4..=16).contains(&settings.modes.as_u8()) {
        return Err(insert_range(node, "modes"));
    }
    if !(0.0..=1.0).contains(&settings.decay.as_f32()) {
        return Err(insert_range(node, "decay"));
    }
    if !(0.0..=1.0).contains(&settings.brightness.as_f32()) {
        return Err(insert_range(node, "brightness"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let default_root = crate::dsp_math::midi_note_to_frequency_12tet(settings.base_note);
    let root = ctx.tuning.map_or(default_root, |tuning| {
        tuning.frequency_of(settings.base_note)
    });
    // Reject sub-audible roots (< 20 Hz) from arbitrary custom tuning tables.
    if !(20.0..=f32::MAX).contains(&root.as_f32()) {
        return Err(insert_range(
            node,
            "base_note tuned frequency (minimum 20 Hz)",
        ));
    }
    let custom_tuned = root.as_f32().to_bits() != default_root.as_f32().to_bits();
    Ok(PreparedNode::ModalResonator {
        settings,
        rate: ctx.rate,
        line: modal_resonator_line(settings, ctx.rate),
        root,
        custom_tuned,
    })
}
static MODAL_RESONATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ModalResonator,
    name: "modal_resonator",
    kernel: kernels::MODAL_RESONATOR,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_modalresonator,
    timing: timing_modalresonator,
    prepared_bytes: size_of::<(
        crate::inserts::ModalResonatorSettings,
        SampleRate,
        usize,
        crate::quantities::Hertz,
        bool,
    )>() as u64,
    state_bytes: size_of::<(crate::dsp::NoiseState, bool)>() as u64,
};
fn bbd_delay_line(_settings: crate::inserts::BbdDelaySettings, rate: SampleRate) -> usize {
    ((1.0005 * rate.as_f32()).ceil() as usize).saturating_add(2)
}
fn timing_bbddelay(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::BbdDelay { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(bbd_delay_line(settings, rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_bbddelay(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::BbdDelay { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.01..=1.0).contains(&settings.time.as_f32()) {
        return Err(insert_range(node, "time"));
    }
    if !(0.0..=0.95).contains(&settings.feedback.as_f32()) {
        return Err(insert_range(node, "feedback"));
    }
    if !(0.0..=1.0).contains(&settings.tone.as_f32()) {
        return Err(insert_range(node, "tone"));
    }
    if !(0.0..=1.0).contains(&settings.wow_flutter.as_f32()) {
        return Err(insert_range(node, "wow_flutter"));
    }
    if !(0.0..=1.0).contains(&settings.clock_noise.as_f32()) {
        return Err(insert_range(node, "clock_noise"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::BbdDelay {
        feedback_cutoff: crate::quantities::Hertz::new(
            800.0 * 15.0_f32.powf(settings.tone.as_f32()),
        )
        .map_err(|_| insert_range(node, "tone"))?,
        settings,
        rate: ctx.rate,
        line: bbd_delay_line(settings, ctx.rate),
    })
}
static BBD_DELAY: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::BbdDelay,
    name: "bbd_delay",
    kernel: kernels::BBD_DELAY,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_bbddelay,
    timing: timing_bbddelay,
    prepared_bytes: size_of::<(
        crate::inserts::BbdDelaySettings,
        crate::quantities::Hertz,
        SampleRate,
        usize,
    )>() as u64,
    state_bytes: size_of::<(usize, f32, u32, [f32; 2], [f32; 2])>() as u64,
};
fn reverb_line(settings: crate::inserts::ReverbSettings, rate: SampleRate) -> usize {
    let pre = (settings.pre_delay.as_f32() * rate.as_f32()).round() as usize;
    let room = (0.1 * rate.as_f32()).ceil() as usize;
    pre.saturating_add(room).saturating_add(3)
}
fn timing_reverb(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Reverb { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let history = FrameCount::new(reverb_line(settings, rate) as u64);
    NodeTiming {
        history,
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_reverb(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Reverb { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=2.0).contains(&settings.pre_delay.as_f32()) {
        return Err(insert_range(node, "pre_delay"));
    }
    if settings.low_cut.as_f32() <= 0.0 || settings.low_cut.as_f32() >= ctx.rate.as_f32() * 0.5 {
        return Err(insert_range(node, "low_cut"));
    }
    Ok(PreparedNode::Reverb {
        settings,
        rate: ctx.rate,
        line: reverb_line(settings, ctx.rate),
    })
}
static REVERB: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Reverb,
    name: "reverb",
    kernel: kernels::REVERB,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_reverb,
    timing: timing_reverb,
    prepared_bytes: size_of::<(crate::inserts::ReverbSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(usize, [f32; 2], [f32; 2])>() as u64,
};
fn chorus_line(_settings: crate::inserts::ChorusSettings, rate: SampleRate) -> usize {
    (0.035 * rate.as_f32()).ceil() as usize + 2
}
fn timing_chorus(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Chorus { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let history = FrameCount::new(chorus_line(settings, rate) as u64);
    NodeTiming {
        history,
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_chorus(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Chorus { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=20.0).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(1.0..=4.0).contains(&f32::from(settings.voices.as_u8())) {
        return Err(insert_range(node, "voices"));
    }
    Ok(PreparedNode::Chorus {
        settings,
        rate: ctx.rate,
        line: chorus_line(settings, ctx.rate),
    })
}
static CHORUS: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Chorus,
    name: "chorus",
    kernel: kernels::CHORUS,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_chorus,
    timing: timing_chorus,
    prepared_bytes: size_of::<(crate::inserts::ChorusSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(usize, f32)>() as u64,
};
fn eq_sections(settings: crate::inserts::EqSettings, rate: SampleRate) -> [[f64; 5]; 3] {
    let rate = f64::from(rate.as_f32());
    let shelf = |hz: f32, db: f32, high: bool| {
        let k = (std::f64::consts::PI * f64::from(hz) / rate).tan();
        let gain = 10.0_f64.powf(f64::from(db) / 20.0);
        let (lo, hi) = if high { (1.0, gain) } else { (gain, 1.0) };
        [
            (hi + k * lo) / (1.0 + k),
            (k * lo - hi) / (1.0 + k),
            0.0,
            (k - 1.0) / (k + 1.0),
            0.0,
        ]
    };
    let a = 10.0_f64.powf(f64::from(settings.mid_gain.as_f32()) / 40.0);
    let (s, c) =
        (std::f64::consts::TAU * f64::from(settings.mid_frequency.as_f32()) / rate).sin_cos();
    let alpha = s / (2.0 * f64::from(settings.mid_q.as_f32()));
    let denom = 1.0 + alpha / a;
    [
        shelf(
            settings.low_frequency.as_f32(),
            settings.low_gain.as_f32(),
            false,
        ),
        [
            (1.0 + alpha * a) / denom,
            -2.0 * c / denom,
            (1.0 - alpha * a) / denom,
            -2.0 * c / denom,
            (1.0 - alpha / a) / denom,
        ],
        shelf(
            settings.high_frequency.as_f32(),
            settings.high_gain.as_f32(),
            true,
        ),
    ]
}
fn prepare_eq(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Eq { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(-48.0..=48.0).contains(&settings.low_gain.as_f32()) {
        return Err(insert_range(node, "low_gain"));
    }
    if !(-48.0..=48.0).contains(&settings.mid_gain.as_f32()) {
        return Err(insert_range(node, "mid_gain"));
    }
    if !(-48.0..=48.0).contains(&settings.high_gain.as_f32()) {
        return Err(insert_range(node, "high_gain"));
    }
    if !(0.05..=32.0).contains(&settings.mid_q.as_f32()) {
        return Err(insert_range(node, "mid_q"));
    }
    if settings.low_frequency.as_f32() <= 0.0
        || settings.low_frequency.as_f32() >= ctx.rate.as_f32() * 0.5
    {
        return Err(insert_range(node, "low_frequency"));
    }
    if settings.mid_frequency.as_f32() <= 0.0
        || settings.mid_frequency.as_f32() >= ctx.rate.as_f32() * 0.5
    {
        return Err(insert_range(node, "mid_frequency"));
    }
    if settings.high_frequency.as_f32() <= 0.0
        || settings.high_frequency.as_f32() >= ctx.rate.as_f32() * 0.5
    {
        return Err(insert_range(node, "high_frequency"));
    }
    Ok(PreparedNode::Eq {
        mix: settings.mix,
        sections: eq_sections(settings, ctx.rate),
    })
}
static EQ: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Eq,
    name: "eq",
    kernel: kernels::EQ,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_eq,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(NormalizedValue, [[f64; 5]; 3])>() as u64,
    state_bytes: size_of::<([[[f64; 2]; 3]; 2],)>() as u64,
};
fn limiter_line(settings: crate::inserts::LimiterSettings, rate: SampleRate) -> usize {
    (settings.look_ahead.as_f32() * 0.001 * rate.as_f32()).round() as usize
}
fn timing_limiter(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Limiter { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let line = limiter_line(settings, rate);
    NodeTiming {
        history: FrameCount::new(kernels::limiter_history_frames(line) as u64),
        latency: FrameCount::new(line as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_limiter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Limiter { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=100.0).contains(&settings.look_ahead.as_f32()) {
        return Err(insert_range(node, "look_ahead"));
    }
    if !(0.0..=10000.0).contains(&settings.release.as_f32()) {
        return Err(insert_range(node, "release"));
    }
    if !(-96.0..=0.0).contains(&settings.ceiling.as_f32()) {
        return Err(insert_range(node, "ceiling"));
    }
    Ok(PreparedNode::Limiter {
        settings,
        rate: ctx.rate,
        line: limiter_line(settings, ctx.rate),
    })
}
static LIMITER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Limiter,
    name: "limiter",
    kernel: kernels::LIMITER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_limiter,
    timing: timing_limiter,
    prepared_bytes: size_of::<(crate::inserts::LimiterSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(usize, f32, f32, f32)>() as u64,
};
fn reverse_gate_reverb_line(
    settings: crate::inserts::ReverseGateReverbSettings,
    rate: SampleRate,
) -> usize {
    crate::dsp_math::ms_to_samples(settings.window, rate)
        .max(1)
        .saturating_mul(2)
}
fn timing_reversegatereverb(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::ReverseGateReverb { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(reverse_gate_reverb_line(settings, rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_reversegatereverb(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ReverseGateReverb { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(100.0..=2000.0).contains(&settings.window.as_f32()) {
        return Err(insert_range(node, "window"));
    }
    if !(-60.0..=0.0).contains(&settings.threshold.as_f32()) {
        return Err(insert_range(node, "threshold"));
    }
    if !(20.0..=500.0).contains(&settings.gate_time.as_f32()) {
        return Err(insert_range(node, "gate_time"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::ReverseGateReverb {
        settings,
        rate: ctx.rate,
        line: reverse_gate_reverb_line(settings, ctx.rate),
    })
}
static REVERSE_GATE_REVERB: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ReverseGateReverb,
    name: "reverse_gate_reverb",
    kernel: kernels::REVERSE_GATE_REVERB,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_reversegatereverb,
    timing: timing_reversegatereverb,
    prepared_bytes: size_of::<(crate::inserts::ReverseGateReverbSettings, SampleRate, usize)>()
        as u64,
    state_bytes: size_of::<(usize, usize, usize, bool, f32, usize, usize)>() as u64,
};
fn granular_fx_line(settings: crate::inserts::GranularFxSettings, rate: SampleRate) -> usize {
    ((settings.buffer.as_f32() * rate.as_f32()) as usize)
        .max(32)
        .saturating_add(64 * 3)
}
fn timing_granularfx(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::GranularFx { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(granular_fx_line(settings, rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_granularfx(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::GranularFx { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.5..=4.0).contains(&settings.buffer.as_f32()) {
        return Err(insert_range(node, "buffer"));
    }
    if !(10.0..=120.0).contains(&settings.grain_size.as_f32()) {
        return Err(insert_range(node, "grain_size"));
    }
    if !(0.0..=1.0).contains(&settings.density.as_f32()) {
        return Err(insert_range(node, "density"));
    }
    if !(0.0..=1.0).contains(&settings.position.as_f32()) {
        return Err(insert_range(node, "position"));
    }
    if !(0.0..=1.0).contains(&settings.pos_spread.as_f32()) {
        return Err(insert_range(node, "pos_spread"));
    }
    if !(0.0..=1.0).contains(&settings.pitch_spread.as_f32()) {
        return Err(insert_range(node, "pitch_spread"));
    }
    if !(0.0..=1.0).contains(&settings.pan_spread.as_f32()) {
        return Err(insert_range(node, "pan_spread"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(8.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::GranularFx {
        settings,
        rate: ctx.rate,
        line: granular_fx_line(settings, ctx.rate),
    })
}
static GRANULAR_FX: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::GranularFx,
    name: "granular_fx",
    kernel: kernels::GRANULAR_FX,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::GRANULAR_FX_FREEZE,
        name: "freeze",
        default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
        law: ModulationLaw::ThresholdedBoolean,
        smoothing: Smoothing::None,
        control: kernels::GRANULAR_FX_FREEZE,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_granularfx,
    timing: timing_granularfx,
    prepared_bytes: size_of::<(crate::inserts::GranularFxSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(usize, f32, crate::dsp::NoiseState, usize, bool)>() as u64,
};
fn shimmer_history_frames(rate: SampleRate) -> usize {
    let sr = rate
        .as_f32()
        .max(1.0)
        .min(SampleRate::MAX_SUPPORTED.as_f32());
    kernels::shimmer_bank_len(0)
        .saturating_add(((0.5 * sr) as usize).max(1))
        .max(kernels::shimmer_bank_len(1).saturating_add(kernels::shimmer_ring_len(rate)))
}
fn shimmer_reverb_line(
    _settings: crate::inserts::ShimmerReverbSettings,
    rate: SampleRate,
) -> usize {
    shimmer_history_frames(rate)
}
fn timing_shimmerreverb(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::ShimmerReverb { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(shimmer_reverb_line(settings, rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_shimmerreverb(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ShimmerReverb { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.room_size.as_f32()) {
        return Err(insert_range(node, "room_size"));
    }
    if !(0.0..=1.0).contains(&settings.decay.as_f32()) {
        return Err(insert_range(node, "decay"));
    }
    if !(0.0..=1.0).contains(&settings.damping.as_f32()) {
        return Err(insert_range(node, "damping"));
    }
    if !(0.0..=0.5).contains(&settings.pre_delay.as_f32()) {
        return Err(insert_range(node, "pre_delay"));
    }
    if !(-12.0..=24.0).contains(&settings.pitch.as_f32()) {
        return Err(insert_range(node, "pitch"));
    }
    if !(0.0..=1.0).contains(&settings.shimmer.as_f32()) {
        return Err(insert_range(node, "shimmer"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::ShimmerReverb {
        settings,
        rate: ctx.rate,
        line: shimmer_reverb_line(settings, ctx.rate),
    })
}
static SHIMMER_REVERB: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ShimmerReverb,
    name: "shimmer_reverb",
    kernel: kernels::SHIMMER_REVERB,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_shimmerreverb,
    timing: timing_shimmerreverb,
    prepared_bytes: size_of::<(crate::inserts::ShimmerReverbSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(
        [usize; 8],
        [crate::dsp::Phase; 8],
        [f32; 8],
        [f32; 8],
        usize,
        usize,
        f32,
        f32,
    )>() as u64,
};
fn timing_convolver(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Convolver { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    let layout = crate::convolution::Layout::new(settings, rate);
    NodeTiming {
        history: FrameCount::new(layout.frames() as u64),
        latency: FrameCount::new(crate::convolution::LATENCY_FRAMES as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_convolver(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Convolver { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    if !(0.1..=1.0).contains(&settings.decay.as_f32()) {
        return Err(insert_range(node, "decay"));
    }
    for (key, value) in [
        ("mix", settings.mix),
        ("brightness", settings.brightness),
        ("dynamic", settings.dynamic),
    ] {
        if !(0.0..=1.0).contains(&value.as_f32()) {
            return Err(insert_range(node, key));
        }
    }
    if !(0.0..=200.0).contains(&settings.pre_delay.as_f32()) {
        return Err(insert_range(node, "pre_delay"));
    }
    let rate = ctx.rate;
    Ok(PreparedNode::Convolver {
        settings,
        rate,
        layout: crate::convolution::Layout::new(settings, rate),
    })
}
static CONVOLVER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Convolver,
    name: "convolver",
    kernel: kernels::CONVOLVER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_convolver,
    timing: timing_convolver,
    prepared_bytes: size_of::<(
        crate::inserts::ConvolverSettings,
        SampleRate,
        crate::convolution::Layout,
    )>() as u64,
    state_bytes: size_of::<crate::convolution::State>() as u64,
};
fn timing_phasevocoder(kind: IrNodeKind, _: SampleRate) -> NodeTiming {
    let IrNodeKind::PhaseVocoder { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(settings.processing().history(settings.fft_size) as u64),
        latency: FrameCount::new((settings.fft_size.size() - 1) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_phasevocoder(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::PhaseVocoder { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(-24.0..=24.0).contains(&settings.pitch_shift.as_f32()) {
        return Err(insert_range(node, "pitch_shift"));
    }
    Ok(PreparedNode::PhaseVocoder { settings })
}
static PHASE_VOCODER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::PhaseVocoder,
    name: "phase_vocoder",
    kernel: kernels::PHASE_VOCODER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_phasevocoder,
    timing: timing_phasevocoder,
    prepared_bytes: size_of::<crate::inserts::PhaseVocoderSettings>() as u64,
    state_bytes: size_of::<[crate::spectral::StreamState; 2]>() as u64,
};
fn timing_spectralblur(kind: IrNodeKind, _: SampleRate) -> NodeTiming {
    let IrNodeKind::SpectralBlur { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(settings.processing().history(settings.fft_size) as u64),
        latency: FrameCount::new((settings.fft_size.size() - 1) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_spectralblur(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::SpectralBlur { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };

    for (key, value) in [
        ("mix", settings.mix),
        ("blur_time", settings.blur_time),
        ("blur_freq", settings.blur_freq),
    ] {
        if !(0.0..=1.0).contains(&value.as_f32()) {
            return Err(insert_range(node, key));
        }
    }
    Ok(PreparedNode::SpectralBlur { settings })
}
static SPECTRAL_BLUR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::SpectralBlur,
    name: "spectral_blur",
    kernel: kernels::SPECTRAL_BLUR,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[ControlSpec {
        controller: false,
        parameter: parameters::SPECTRAL_BLUR_FREEZE,
        name: "freeze",
        default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
        law: ModulationLaw::ThresholdedBoolean,
        smoothing: Smoothing::None,
        control: kernels::SPECTRAL_BLUR_FREEZE,
        rate: ControlRate::Quantum,
        magnitude: None,
    }],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_spectralblur,
    timing: timing_spectralblur,
    prepared_bytes: size_of::<crate::inserts::SpectralBlurSettings>() as u64,
    state_bytes: size_of::<[crate::spectral::StreamState; 2]>() as u64,
};
fn vocoder_line(settings: crate::inserts::VocoderSettings, rate: SampleRate) -> usize {
    let sr = rate
        .as_f32()
        .max(1.0)
        .min(SampleRate::MAX_SUPPORTED.as_f32());
    let max_frames = ((50.0 * 0.001 * sr).ceil() as usize).max(64);
    ((settings.window_size.as_f32() * 0.001 * sr) as usize).clamp(64, max_frames)
}
fn timing_vocoder(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::Vocoder { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(vocoder_line(settings, rate) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_vocoder(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Vocoder { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.order.as_f32()) {
        return Err(insert_range(node, "order"));
    }
    if !(5.0..=50.0).contains(&settings.window_size.as_f32()) {
        return Err(insert_range(node, "window_size"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::Vocoder {
        settings,
        rate: ctx.rate,
        line: vocoder_line(settings, ctx.rate),
    })
}
static VOCODER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Vocoder,
    name: "vocoder",
    kernel: kernels::VOCODER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_vocoder,
    timing: timing_vocoder,
    prepared_bytes: size_of::<(crate::inserts::VocoderSettings, SampleRate, usize)>() as u64,
    state_bytes: size_of::<(usize, f32, f32, f32, [f32; 33])>() as u64,
};
fn prepare_bodyresonance(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::BodyResonance { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !settings.freq.as_f32().is_finite() || settings.freq.as_f32() < 0.0 {
        return Err(insert_range(node, "freq"));
    }
    if !(0.0..=1.0).contains(&settings.resonance.as_f32()) {
        return Err(insert_range(node, "resonance"));
    }
    if !(0.0..=1.0).contains(&settings.size.as_f32()) {
        return Err(insert_range(node, "size"));
    }
    if !(0.0..=1.0).contains(&settings.bright.as_f32()) {
        return Err(insert_range(node, "bright"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::BodyResonance {
        settings,
        rate: ctx.rate,
    })
}
static BODY_RESONANCE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::BodyResonance,
    name: "body_resonance",
    kernel: kernels::BODY_RESONANCE,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_bodyresonance,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::BodyResonanceSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::BodyResonanceState>() as u64,
};
fn check_voice_controls<const N: usize>(
    node: NodeId,
    controls: [(&'static str, f32, core::ops::RangeInclusive<f32>); N],
) -> Result<(), CompileError> {
    for (name, value, range) in controls {
        if !range.contains(&value) {
            return Err(insert_range(node, name));
        }
    }
    Ok(())
}
fn prepare_vectormixer(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VectorMixer { x, y } = kind else {
        return Err(declared_for_another_kind(node));
    };
    check_voice_controls(
        node,
        [("x", x.as_f32(), -1.0..=1.0), ("y", y.as_f32(), -1.0..=1.0)],
    )?;
    Ok(PreparedNode::VectorMixer { x, y })
}
static VECTOR_MIXER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VectorMixer,
    name: "vector_mixer",
    kernel: kernels::VECTOR_MIXER,
    ports: &[
        AUDIO_IN,
        PortSpec::new(
            crate::ir::PortId::new(1),
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            crate::ir::PortId::new(2),
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            crate::ir::PortId::new(3),
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            crate::ir::PortId::new(4),
            PortDirection::Input,
            SignalDomain::Control,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            crate::ir::PortId::new(5),
            PortDirection::Input,
            SignalDomain::Control,
            ChannelLayout::Mono,
        ),
        AUDIO_OUT,
    ],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_vectormixer,
    timing: undeclared_timing,
    prepared_bytes: size_of::<[crate::controller::BipolarValue; 2]>() as u64,
    state_bytes: 0,
};
fn prepare_ladderfilter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::LadderFilter { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(20.0..=20000.0).contains(&settings.cutoff.as_f32()) {
        return Err(insert_range(node, "cutoff"));
    }
    if !(0.0..=1.0).contains(&settings.resonance.as_f32()) {
        return Err(insert_range(node, "resonance"));
    }
    if !settings.drive.as_f32().is_finite() {
        return Err(insert_range(node, "drive"));
    }
    if !(41.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::LadderFilter {
        settings,
        rate: ctx.rate,
    })
}
static LADDER_FILTER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::LadderFilter,
    name: "ladder_filter",
    kernel: kernels::LADDER_FILTER,
    ports: &[AUDIO_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_ladderfilter,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::LadderFilterSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::LadderFilterState>() as u64,
};
fn prepare_formantfilter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::FormantFilter { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.vowel.as_f32()) {
        return Err(insert_range(node, "vowel"));
    }
    if !(200.0..=5000.0).contains(&settings.cutoff.as_f32()) {
        return Err(insert_range(node, "cutoff"));
    }
    if !(0.0..=1.0).contains(&settings.resonance.as_f32()) {
        return Err(insert_range(node, "resonance"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if ctx.rate.as_f32() * 0.45 < 20.0
        || !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32())
    {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::FormantFilter {
        settings,
        rate: ctx.rate,
    })
}
static FORMANT_FILTER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::FormantFilter,
    name: "formant_filter",
    kernel: kernels::FORMANT_FILTER,
    ports: &[AUDIO_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_formantfilter,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::FormantFilterSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::FormantFilterState>() as u64,
};
fn prepare_driftgenerator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::DriftGenerator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.01..=5.0).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(0.0..=1.0).contains(&settings.depth.as_f32()) {
        return Err(insert_range(node, "depth"));
    }
    if !(0.0..=1.0).contains(&settings.smoothness.as_f32()) {
        return Err(insert_range(node, "smoothness"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::DriftGenerator {
        settings,
        rate: ctx.rate,
    })
}
static DRIFT_GENERATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::DriftGenerator,
    name: "drift_generator",
    kernel: kernels::DRIFT_GENERATOR,
    ports: &[VOICE_CV_IN, CONTROL_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_driftgenerator,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::DriftGeneratorSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::DriftGeneratorState>() as u64,
};
const VOICE_TRIGGER: ControlSpec<'static> = ControlSpec {
    controller: false,
    parameter: parameters::SAMPLER_TRIGGER,
    name: "trigger",
    default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
    law: ModulationLaw::ThresholdedBoolean,
    smoothing: Smoothing::None,
    control: kernels::SAMPLER_TRIGGER,
    rate: ControlRate::Sample,
    magnitude: Some(NoteMagnitude::Trigger),
};
const VOICE_KEY: ControlSpec<'static> = ControlSpec {
    controller: false,
    parameter: parameters::KEYBOARD_KEY,
    name: "key_number",
    default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::ZERO),
    law: ModulationLaw::NormalizedAdditive,
    smoothing: Smoothing::None,
    control: kernels::KEYBOARD_KEY,
    rate: ControlRate::Sample,
    magnitude: Some(NoteMagnitude::KeyNumber),
};
const VOICE_PITCH: ControlSpec<'static> = ControlSpec {
    controller: false,
    parameter: parameters::SAMPLER_PITCH,
    name: "pitch",
    default: ParameterDefault::Hertz(crate::quantities::Hertz::ZERO),
    law: ModulationLaw::SemitoneAdditive,
    smoothing: Smoothing::None,
    control: kernels::SAMPLER_PITCH,
    rate: ControlRate::Sample,
    magnitude: Some(NoteMagnitude::Pitch),
};
const VOICE_VELOCITY: ControlSpec<'static> = ControlSpec {
    controller: false,
    parameter: parameters::SAMPLER_VELOCITY,
    name: "velocity",
    default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::FULL),
    law: ModulationLaw::NormalizedAdditive,
    smoothing: Smoothing::None,
    control: kernels::SAMPLER_VELOCITY,
    rate: ControlRate::Sample,
    magnitude: Some(NoteMagnitude::Velocity),
};
fn timing_additiveosc(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_suboscillator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::SubOscillator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.level.as_f32()) {
        return Err(insert_range(node, "level"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    Ok(PreparedNode::SubOscillator {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static SUB_OSCILLATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::SubOscillator,
    name: "sub_oscillator",
    kernel: kernels::SUB_OSCILLATOR,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_suboscillator,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::voice::SubOscillatorSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::SubOscillatorState>() as u64,
};
fn prepare_additiveosc(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::AdditiveOsc { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.tilt.as_f32()) {
        return Err(insert_range(node, "tilt"));
    }
    if !(0.0..=1.0).contains(&settings.odd_even.as_f32()) {
        return Err(insert_range(node, "odd_even"));
    }
    if !(0.0..=1.0).contains(&settings.brightness.as_f32()) {
        return Err(insert_range(node, "brightness"));
    }
    if !(0.0..=1.0).contains(&settings.stretch.as_f32()) {
        return Err(insert_range(node, "stretch"));
    }
    if !(0.0..=1.0).contains(&settings.randomize.as_f32()) {
        return Err(insert_range(node, "randomize"));
    }
    if !(0.0..=1.0).contains(&settings.level.as_f32()) {
        return Err(insert_range(node, "level"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    Ok(PreparedNode::AdditiveOsc {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static ADDITIVE_OSC: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::AdditiveOsc,
    name: "additive_osc",
    kernel: kernels::ADDITIVE_OSC,
    ports: &[VOICE_CV_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_additiveosc,
    timing: timing_additiveosc,
    prepared_bytes: size_of::<(
        crate::voice::AdditiveOscSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::AdditiveOscState>() as u64,
};
fn prepare_amformant(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::AmFormant { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.0..=1.0).contains(&settings.vowel.as_f32()) {
        return Err(insert_range(node, "vowel"));
    }
    if !(0.0..=1.0).contains(&settings.carrier_ratio.as_f32()) {
        return Err(insert_range(node, "carrier_ratio"));
    }
    if !(0.0..=1.0).contains(&settings.depth.as_f32()) {
        return Err(insert_range(node, "depth"));
    }
    if !(0.0..=1.0).contains(&settings.level.as_f32()) {
        return Err(insert_range(node, "level"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;
    Ok(PreparedNode::AmFormant {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static AM_FORMANT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::AmFormant,
    name: "am_formant",
    kernel: kernels::AM_FORMANT,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_amformant,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::voice::AmFormantSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::AmFormantState>() as u64,
};
fn prepare_ringmod(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::RingMod { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.1..=20000.0).contains(&settings.carrier_freq.as_f32()) {
        return Err(insert_range(node, "carrier_freq"));
    }
    if !(0.0..=1.0).contains(&settings.mix.as_f32()) {
        return Err(insert_range(node, "mix"));
    }
    if !(0.0..=1.0).contains(&settings.freq_ratio.as_f32()) {
        return Err(insert_range(node, "freq_ratio"));
    }
    if !(0.0..=1.0).contains(&settings.key_track.as_f32()) {
        return Err(insert_range(node, "key_track"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;
    Ok(PreparedNode::RingMod {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static RING_MOD: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::RingMod,
    name: "ring_mod",
    kernel: kernels::RING_MOD,
    ports: &[AUDIO_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_ringmod,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::voice::RingModSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::RingModState>() as u64,
};
fn prepare_noise(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Noise { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    let (brown_pole, brown_gain) = crate::voice::ColorNoiseState::brown_coeffs(ctx.rate.as_f32());
    Ok(PreparedNode::Noise {
        settings,
        rate: ctx.rate,
        brown_pole,
        brown_gain,
    })
}
static NOISE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Noise,
    name: "noise",
    kernel: kernels::NOISE,
    ports: &[VOICE_CV_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_noise,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::NoiseSettings, SampleRate, f32, f32)>() as u64,
    state_bytes: size_of::<crate::voice::ColorNoiseState>() as u64,
};
const fn mono_audio_input(index: u16) -> PortSpec {
    PortSpec::new(
        crate::ir::PortId::new(index),
        PortDirection::Input,
        SignalDomain::Audio,
        ChannelLayout::Mono,
    )
}
const fn mono_control_input(index: u16) -> PortSpec {
    PortSpec::new(
        crate::ir::PortId::new(index),
        PortDirection::Input,
        SignalDomain::Control,
        ChannelLayout::Mono,
    )
}
fn prepare_mixer(
    node: NodeId,
    kind: IrNodeKind,
    _ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Mixer { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Mixer { settings })
}
fn prepare_controlmixer(
    node: NodeId,
    kind: IrNodeKind,
    _ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ControlMixer { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Mixer { settings })
}
static MIXER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Mixer,
    name: "mixer",
    kernel: kernels::MIXER,
    ports: &[
        mono_audio_input(0),
        mono_audio_input(1),
        mono_audio_input(2),
        mono_audio_input(3),
        mono_audio_input(4),
        mono_audio_input(5),
        mono_audio_input(6),
        mono_audio_input(7),
        AUDIO_OUT,
    ],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_mixer,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::voice::MixerSettings>() as u64,
    state_bytes: 0,
};
static CONTROL_MIXER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ControlMixer,
    name: "control_mixer",
    kernel: kernels::MIXER,
    ports: &[
        mono_control_input(0),
        mono_control_input(1),
        mono_control_input(2),
        mono_control_input(3),
        mono_control_input(4),
        mono_control_input(5),
        mono_control_input(6),
        mono_control_input(7),
        CONTROL_OUT,
    ],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_controlmixer,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::voice::MixerSettings>() as u64,
    state_bytes: 0,
};
fn timing_wavetable(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(crate::voice::wavetable::SAMPLES as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_wavetable(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Wavetable { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    let transpose = (settings.octave.as_f32() / 12.0 + settings.detune.as_f32() / 1200.0).exp2();
    let transpose = crate::quantities::Ratio::new(transpose)
        .map_err(|_| insert_range(node, "detune or octave"))?;
    Ok(PreparedNode::Wavetable {
        settings,
        glide,
        rate: ctx.rate,
        transpose,
    })
}
static WAVETABLE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Wavetable,
    name: "wavetable",
    kernel: kernels::WAVETABLE,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_wavetable,
    timing: timing_wavetable,
    prepared_bytes: size_of::<(
        crate::voice::WavetableSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
        crate::quantities::Ratio,
    )>() as u64,
    state_bytes: size_of::<crate::voice::WavetableState>() as u64,
};
fn prepare_mseg(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Mseg { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1..=16).contains(&settings.active.as_u8()) {
        return Err(insert_range(node, "active_count"));
    }
    let mut segments = settings.segments.map(|s| crate::voice::mseg::Segment {
        frames: SegmentFrames::new(0),
        target: s.target,
        curve: s.curve,
    });
    for (segment, authored) in segments
        .iter_mut()
        .zip(settings.segments)
        .take(settings.active.as_usize())
    {
        segment.frames = frames_in_scaled(authored.time, settings.scale, ctx.rate)
            .ok_or_else(|| insert_range(node, "scaled segment time"))?;
    }
    Ok(PreparedNode::Mseg {
        settings: crate::voice::PreparedMseg {
            segments,
            active: settings.active,
            sustain: settings.sustain,
            loop_start: settings.loop_start,
            loop_end: settings.loop_end,
            loop_enabled: settings.loop_enabled,
        },
    })
}
static MSEG: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Mseg,
    name: "mseg",
    kernel: kernels::MSEG,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, CONTROL_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_mseg,
    timing: undeclared_timing,
    prepared_bytes: size_of::<crate::voice::PreparedMseg>() as u64,
    state_bytes: size_of::<crate::voice::MsegState>() as u64,
};
fn prepare_audioinput(
    node: NodeId,
    kind: IrNodeKind,
    _ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::AudioInput { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::AudioInput { level: settings })
}
static AUDIO_INPUT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::AudioInput,
    name: "audio_input",
    kernel: kernels::AUDIO_INPUT,
    ports: &[AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_audioinput,
    timing: stateless_timing,
    prepared_bytes: size_of::<crate::quantities::Gain>() as u64,
    state_bytes: 0,
};
fn prepare_mechanicalnoise(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::MechanicalNoise { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !settings.duration.as_f32().is_finite() || settings.duration.as_f32() < 0.0 {
        return Err(insert_range(node, "duration"));
    }
    if !settings.cutoff.as_f32().is_finite() || settings.cutoff.as_f32() < 0.0 {
        return Err(insert_range(node, "cutoff"));
    }
    if !(0.0..=1.0).contains(&settings.vel_sens.as_f32()) {
        return Err(insert_range(node, "vel_sens"));
    }
    if !settings.level.as_f32().is_finite() {
        return Err(insert_range(node, "level"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::MechanicalNoise {
        settings,
        rate: ctx.rate,
    })
}
static MECHANICAL_NOISE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MechanicalNoise,
    name: "mechanical_noise",
    kernel: kernels::MECHANICAL_NOISE,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, AUDIO_OUT],
    controls: &[VOICE_VELOCITY, VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_mechanicalnoise,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::MechanicalNoiseSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::MechanicalNoiseState>() as u64,
};
fn prepare_kineticmodulator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::KineticModulator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.01..=10.0).contains(&settings.duration.as_f32()) {
        return Err(insert_range(node, "duration"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [("overshoot", settings.overshoot.as_f32(), 0.0..=1.0)],
    )?;
    Ok(PreparedNode::KineticModulator {
        settings,
        rate: ctx.rate,
    })
}
static KINETIC_MODULATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::KineticModulator,
    name: "kinetic_modulator",
    kernel: kernels::KINETIC_MODULATOR,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        CONTROL_OUT,
        SECOND_CONTROL_OUT,
        THIRD_CONTROL_OUT,
    ],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_kineticmodulator,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::KineticModulatorSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::KineticModulatorState>() as u64,
};
fn timing_fooglers(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(256),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_fooglers(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Fooglers { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.01..=1.0).contains(&settings.tap1.as_f32()) {
        return Err(insert_range(node, "tap1"));
    }
    if !(0.01..=1.0).contains(&settings.tap2.as_f32()) {
        return Err(insert_range(node, "tap2"));
    }
    if !(0.0..=0.99).contains(&settings.feedback.as_f32()) {
        return Err(insert_range(node, "feedback"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("damping", settings.damping.as_f32(), 0.0..=1.0),
            ("level", settings.level.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::Fooglers {
        settings,
        rate: ctx.rate,
    })
}
static FOOGLERS: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Fooglers,
    name: "fooglers",
    kernel: kernels::FOOGLERS,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_fooglers,
    timing: timing_fooglers,
    prepared_bytes: size_of::<(crate::voice::FooglersSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::FooglersState>() as u64,
};
fn prepare_lasynth(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::LaSynth { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=200.0).contains(&settings.attack_time.as_f32()) {
        return Err(insert_range(node, "attack_time"));
    }
    if !(1.0..=500.0).contains(&settings.x_fade_time.as_f32()) {
        return Err(insert_range(node, "x_fade_time"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("attack_type", settings.attack_type.as_f32(), 0.0..=1.0),
            ("attack_level", settings.attack_level.as_f32(), 0.0..=1.0),
            ("brightness", settings.brightness.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::LaSynth {
        settings,
        rate: ctx.rate,
    })
}
static LA_SYNTH: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::LaSynth,
    name: "la_synth",
    kernel: kernels::LA_SYNTH,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_lasynth,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::LaSynthSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::LaSynthState>() as u64,
};
fn timing_padsynth(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(crate::spectral::PAD_HISTORY as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_padsynth(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::PadSynth { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    if !(0.0..=f32::MAX).contains(&settings.base_freq.as_f32()) {
        return Err(insert_range(node, "base_freq"));
    }
    for (key, v) in [
        ("level", settings.level),
        ("bandwidth", settings.bandwidth),
        ("tilt", settings.tilt),
        ("detune", settings.detune),
    ] {
        if !(0.0..=1.0).contains(&v.as_f32()) {
            return Err(insert_range(node, key));
        }
    }
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;
    let base_bin = crate::spectral::pad_base_bin(settings, ctx.rate);
    Ok(PreparedNode::PadSynth {
        settings,
        rate: ctx.rate,
        base_bin,
        glide,
    })
}
static PAD_SYNTH: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::PadSynth,
    name: "pad_synth",
    kernel: kernels::PAD_SYNTH,
    ports: &[VOICE_CV_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_padsynth,
    timing: timing_padsynth,
    prepared_bytes: size_of::<(
        crate::voice::PadSynthSettings,
        SampleRate,
        f64,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::PadSynthState>() as u64,
};
fn prepare_chaoticosc(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::ChaoticOsc { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.01..=20.0).contains(&settings.rate.as_f32()) {
        return Err(insert_range(node, "rate"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("chaos", settings.chaos.as_f32(), 0.0..=1.0),
            ("depth", settings.depth.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::ChaoticOsc {
        settings,
        rate: ctx.rate,
    })
}
static CHAOTIC_OSC: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::ChaoticOsc,
    name: "chaotic_osc",
    kernel: kernels::CHAOTIC_OSC,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        CONTROL_OUT,
        SECOND_CONTROL_OUT,
    ],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_chaoticosc,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::ChaoticOscSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::ChaoticOscState>() as u64,
};
fn timing_mathoscillator(kind: IrNodeKind, _: SampleRate) -> NodeTiming {
    let keep = matches!(kind,IrNodeKind::MathOscillator{settings} if settings.algorithm==crate::voice::MathAlgo::KarplusStrong);
    NodeTiming {
        history: FrameCount::new(if keep {
            crate::voice::math_oscillator::DELAY_SIZE as u64
        } else {
            0
        }),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_mathoscillator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::MathOscillator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    check_voice_controls(
        node,
        [
            ("frequency", settings.frequency.as_f32(), 20.0..=20000.0),
            ("param_a", settings.param_a.as_f32(), 0.0..=1.0),
            ("param_b", settings.param_b.as_f32(), 0.0..=1.0),
            ("param_c", settings.param_c.as_f32(), 0.0..=1.0),
            ("level", settings.level.as_f32(), f32::MIN..=f32::MAX),
        ],
    )?;
    Ok(PreparedNode::MathOscillator {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static MATH_OSCILLATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MathOscillator,
    name: "math_oscillator",
    kernel: kernels::MATH_OSCILLATOR,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, THIRD_CV_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_mathoscillator,
    timing: timing_mathoscillator,
    prepared_bytes: size_of::<(
        crate::voice::MathOscillatorSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::MathOscillatorState>() as u64,
};
fn prepare_beatdetector(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::BeatDetector { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(20.0..=1000.0).contains(&settings.filter_freq.as_f32()) {
        return Err(insert_range(node, "filter_freq"));
    }
    if !(1.0..=500.0).contains(&settings.hold_time.as_f32()) {
        return Err(insert_range(node, "hold_time"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [("sensitivity", settings.sensitivity.as_f32(), 0.0..=1.0)],
    )?;
    Ok(PreparedNode::BeatDetector {
        settings,
        rate: ctx.rate,
    })
}
static BEAT_DETECTOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::BeatDetector,
    name: "beat_detector",
    kernel: kernels::BEAT_DETECTOR,
    ports: &[AUDIO_IN, CONTROL_OUT, SECOND_CONTROL_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_beatdetector,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::BeatDetectorSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::BeatDetectorState>() as u64,
};
fn timing_pitchtracker(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(crate::spectral::TRACKER_HISTORY as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_pitchtracker(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::PitchTracker { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(20.0..=500.0).contains(&settings.min_freq.as_f32()) {
        return Err(insert_range(node, "min_freq"));
    }
    if !(200.0..=8000.0).contains(&settings.max_freq.as_f32()) {
        return Err(insert_range(node, "max_freq"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("sensitivity", settings.sensitivity.as_f32(), 0.0..=1.0),
            ("smoothing", settings.smoothing.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::PitchTracker {
        settings,
        rate: ctx.rate,
    })
}
static PITCH_TRACKER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::PitchTracker,
    name: "pitch_tracker",
    kernel: kernels::PITCH_TRACKER,
    ports: &[AUDIO_IN, CONTROL_OUT, SECOND_CONTROL_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_pitchtracker,
    timing: timing_pitchtracker,
    prepared_bytes: size_of::<(crate::voice::PitchTrackerSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::PitchTrackerState>() as u64,
};
fn prepare_keyboardpanner(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::KeyboardPanner { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("spread", settings.spread.as_f32(), 0.0..=1.0),
            ("curve", settings.curve.as_f32(), -1.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::KeyboardPanner {
        settings,
        rate: ctx.rate,
    })
}
static KEYBOARD_PANNER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::KeyboardPanner,
    name: "keyboard_panner",
    kernel: kernels::KEYBOARD_PANNER,
    ports: &[AUDIO_IN, AUDIO_OUT, SECOND_AUDIO_OUT],
    controls: &[VOICE_KEY],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_keyboardpanner,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::KeyboardPannerSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::KeyboardPannerState>() as u64,
};
fn timing_fractalosc(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(128),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_fractalosc(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::FractalOsc { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    check_voice_controls(
        node,
        [
            ("roughness", settings.roughness.as_f32(), 0.0..=1.0),
            ("spacing", settings.spacing.as_f32(), 0.0..=1.0),
            ("dispersion", settings.dispersion.as_f32(), 0.0..=1.0),
            ("spread", settings.spread.as_f32(), 0.0..=1.0),
            ("level", settings.level.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::FractalOsc {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static FRACTAL_OSC: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::FractalOsc,
    name: "fractal_osc",
    kernel: kernels::FRACTAL_OSC,
    ports: &[VOICE_CV_IN, AUDIO_OUT, SECOND_AUDIO_OUT],
    controls: &[VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_fractalosc,
    timing: timing_fractalosc,
    prepared_bytes: size_of::<(
        crate::voice::FractalOscSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::FractalOscState>() as u64,
};
fn euclidean_pattern(settings: crate::voice::EuclideanSettings, pattern: &mut [bool; 32]) {
    let steps = settings.steps.as_usize();
    let pulses = settings.pulses.as_usize().min(steps);
    let rotation = settings.rotation.as_usize() % steps.max(1);

    // Clear pattern
    pattern.fill(false);

    if steps == 0 || pulses == 0 {
        return;
    }

    if pulses >= steps {
        // All steps are pulses
        for slot in pattern.iter_mut().take(steps) {
            *slot = true;
        }
        return;
    }

    // Björklund algorithm (fixed-size arrays to avoid heap allocation)
    let mut counts = [0u32; 32];
    let mut remainders = [0u32; 32];
    let mut level = 0;

    remainders[0] = pulses as u32;
    let mut divisor = (steps - pulses) as u32;

    loop {
        counts[level] = divisor / remainders[level];
        let new_remainder = divisor % remainders[level];
        divisor = remainders[level];
        if level + 1 >= remainders.len() {
            break;
        }
        remainders[level + 1] = new_remainder;
        level += 1;
        if remainders[level] <= 1 {
            break;
        }
    }
    counts[level] = divisor;

    // Build pattern from the tree
    let mut idx = 0;
    fn build(
        pattern: &mut [bool; 32],
        idx: &mut usize,
        level: i32,
        counts: &[u32],
        remainders: &[u32],
        _max_level: usize,
    ) {
        if level == -1 {
            if *idx < 32 {
                pattern[*idx] = false;
                *idx += 1;
            }
        } else if level == -2 {
            if *idx < 32 {
                pattern[*idx] = true;
                *idx += 1;
            }
        } else {
            let l = level as usize;
            for _ in 0..counts[l] {
                build(pattern, idx, level - 1, counts, remainders, _max_level);
            }
            if remainders[l] != 0 {
                build(pattern, idx, level - 2, counts, remainders, _max_level);
            }
        }
    }

    build(pattern, &mut idx, level as i32, &counts, &remainders, level);

    // Apply rotation
    if rotation > 0 {
        let mut rotated = [false; 32];
        for i in 0..steps {
            rotated[i] = pattern[(i + steps - rotation) % steps];
        }
        *pattern = rotated;
    }
}
fn prepare_euclidean(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Euclidean { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    if !(1..=32).contains(&settings.steps.as_u8())
        || settings.pulses.as_u8() > 32
        || settings.rotation.as_u8() > 31
    {
        return Err(insert_range(node, "euclidean pattern"));
    }
    let mut pattern = [false; 32];
    euclidean_pattern(settings, &mut pattern);
    check_voice_controls(
        node,
        [
            (
                "tempo",
                settings.tempo.as_f64() as f32,
                f32::from_bits(1)..=f32::MAX,
            ),
            ("swing", settings.swing.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::Euclidean {
        settings,
        pattern,
        rate: ctx.rate,
    })
}
static EUCLIDEAN: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Euclidean,
    name: "euclidean",
    kernel: kernels::EUCLIDEAN,
    ports: &[VOICE_CV_IN, CONTROL_OUT, SECOND_CONTROL_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_euclidean,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::EuclideanSettings, SampleRate, [bool; 32])>() as u64,
    state_bytes: size_of::<crate::voice::EuclideanState>() as u64,
};
fn prepare_randomgates(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::RandomGates { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            (
                "tempo",
                settings.tempo.as_f64() as f32,
                f32::from_bits(1)..=f32::MAX,
            ),
            ("density", settings.density.as_f32(), 0.0..=1.0),
            ("burst", settings.burst.as_f32(), 0.0..=1.0),
            ("gate_len", settings.gate_len.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::RandomGates {
        settings,
        rate: ctx.rate,
    })
}
static RANDOM_GATES: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::RandomGates,
    name: "random_gates",
    kernel: kernels::RANDOM_GATES,
    ports: &[VOICE_CV_IN, CONTROL_OUT, SECOND_CONTROL_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_randomgates,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::RandomGatesSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::RandomGatesState>() as u64,
};
fn prepare_turingmachine(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::TuringMachine { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    if !matches!(settings.length.as_u8(), 8 | 16) {
        return Err(insert_range(node, "Turing register length"));
    }
    check_voice_controls(
        node,
        [
            (
                "tempo",
                settings.tempo.as_f64() as f32,
                f32::from_bits(1)..=f32::MAX,
            ),
            ("mutation", settings.mutation.as_f32(), 0.0..=1.0),
            ("range", settings.range.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::TuringMachine {
        settings,
        rate: ctx.rate,
    })
}
static TURING_MACHINE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::TuringMachine,
    name: "turing_machine",
    kernel: kernels::TURING_MACHINE,
    ports: &[VOICE_CV_IN, CONTROL_OUT, SECOND_CONTROL_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_turingmachine,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::TuringMachineSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::TuringMachineState>() as u64,
};
fn timing_granularosc(_: IrNodeKind, rate: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(
            (crate::voice::grain_table_samples(rate.as_f32()) + crate::voice::GRAIN_POOL_SAMPLES)
                as u64,
        ),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_granularosc(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::GranularOsc { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    if !settings.level.as_f32().is_finite()
        || !(0.0..=f32::MAX).contains(&settings.grain_size.as_f32())
    {
        return Err(insert_range(node, "grain size or level"));
    }
    if ctx.rate.as_f32() < 16.0 {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("density", settings.density.as_f32(), 0.0..=1.0),
            ("position", settings.position.as_f32(), 0.0..=1.0),
            ("pos_spread", settings.pos_spread.as_f32(), 0.0..=1.0),
            ("pitch_spread", settings.pitch_spread.as_f32(), 0.0..=1.0),
            ("pan_spread", settings.pan_spread.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::GranularOsc {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static GRANULAR_OSC: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::GranularOsc,
    name: "granular_osc",
    kernel: kernels::GRANULAR_OSC,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        THIRD_CV_IN,
        AUDIO_OUT,
        SECOND_AUDIO_OUT,
        THIRD_AUDIO_OUT,
    ],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_granularosc,
    timing: timing_granularosc,
    prepared_bytes: size_of::<(
        crate::voice::GranularOscSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::GranularOscState>() as u64,
};
fn timing_vocaltract(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(crate::voice::tract::HISTORY as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_vocaltract(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VocalTract { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("tongue", settings.tongue.as_f32(), 0.0..=1.0),
            ("constriction", settings.constriction.as_f32(), 0.0..=1.0),
            ("lips", settings.lips.as_f32(), 0.0..=1.0),
            ("length", settings.length.as_f32(), 0.0..=1.0),
            ("nasality", settings.nasality.as_f32(), 0.0..=1.0),
            ("breathiness", settings.breathiness.as_f32(), 0.0..=1.0),
            ("level", settings.level.as_f32(), 0.0..=1.0),
        ],
    )?;
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;
    let aa_stages = crate::voice::tract::prepare_anti_alias(ctx.rate);
    Ok(PreparedNode::VocalTract {
        settings,
        rate: ctx.rate,
        glide,
        aa_stages,
    })
}
static VOCAL_TRACT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VocalTract,
    name: "vocal_tract",
    kernel: kernels::VOCAL_TRACT,
    ports: &[VOICE_CV_IN, AMPLIFIER_CONTROL_IN, THIRD_CV_IN, AUDIO_OUT],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_vocaltract,
    timing: timing_vocaltract,
    prepared_bytes: size_of::<(
        crate::voice::VocalTractSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
        Option<[[f32; 3]; 2]>,
    )>() as u64,
    state_bytes: size_of::<crate::voice::VocalTractState>() as u64,
};
fn timing_spatialpanner(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        history: FrameCount::new(crate::voice::spatial::HISTORY as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_spatialpanner(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::SpatialPanner { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("x", settings.x.as_f32(), -1.0..=1.0),
            ("y", settings.y.as_f32(), -1.0..=1.0),
            ("z", settings.z.as_f32(), -1.0..=1.0),
            ("diffusion", settings.diffusion.as_f32(), 0.0..=1.0),
            ("er_level", settings.er_level.as_f32(), 0.0..=1.0),
            ("direct_level", settings.direct_level.as_f32(), 0.0..=1.0),
            ("absorption", settings.absorption.as_f32(), 0.0..=1.0),
            (
                "air_absorption",
                settings.air_absorption.as_f32(),
                0.0..=1.0,
            ),
            ("distance", settings.distance.as_f32(), 0.0..=1.0),
        ],
    )?;
    Ok(PreparedNode::SpatialPanner {
        settings,
        rate: ctx.rate,
    })
}
static SPATIAL_PANNER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::SpatialPanner,
    name: "spatial_panner",
    kernel: kernels::SPATIAL_PANNER,
    ports: &[
        AUDIO_IN,
        AMPLIFIER_CONTROL_IN,
        THIRD_CV_IN,
        FOURTH_CV_IN,
        FIFTH_CV_IN,
        AUDIO_OUT,
        SECOND_AUDIO_OUT,
    ],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_spatialpanner,
    timing: timing_spatialpanner,
    prepared_bytes: size_of::<(crate::voice::SpatialPannerSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::SpatialPannerState>() as u64,
};
fn timing_fof(kind: IrNodeKind, _: SampleRate) -> NodeTiming {
    let IrNodeKind::Fof { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(crate::voice::choir::history(settings.unison_voices, true) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_fof(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Fof { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    if ctx.rate.as_f32() < 48.0 {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("vowel", settings.vowel.as_f32(), 0.0..=1.0),
            ("formant_shift", settings.formant_shift.as_f32(), 0.0..=1.0),
            ("skirt", settings.skirt.as_f32(), 0.0..=1.0),
            ("bandwidth", settings.bandwidth.as_f32(), 0.0..=1.0),
            ("breathiness", settings.breathiness.as_f32(), 0.0..=1.0),
            (
                "vibrato_rate",
                settings.vibrato_rate.as_f32(),
                0.0..=f32::MAX,
            ),
            (
                "vibrato_depth",
                settings.vibrato_depth.as_f32(),
                f32::MIN..=f32::MAX,
            ),
            ("unison_voices", settings.unison_voices.as_f32(), 0.0..=1.0),
            (
                "unison_detune",
                settings.unison_detune.as_f32(),
                f32::MIN..=f32::MAX,
            ),
            ("unison_spread", settings.unison_spread.as_f32(), 0.0..=1.0),
            ("level", settings.level.as_f32(), 0.0..=1.0),
        ],
    )?;
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;
    Ok(PreparedNode::Fof {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static FOF: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Fof,
    name: "fof",
    kernel: kernels::FOF,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        THIRD_CV_IN,
        AUDIO_OUT,
        SECOND_AUDIO_OUT,
        THIRD_AUDIO_OUT,
    ],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_fof,
    timing: timing_fof,
    prepared_bytes: size_of::<(
        crate::voice::FofSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::FofState>() as u64,
};
fn timing_voicesynth(kind: IrNodeKind, _: SampleRate) -> NodeTiming {
    let IrNodeKind::VoiceSynth { settings } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        history: FrameCount::new(crate::voice::choir::history(settings.unison_voices, false) as u64),
        ..NodeTiming::UNDECLARED
    }
}
fn prepare_voicesynth(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VoiceSynth { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    if ctx.rate.as_f32() < 48.0 {
        return Err(insert_range(node, "sample rate"));
    }
    check_voice_controls(
        node,
        [
            ("vowel", settings.vowel.as_f32(), 0.0..=1.0),
            ("formant_shift", settings.formant_shift.as_f32(), 0.0..=1.0),
            ("breathiness", settings.breathiness.as_f32(), 0.0..=1.0),
            ("open_quotient", settings.open_quotient.as_f32(), 0.0..=1.0),
            ("tilt", settings.tilt.as_f32(), 0.0..=1.0),
            (
                "vibrato_rate",
                settings.vibrato_rate.as_f32(),
                0.0..=f32::MAX,
            ),
            (
                "vibrato_depth",
                settings.vibrato_depth.as_f32(),
                f32::MIN..=f32::MAX,
            ),
            ("unison_voices", settings.unison_voices.as_f32(), 0.0..=1.0),
            (
                "unison_detune",
                settings.unison_detune.as_f32(),
                f32::MIN..=f32::MAX,
            ),
            ("unison_spread", settings.unison_spread.as_f32(), 0.0..=1.0),
            ("level", settings.level.as_f32(), 0.0..=1.0),
        ],
    )?;
    let glide = prepare_pitch_glide(node, scope_glide_for_node(node, ctx), ctx.rate)?;
    Ok(PreparedNode::VoiceSynth {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static VOICE_SYNTH: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VoiceSynth,
    name: "voice_synth",
    kernel: kernels::VOICE_SYNTH,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        THIRD_CV_IN,
        AUDIO_OUT,
        SECOND_AUDIO_OUT,
        THIRD_AUDIO_OUT,
    ],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_voicesynth,
    timing: timing_voicesynth,
    prepared_bytes: size_of::<(
        crate::voice::VoiceSynthSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::VoiceSynthState>() as u64,
};
fn prepare_sidoscillator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::SidOscillator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    check_voice_controls(
        node,
        [("level", settings.level.as_f32(), f32::MIN..=f32::MAX)],
    )?;
    Ok(PreparedNode::SidOscillator {
        settings,
        rate: ctx.rate,
        glide,
    })
}
static SID_OSCILLATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::SidOscillator,
    name: "sid_oscillator",
    kernel: kernels::SID_OSCILLATOR,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        SID_SYNC_IN,
        SID_RING_IN,
        FIFTH_CV_IN,
        AUDIO_OUT,
        SECOND_AUDIO_OUT,
    ],
    controls: &[VOICE_TRIGGER, VOICE_PITCH],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_sidoscillator,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(
        crate::voice::SidOscillatorSettings,
        SampleRate,
        crate::voice::PreparedPitchGlide,
    )>() as u64,
    state_bytes: size_of::<crate::voice::SidOscillatorState>() as u64,
};
fn prepare_oscillator(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Oscillator { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    let glide = prepare_oscillator_glide(node, settings.glide_time, ctx)?;
    if !settings.frequency.as_f32().is_finite() || settings.frequency.as_f32() <= 0.0 {
        return Err(insert_range(node, "frequency"));
    }
    if !settings.level.as_f32().is_finite() || settings.level.as_f32() < 0.0 {
        return Err(insert_range(node, "level"));
    }
    check_voice_controls(
        node,
        [
            ("pulse_width", settings.pulse_width.as_f32(), 0.0..=1.0),
            ("phase", settings.phase.as_f32(), 0.0..=1.0),
            ("fm_amount", settings.fm_amount.as_f32(), -1.0..=1.0),
            ("unison_spread", settings.unison_spread.as_f32(), 0.0..=1.0),
            (
                "unison_phase_random",
                settings.unison_phase_random.as_f32(),
                0.0..=1.0,
            ),
            (
                "cross_mod_amount",
                settings.cross_mod_amount.as_f32(),
                0.0..=1.0,
            ),
        ],
    )?;
    let prepared = crate::voice::PreparedOscillator::new(settings, ctx.rate, glide)
        .map_err(|field| insert_range(node, field))?;
    Ok(PreparedNode::Oscillator(prepared))
}
static OSCILLATOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Oscillator,
    name: "oscillator",
    kernel: kernels::OSCILLATOR,
    ports: &[
        VOICE_CV_IN,
        AMPLIFIER_CONTROL_IN,
        THIRD_CV_IN,
        FOURTH_CV_IN,
        OSC_SYNC_IN,
        OSC_FM_AUDIO_IN,
        OSC_PM_AUDIO_IN,
        OSC_PWM_AUDIO_IN,
        OSC_CROSS_MOD_AUDIO_IN,
        AUDIO_OUT,
        SECOND_AUDIO_OUT,
        THIRD_AUDIO_OUT,
        FOURTH_AUDIO_OUT,
    ],
    controls: &[
        VOICE_TRIGGER,
        VOICE_PITCH,
        ControlSpec {
            controller: false,
            parameter: parameters::OSCILLATOR_LEVEL,
            name: "level",
            default: ParameterDefault::LinearGain(crate::quantities::Gain::UNITY),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::OSCILLATOR_LEVEL,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_oscillator,
    timing: undeclared_timing,
    prepared_bytes: size_of::<crate::voice::PreparedOscillator>() as u64,
    state_bytes: size_of::<crate::voice::OscillatorState>() as u64,
};
fn prepare_multimodefilter(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::MultimodeFilter { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    let prepared = crate::voice::PreparedMultimodeFilter::new(settings, ctx.rate)
        .map_err(|field| insert_range(node, field))?;
    Ok(PreparedNode::MultimodeFilter(prepared))
}
static MULTIMODE_FILTER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MultimodeFilter,
    name: "multimode_filter",
    kernel: kernels::MULTIMODE_FILTER,
    ports: &[AUDIO_IN, AMPLIFIER_CONTROL_IN, THIRD_CV_IN, AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::FILTER_CUTOFF,
            name: "cutoff",
            default: ParameterDefault::Hertz(crate::quantities::Hertz::A4),
            law: ModulationLaw::SemitoneAdditive,
            smoothing: Smoothing::None,
            control: kernels::FILTER_CUTOFF,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::FILTER_RESONANCE,
            name: "resonance",
            default: ParameterDefault::NormalizedValue(crate::quantities::NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::FILTER_RESONANCE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        VOICE_KEY,
        VOICE_VELOCITY,
    ],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_multimodefilter,
    timing: undeclared_timing,
    prepared_bytes: size_of::<crate::voice::PreparedMultimodeFilter>() as u64,
    state_bytes: size_of::<crate::voice::MultimodeFilterState>() as u64,
};
fn prepare_envelopefollower(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::EnvelopeFollower { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    if !(0.1..=100.0).contains(&settings.attack.as_f32()) {
        return Err(insert_range(node, "attack"));
    }
    if !(1.0..=1000.0).contains(&settings.release.as_f32()) {
        return Err(insert_range(node, "release"));
    }
    if !(0.0..=1.0).contains(&settings.sensitivity.as_f32()) {
        return Err(insert_range(node, "sensitivity"));
    }
    if !(1.0..=SampleRate::MAX_SUPPORTED.as_f32()).contains(&ctx.rate.as_f32()) {
        return Err(insert_range(node, "sample rate"));
    }
    Ok(PreparedNode::EnvelopeFollower {
        settings,
        rate: ctx.rate,
    })
}
static ENVELOPE_FOLLOWER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::EnvelopeFollower,
    name: "envelope_follower",
    kernel: kernels::ENVELOPE_FOLLOWER,
    ports: &[AUDIO_IN, CONTROL_OUT],
    controls: &[VOICE_TRIGGER],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_envelopefollower,
    timing: undeclared_timing,
    prepared_bytes: size_of::<(crate::voice::EnvelopeFollowerSettings, SampleRate)>() as u64,
    state_bytes: size_of::<crate::voice::EnvelopeFollowerState>() as u64,
};
fn prepare_midside(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::MidSide {
        width,
        mid_gain,
        side_gain,
        rotation,
        mix,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    let angle = rotation.as_f32() * std::f32::consts::PI;
    Ok(PreparedNode::MidSide {
        width: width.as_f32() * 2.0,
        mid_gain,
        side_gain,
        cos: angle.cos(),
        sin: angle.sin(),
        mix,
    })
}
static MID_SIDE: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::MidSide,
    name: "mid_side",
    kernel: kernels::MID_SIDE,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_midside,
    timing: stateless_timing,
    prepared_bytes: size_of::<(
        f32,
        crate::quantities::Gain,
        crate::quantities::Gain,
        f32,
        f32,
        NormalizedValue,
    )>() as u64,
    state_bytes: 0,
};

fn tilt_coefficient(center: CutoffFrequency, rate: SampleRate) -> f32 {
    let omega = (center.as_f32() * std::f32::consts::TAU / rate.as_f32()).min(0.99);
    omega / (1.0 + omega)
}

fn prepare_tilteq(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::TiltEq { tilt, center, mix } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::TiltEq {
        low_gain: 1.0 - tilt.as_f32(),
        high_gain: 1.0 + tilt.as_f32(),
        coefficient: tilt_coefficient(center, ctx.rate),
        mix,
    })
}

fn timing_tilteq(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    let IrNodeKind::TiltEq { center, .. } = kind else {
        return NodeTiming::UNDECLARED;
    };
    NodeTiming {
        latency: FrameCount::ZERO,
        tail: Some(FrameCount::new(one_pole_decay_frames(
            1.0 - f64::from(tilt_coefficient(center, rate)),
        ))),
        history: FrameCount::ZERO,
    }
}

static TILT_EQ: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::TiltEq,
    name: "tilt_eq",
    kernel: kernels::TILT_EQ,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_tilteq,
    timing: timing_tilteq,
    prepared_bytes: size_of::<(f32, f32, f32, NormalizedValue)>() as u64,
    state_bytes: size_of::<[f32; 2]>() as u64,
};

/// V1's output clamp, declared once — `P08-S002`, `SOUND-INV-032`.
///
/// Stereo in and stereo out, no control, nothing prepared and nothing kept. In-place safe.
pub(crate) static HARD_CLAMP: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::HardClamp,
    name: "hard clamp",
    kernel: kernels::HARD_CLAMP,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_hardclamp,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

/// V1's distortion insert in its soft-clip mode, declared once — `P08-S003`,
/// `SOUND-INV-033`.
///
/// Stereo in and stereo out, three quantum-rate levels under the normalized law and none
/// smoothed, because V1 applies a parameter change per block: the **drive**, the **tone** and
/// the **mix**. In-place safe: every output sample is its own input sample through the law
/// and the side's filter state. The byte attributions name the kernel's layouts: the three
/// authored levels and the rate, and the two filter states with the tone and coefficient
/// last read.
pub(crate) static DISTORTION: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Distortion,
    name: "distortion",
    kernel: kernels::DISTORTION,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_DRIVE,
            name: "drive",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_DRIVE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_distortion,
    timing: timing_distortion,
    prepared_bytes: size_of::<(NormalizedValue, NormalizedValue, NormalizedValue, f32)>() as u64,
    state_bytes: size_of::<([f32; 2], f32, f32)>() as u64,
};

/// Fixed V1 HardClipDistortion; shared tone/filter geometry, distinct kernel.
pub(crate) static HARD_CLIP_DISTORTION: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::HardClipDistortion,
    name: "hard_clip_distortion",
    kernel: kernels::HARD_CLIP_DISTORTION,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_DRIVE,
            name: "drive",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_DRIVE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_hardclipdistortion,
    timing: timing_hardclipdistortion,
    prepared_bytes: size_of::<(NormalizedValue, NormalizedValue, NormalizedValue, f32)>() as u64,
    state_bytes: size_of::<([f32; 2], f32, f32)>() as u64,
};

/// Fixed V1 TubeDistortion; shared tone/filter geometry, distinct kernel.
pub(crate) static TUBE_DISTORTION: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::TubeDistortion,
    name: "tube_distortion",
    kernel: kernels::TUBE_DISTORTION,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_DRIVE,
            name: "drive",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_DRIVE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_tubedistortion,
    timing: timing_tubedistortion,
    prepared_bytes: size_of::<(NormalizedValue, NormalizedValue, NormalizedValue, f32)>() as u64,
    state_bytes: size_of::<([f32; 2], f32, f32)>() as u64,
};

/// Fixed V1 FoldbackDistortion; shared tone/filter geometry, distinct kernel.
pub(crate) static FOLDBACK_DISTORTION: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::FoldbackDistortion,
    name: "foldback_distortion",
    kernel: kernels::FOLDBACK_DISTORTION,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_DRIVE,
            name: "drive",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_DRIVE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_foldbackdistortion,
    timing: timing_foldbackdistortion,
    prepared_bytes: size_of::<(NormalizedValue, NormalizedValue, NormalizedValue, f32)>() as u64,
    state_bytes: size_of::<([f32; 2], f32, f32)>() as u64,
};

/// Fixed V1 BitcrushDistortion; shared tone/filter geometry, distinct kernel.
pub(crate) static BITCRUSH_DISTORTION: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::BitcrushDistortion,
    name: "bitcrush_distortion",
    kernel: kernels::BITCRUSH_DISTORTION,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_DRIVE,
            name: "drive",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_DRIVE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_bitcrushdistortion,
    timing: timing_bitcrushdistortion,
    prepared_bytes: size_of::<(
        NormalizedValue,
        NormalizedValue,
        NormalizedValue,
        f32,
        crate::quantities::BitDepth,
        f32,
    )>() as u64,
    state_bytes: size_of::<([f32; 2], f32, f32)>() as u64,
};

/// Fixed V1 VariableDistortion; shared tone/filter geometry, distinct kernel.
pub(crate) static VARIABLE_CLIP_DISTORTION: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VariableDistortion,
    name: "variable_clip_distortion",
    kernel: kernels::VARIABLE_CLIP_DISTORTION,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_DRIVE,
            name: "drive",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_DRIVE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DISTORTION_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DISTORTION_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_variabledistortion,
    timing: timing_variabledistortion,
    prepared_bytes: size_of::<(NormalizedValue, NormalizedValue, NormalizedValue, f32)>() as u64,
    state_bytes: size_of::<([f32; 2], f32, f32)>() as u64,
};

/// V1's delay insert in its mono mode, declared once — `P08-S003`, `SOUND-INV-033`.
///
/// Stereo in and stereo out, five quantum-rate controls and none smoothed: the two **times**
/// in seconds under the physical additive law, and the **feedback**, **mix** and **tone**
/// levels under the normalized law. The first kind that declares a **tail** and a
/// **history**: [`timing_delay`] states both. In-place safe: an output frame is its own input
/// frame and a read from the history, never from another frame of the input. The byte
/// attributions name the kernel's layouts: the five authored values, the rate and the line
/// length; and the write index, the two filter states, and the tone and coefficient last
/// read — the lines themselves are the history, charged by [`history_bytes`].
pub(crate) static DELAY: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Delay,
    name: "delay",
    kernel: kernels::DELAY,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::DELAY_TIME_LEFT,
            name: "time_left",
            default: ParameterDefault::DelayTime(crate::quantities::DelayTime::MIN),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::DELAY_TIME_LEFT,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DELAY_TIME_RIGHT,
            name: "time_right",
            default: ParameterDefault::DelayTime(crate::quantities::DelayTime::MIN),
            law: ModulationLaw::PhysicalLinearAdditive,
            smoothing: Smoothing::None,
            control: kernels::DELAY_TIME_RIGHT,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DELAY_FEEDBACK,
            name: "feedback",
            default: ParameterDefault::DelayFeedback(crate::quantities::DelayFeedback::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DELAY_FEEDBACK,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DELAY_MIX,
            name: "mix",
            default: ParameterDefault::NormalizedValue(NormalizedValue::ZERO),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DELAY_MIX,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::DELAY_TONE,
            name: "tone",
            default: ParameterDefault::NormalizedValue(NormalizedValue::FULL),
            law: ModulationLaw::NormalizedAdditive,
            smoothing: Smoothing::None,
            control: kernels::DELAY_TONE,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_delay,
    timing: timing_delay,
    prepared_bytes: size_of::<(
        crate::inserts::DelayMode,
        Option<crate::quantities::BeatDivision>,
        crate::quantities::DelayTime,
        crate::quantities::DelayTime,
        crate::quantities::DelayFeedback,
        NormalizedValue,
        NormalizedValue,
        f32,
        usize,
    )>() as u64,
    state_bytes: size_of::<(usize, [f32; 2], f32, f32)>() as u64,
};

/// The same latency kernel for a compiler-inserted line at the consuming port's width.
pub(crate) fn latency_descriptor() -> NodeDescriptor<'static> {
    LATENCY.descriptor()
}

/// A declared latency and nothing else, declared once — `P08-S005`, `SOUND-INV-035`.
///
/// Audio in and audio out at the port's layout, no control, the frames prepared as the line's
/// length and the write index kept. The first kind that declares a **latency**:
/// [`timing_latency`] states the authored frames as its latency, its tail and its history,
/// and the compiler's path sum reads them. In-place safe: a frame is read from the line and
/// from its own input before either is written. The byte attributions name the kernel's
/// layouts: the line length, and the write index and valid-frame count.
pub(crate) static LATENCY: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Latency,
    name: "latency",
    kernel: kernels::LATENCY,
    ports: &[AUDIO_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_latency,
    timing: timing_latency,
    prepared_bytes: size_of::<usize>() as u64,
    state_bytes: size_of::<(usize, usize)>() as u64,
};

/// The one-zone sampler, declared once — ADR-0026, `P06-S005`.
///
/// Three sample-positioned note destinations and no `note_control`: the **trigger** takes
/// the note's on and off edges, the **pitch** the frequency the scope's tuning resolves,
/// the **velocity** the note's own. Being a destination on every one of them and the
/// address of none is what lets it sit beside the envelope that plays the voice without
/// becoming a second playable node. Two quantum-rate controls are authored and read per
/// frame: the level, V1's `level`, and the velocity sensitivity. The byte attributions name
/// the kernel's layouts: map slot and common controls, plus a fixed cursor, position,
/// rate, velocity, playback, fade count and trigger state kept between quanta. The map
/// header/zone payload is charged separately before lowering. The fixed player also
/// retains effective pitch so a resolved zone's root can rederive its rate.
pub(crate) static SAMPLER: NodeDeclaration =
    sampler_declaration(NodeKindId::Sampler, "sampler", None);
static NOTE_SAMPLER: NodeDeclaration = sampler_declaration(
    NodeKindId::NoteSampler,
    "note_sampler",
    Some(kernels::SAMPLER_TRIGGER),
);
const fn sampler_declaration(
    id: NodeKindId,
    name: &'static str,
    note_control: Option<ControlIndex>,
) -> NodeDeclaration {
    NodeDeclaration {
        id,
        name,
        kernel: kernels::SAMPLER,
        ports: &[AUDIO_OUT, SECOND_AUDIO_OUT, THIRD_AUDIO_OUT],
        controls: &[
            ControlSpec {
                controller: false,
                parameter: parameters::SAMPLER_TRIGGER,
                name: "trigger",
                default: ParameterDefault::Gate(crate::quantities::ParameterValue::ZERO),
                law: ModulationLaw::ThresholdedBoolean,
                smoothing: Smoothing::None,
                control: kernels::SAMPLER_TRIGGER,
                rate: ControlRate::Sample,
                magnitude: Some(NoteMagnitude::Trigger),
            },
            ControlSpec {
                controller: false,
                parameter: parameters::SAMPLER_PITCH,
                name: "pitch",
                default: ParameterDefault::Hertz(crate::quantities::Hertz::ZERO),
                law: ModulationLaw::SemitoneAdditive,
                smoothing: Smoothing::None,
                control: kernels::SAMPLER_PITCH,
                rate: ControlRate::Sample,
                magnitude: Some(NoteMagnitude::Pitch),
            },
            ControlSpec {
                controller: false,
                parameter: parameters::SAMPLER_VELOCITY,
                name: "velocity",
                default: ParameterDefault::NormalizedValue(
                    crate::quantities::NormalizedValue::FULL,
                ),
                law: ModulationLaw::NormalizedAdditive,
                smoothing: Smoothing::None,
                control: kernels::SAMPLER_VELOCITY,
                rate: ControlRate::Sample,
                magnitude: Some(NoteMagnitude::Velocity),
            },
            ControlSpec {
                controller: false,
                parameter: parameters::SAMPLER_LEVEL,
                name: "level",
                default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
                law: ModulationLaw::DecibelAdditive,
                smoothing: Smoothing::None,
                control: kernels::SAMPLER_LEVEL,
                rate: ControlRate::Quantum,
                magnitude: None,
            },
            ControlSpec {
                controller: false,
                parameter: parameters::SAMPLER_VELOCITY_SENSITIVITY,
                name: "velocity_sensitivity",
                default: ParameterDefault::NormalizedValue(
                    crate::quantities::NormalizedValue::FULL,
                ),
                law: ModulationLaw::NormalizedAdditive,
                smoothing: Smoothing::None,
                control: kernels::SAMPLER_VELOCITY_SENSITIVITY,
                rate: ControlRate::Quantum,
                magnitude: None,
            },
        ],
        in_place_safe: false,
        note_control,
        taps: &[],
        prepare: prepare_sampler,
        timing: undeclared_timing,
        prepared_bytes: size_of::<(
            crate::sample::prepared::SamplerMapSlot,
            crate::quantities::Amplitude,
            NormalizedValue,
            NormalizedValue,
            crate::sample::PlayMode,
            crate::sample::PlayDirection,
            crate::sample::PitchTracking,
            crate::voice::PreparedPitchGlide,
        )>() as u64,
        state_bytes: size_of::<(
            crate::sample::prepared::SamplerCursor,
            crate::quantities::Hertz,
            crate::voice::PitchGlideState,
            f64,
            f64,
            f64,
            f32,
            f32,
            crate::quantities::Velocity,
            kernels::Playback,
            u32,
            bool,
            bool,
        )>() as u64,
    }
}

/// One port, as discovery presents it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PortDescription {
    /// The port's identity on its node.
    pub id: crate::ir::PortId,
    /// Input or output.
    pub direction: PortDirection,
    /// The signal domain it carries.
    pub domain: SignalDomain,
    /// The channel layout it carries.
    pub layout: ChannelLayout,
    /// How many cables it takes (`SOUND-INV-031`).
    pub fan_in: crate::validate::FanIn,
}

/// One addressable parameter, as discovery presents it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParameterDescription<'a> {
    /// Whether this parameter declares a controller replacement layer.
    pub controller: bool,
    /// The identity a caller addresses it by, scoped to its node.
    pub id: ParameterId,
    /// Its name, unique within the kind.
    pub name: &'a str,
    /// Its unit, and so its domain — derived from the default's own type.
    pub unit: ParameterUnit,
    /// The value presented when nothing has been authored, in its own quantity type.
    pub default: ParameterDefault,
    /// How its layers combine, from ADR-0007's closed set.
    pub law: ModulationLaw,
    /// How long it takes to reach a new resolved value, from ADR-0006's shape.
    pub smoothing: Smoothing,
    /// When a change to it takes effect.
    pub rate: ControlRate,
    /// Which note magnitude lands on it, where one does.
    pub magnitude: Option<NoteMagnitude>,
}

/// A parameter's declaration and its separately installed Script initial value.
///
/// Native authored bases remain on their typed IR nodes; they are not inferred
/// from declaration defaults. A Script initial value may override its source
/// declaration default without changing that declaration or its finite range.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct InstalledParameterDescription<'a> {
    pub(crate) declaration: ParameterDescription<'a>,
    pub(crate) script_initial: Option<crate::quantities::ParameterValue>,
}
impl<'a> InstalledParameterDescription<'a> {
    pub const fn declaration(self) -> ParameterDescription<'a> {
        self.declaration
    }
    /// Present for installed Script knobs, including when their source default is used.
    pub const fn script_initial(self) -> Option<crate::quantities::ParameterValue> {
        self.script_initial
    }
}

/// One observation tap, as discovery presents it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TapDescription {
    /// The output port whose signal it names.
    pub port: crate::ir::PortId,
    /// What it carries.
    pub data: TapData,
}

/// One node kind, as discovery presents it.
///
/// `P05-S006`, and the Phase 5 exit gate's second bullet in its V2 form: this and the
/// compiler's crate-private `descriptor` are both derived from the same crate-private
/// `NodeDeclaration`, so what discovery says a kind has is what admission validates
/// against. The output node is not
/// here, because it has no declaration: it is the renderer's boundary, not a kind a graph
/// author picks.
#[derive(Debug, Clone, PartialEq)]
pub struct KindDescription {
    /// The kind's stable identity.
    pub id: NodeKindId,
    /// The kind's display name, unique across kinds and renamable.
    pub name: &'static str,
    /// Its ports.
    pub ports: Vec<PortDescription>,
    /// Its addressable parameters.
    pub parameters: Vec<ParameterDescription<'static>>,
    /// Whether a note can play it.
    pub playable: bool,
    /// Whether it may write its output over its first input.
    pub in_place_safe: bool,
    /// The observation taps it declares — `SOUND-INV-022`'s only source.
    pub taps: Vec<TapDescription>,
}

/// Every declared kind, as discovery presents it — derived from the declarations and
/// stating nothing of its own.
#[must_use]
pub fn catalog() -> Vec<KindDescription> {
    DECLARED
        .iter()
        .map(|declared| KindDescription {
            id: declared.id,
            name: declared.name,
            ports: declared
                .ports
                .iter()
                .map(|port| PortDescription {
                    id: port.id(),
                    direction: port.direction(),
                    domain: port.domain(),
                    layout: port.layout(),
                    fan_in: port.fan_in(),
                })
                .collect(),
            parameters: declared
                .controls
                .iter()
                .map(|control| control.description())
                .collect(),
            playable: declared.note_control.is_some(),
            in_place_safe: declared.in_place_safe,
            taps: declared
                .taps
                .iter()
                .map(|tap| TapDescription {
                    port: tap.port,
                    data: tap.data,
                })
                .collect(),
        })
        .collect()
}

/// The declaration a kind has, where it has moved to one.
///
/// The **only** per-kind `match` that carries a fact about a declared kind — its own
/// `prepare_*` function destructures its variant, and every other arm forwards here. Every
/// registry function asks here first and falls back to its own arms for the kinds that
/// have not moved yet, so migration is one kind at a time and a kind cannot be half
/// declared: its descriptor and both byte attributions come from the same value or none of
/// them do.
pub(crate) fn declaration(kind: IrNodeKind) -> Option<&'static NodeDeclaration> {
    match kind {
        IrNodeKind::Saw { .. } => Some(&SAW),
        IrNodeKind::Envelope { .. } => Some(&ENVELOPE),
        IrNodeKind::AuxEnvelope { .. } => Some(&AUX_ENVELOPE),
        IrNodeKind::Sine { .. } => Some(&SINE),
        IrNodeKind::Silence => Some(&SILENCE),
        IrNodeKind::Constant { .. } => Some(&CONSTANT),
        IrNodeKind::ControlConstant { .. } => Some(&CONTROL_CONSTANT),
        IrNodeKind::TransportClock { .. } => Some(&TRANSPORT_CLOCK),
        IrNodeKind::Impulse { .. } => Some(&IMPULSE),
        IrNodeKind::Amplifier => Some(&AMPLIFIER),
        IrNodeKind::Monitor => Some(&MONITOR),
        IrNodeKind::StereoMonitor => Some(&STEREO_MONITOR),
        IrNodeKind::StereoToMono => Some(&STEREO_TO_MONO),
        IrNodeKind::StereoVelocityScaler { .. } => Some(&STEREO_VELOCITY_SCALER),
        IrNodeKind::VoiceAmplifier { .. } => Some(&VOICE_AMPLIFIER),
        IrNodeKind::VoiceOutput { .. } => Some(&VOICE_OUTPUT),
        IrNodeKind::Gain { .. } => Some(&GAIN),
        IrNodeKind::VelocityScaler { .. } => Some(&VELOCITY_SCALER),
        IrNodeKind::Channel { .. } => Some(&CHANNEL),
        IrNodeKind::Mix => Some(&MIX),
        IrNodeKind::MonoSum => Some(&MONO_SUM),
        IrNodeKind::ControlSum => Some(&CONTROL_SUM),
        IrNodeKind::Balance { .. } => Some(&BALANCE),
        IrNodeKind::Trim { .. } => Some(&TRIM),
        IrNodeKind::MasterGain { .. } => Some(&MASTER_GAIN),
        IrNodeKind::Send { .. } => Some(&SEND),
        IrNodeKind::PostFaderSend { .. } => Some(&POST_FADER_SEND),
        IrNodeKind::SoftClip => Some(&SOFT_CLIP),
        IrNodeKind::Waveshaper { .. } => Some(&WAVESHAPER),
        IrNodeKind::Phaser { .. } => Some(&PHASER),
        IrNodeKind::Univibe { .. } => Some(&UNIVIBE),
        IrNodeKind::Flanger { .. } => Some(&FLANGER),
        IrNodeKind::EnsembleChorus { .. } => Some(&ENSEMBLE_CHORUS),
        IrNodeKind::TransientShaper { .. } => Some(&TRANSIENT_SHAPER),
        IrNodeKind::CrossoverSplitter { .. } => Some(&CROSSOVER_SPLITTER),
        IrNodeKind::FrequencyShifter { .. } => Some(&FREQUENCY_SHIFTER),
        IrNodeKind::ModalResonator { .. } => Some(&MODAL_RESONATOR),
        IrNodeKind::BbdDelay { .. } => Some(&BBD_DELAY),
        IrNodeKind::Reverb { .. } => Some(&REVERB),
        IrNodeKind::Chorus { .. } => Some(&CHORUS),
        IrNodeKind::Eq { .. } => Some(&EQ),
        IrNodeKind::Limiter { .. } => Some(&LIMITER),
        IrNodeKind::ReverseGateReverb { .. } => Some(&REVERSE_GATE_REVERB),
        IrNodeKind::GranularFx { .. } => Some(&GRANULAR_FX),
        IrNodeKind::ShimmerReverb { .. } => Some(&SHIMMER_REVERB),
        IrNodeKind::Convolver { .. } => Some(&CONVOLVER),
        IrNodeKind::PhaseVocoder { .. } => Some(&PHASE_VOCODER),
        IrNodeKind::SpectralBlur { .. } => Some(&SPECTRAL_BLUR),
        IrNodeKind::Vocoder { .. } => Some(&VOCODER),
        IrNodeKind::BodyResonance { .. } => Some(&BODY_RESONANCE),
        IrNodeKind::VectorMixer { .. } => Some(&VECTOR_MIXER),
        IrNodeKind::LadderFilter { .. } => Some(&LADDER_FILTER),
        IrNodeKind::FormantFilter { .. } => Some(&FORMANT_FILTER),
        IrNodeKind::DriftGenerator { .. } => Some(&DRIFT_GENERATOR),
        IrNodeKind::SubOscillator { .. } => Some(&SUB_OSCILLATOR),
        IrNodeKind::AdditiveOsc { .. } => Some(&ADDITIVE_OSC),
        IrNodeKind::AmFormant { .. } => Some(&AM_FORMANT),
        IrNodeKind::RingMod { .. } => Some(&RING_MOD),
        IrNodeKind::Noise { .. } => Some(&NOISE),
        IrNodeKind::Mixer { .. } => Some(&MIXER),
        IrNodeKind::ControlMixer { .. } => Some(&CONTROL_MIXER),
        IrNodeKind::Wavetable { .. } => Some(&WAVETABLE),
        IrNodeKind::Mseg { .. } => Some(&MSEG),
        IrNodeKind::AudioInput { .. } => Some(&AUDIO_INPUT),
        IrNodeKind::MechanicalNoise { .. } => Some(&MECHANICAL_NOISE),
        IrNodeKind::KineticModulator { .. } => Some(&KINETIC_MODULATOR),
        IrNodeKind::Fooglers { .. } => Some(&FOOGLERS),
        IrNodeKind::PadSynth { .. } => Some(&PAD_SYNTH),
        IrNodeKind::ChaoticOsc { .. } => Some(&CHAOTIC_OSC),
        IrNodeKind::MathOscillator { .. } => Some(&MATH_OSCILLATOR),
        IrNodeKind::BeatDetector { .. } => Some(&BEAT_DETECTOR),
        IrNodeKind::PitchTracker { .. } => Some(&PITCH_TRACKER),
        IrNodeKind::KeyboardPanner { .. } => Some(&KEYBOARD_PANNER),
        IrNodeKind::FractalOsc { .. } => Some(&FRACTAL_OSC),
        IrNodeKind::Euclidean { .. } => Some(&EUCLIDEAN),
        IrNodeKind::RandomGates { .. } => Some(&RANDOM_GATES),
        IrNodeKind::TuringMachine { .. } => Some(&TURING_MACHINE),
        IrNodeKind::GranularOsc { .. } => Some(&GRANULAR_OSC),
        IrNodeKind::VocalTract { .. } => Some(&VOCAL_TRACT),
        IrNodeKind::SpatialPanner { .. } => Some(&SPATIAL_PANNER),
        IrNodeKind::Fof { .. } => Some(&FOF),
        IrNodeKind::VoiceSynth { .. } => Some(&VOICE_SYNTH),
        IrNodeKind::SidOscillator { .. } => Some(&SID_OSCILLATOR),
        IrNodeKind::Oscillator { .. } => Some(&OSCILLATOR),
        IrNodeKind::MultimodeFilter { .. } => Some(&MULTIMODE_FILTER),
        IrNodeKind::LaSynth { .. } => Some(&LA_SYNTH),
        IrNodeKind::EnvelopeFollower { .. } => Some(&ENVELOPE_FOLLOWER),
        IrNodeKind::MidSide { .. } => Some(&MID_SIDE),
        IrNodeKind::TiltEq { .. } => Some(&TILT_EQ),
        IrNodeKind::HardClamp => Some(&HARD_CLAMP),
        IrNodeKind::Distortion { .. } => Some(&DISTORTION),
        IrNodeKind::HardClipDistortion { .. } => Some(&HARD_CLIP_DISTORTION),
        IrNodeKind::TubeDistortion { .. } => Some(&TUBE_DISTORTION),
        IrNodeKind::FoldbackDistortion { .. } => Some(&FOLDBACK_DISTORTION),
        IrNodeKind::BitcrushDistortion { .. } => Some(&BITCRUSH_DISTORTION),
        IrNodeKind::VariableDistortion { .. } => Some(&VARIABLE_CLIP_DISTORTION),

        IrNodeKind::Delay { .. } => Some(&DELAY),
        IrNodeKind::Latency { .. } => Some(&LATENCY),
        IrNodeKind::Compressor { .. } => Some(&COMPRESSOR),
        IrNodeKind::FeedbackDelay => Some(&FEEDBACK_DELAY),
        IrNodeKind::Sampler { .. } => Some(&SAMPLER),
        IrNodeKind::NoteSampler { .. } => Some(&NOTE_SAMPLER),
        IrNodeKind::Filter { .. } => Some(&FILTER),
        IrNodeKind::Controller { kind } => Some(match kind {
            crate::controller::ControllerKind::ModWheel => &MOD_WHEEL,
            crate::controller::ControllerKind::Aftertouch => &AFTERTOUCH,
            crate::controller::ControllerKind::PitchBend => &PITCH_BEND,
            crate::controller::ControllerKind::MidiCc(_) => &MIDI_CC,
        }),
        IrNodeKind::NoteSource { kind } => Some(match kind {
            crate::controller::NoteSource::Velocity => &NOTE_VELOCITY,
            crate::controller::NoteSource::NoteNumber => &NOTE_NUMBER,
            crate::controller::NoteSource::Pressure => &POLY_PRESSURE,
            crate::controller::NoteSource::ReleaseVelocity => &RELEASE_VELOCITY,
        }),
        IrNodeKind::Lfo { .. } => Some(&LFO),
        IrNodeKind::Script { .. } => Some(&SCRIPT),
        IrNodeKind::AudioScript { .. } => Some(&AUDIO_SCRIPT),
        IrNodeKind::NoteScript { .. } => Some(&NOTE_SCRIPT),
        // The output node has no kernel and no declaration: writing the stream's channels
        // is the renderer's boundary rather than a node's work.
        IrNodeKind::Output => None,
    }
}

/// One mono audio input on the given port.
const fn audio_in(port: crate::ir::PortId) -> PortSpec {
    PortSpec::new(
        port,
        PortDirection::Input,
        SignalDomain::Audio,
        ChannelLayout::Mono,
    )
}

/// What `kind` declares, for a plan rendering into `stream`.
///
/// The output node is the one kind with no kernel: it does not produce a signal, and
/// what it does — writing the stream's channels — is the renderer's boundary rather than
/// a node's work. It is the only kind whose ports depend on the stream, because it is
/// the one place a plan meets the layout the host asked for.
pub(crate) fn descriptor(kind: IrNodeKind) -> Option<NodeDescriptor<'static>> {
    let declared = declaration(kind);
    // Every kind but the output node is declared, so every arm below defers to its
    // declaration and states nothing; `tests/node_representation.rs` holds each to that
    // form. The match stays exhaustive rather than collapsing to `declared.map(..)` so that
    // a kind added to the IR is a compile error here until `declaration` knows it.
    match kind {
        IrNodeKind::Output => None,
        IrNodeKind::Silence => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Constant { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ControlConstant { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::TransportClock { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Impulse { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Sine { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Saw { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Envelope { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::AuxEnvelope { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Amplifier => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VoiceAmplifier { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Monitor => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::StereoMonitor => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::StereoToMono => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Filter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Gain { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VelocityScaler { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::StereoVelocityScaler { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Channel { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Mix => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::MonoSum => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ControlSum => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Balance { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Trim { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::MasterGain { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Send { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::PostFaderSend { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::SoftClip => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Waveshaper { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Phaser { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Univibe { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Flanger { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::EnsembleChorus { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::TransientShaper { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::CrossoverSplitter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::FrequencyShifter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ModalResonator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::BbdDelay { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Reverb { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Chorus { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Eq { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Limiter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ReverseGateReverb { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::GranularFx { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ShimmerReverb { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Convolver { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::PhaseVocoder { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::SpectralBlur { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Vocoder { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::BodyResonance { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VectorMixer { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::LadderFilter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::FormantFilter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::DriftGenerator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::SubOscillator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::AdditiveOsc { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::AmFormant { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::RingMod { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Noise { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Mixer { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ControlMixer { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Wavetable { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Mseg { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::AudioInput { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::MechanicalNoise { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::KineticModulator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Fooglers { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::PadSynth { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::ChaoticOsc { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::MathOscillator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::BeatDetector { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::PitchTracker { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::KeyboardPanner { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::FractalOsc { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Euclidean { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::RandomGates { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::TuringMachine { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::GranularOsc { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VocalTract { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::SpatialPanner { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Fof { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VoiceSynth { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::SidOscillator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Oscillator { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::MultimodeFilter { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::LaSynth { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::EnvelopeFollower { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::MidSide { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::TiltEq { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::HardClamp => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Distortion { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::HardClipDistortion { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::TubeDistortion { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::FoldbackDistortion { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::BitcrushDistortion { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VariableDistortion { .. } => declared.map(NodeDeclaration::descriptor),

        IrNodeKind::Delay { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Latency { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Compressor { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::VoiceOutput { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::FeedbackDelay => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Sampler { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::NoteSampler { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Controller { .. } | IrNodeKind::NoteSource { .. } => {
            declared.map(NodeDeclaration::descriptor)
        }
        IrNodeKind::Lfo { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::Script { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::AudioScript { .. } => declared.map(NodeDeclaration::descriptor),
        IrNodeKind::NoteScript { .. } => declared.map(NodeDeclaration::descriptor),
    }
}

/// The ports `kind` declares. The output node's depend on the stream; nothing else's do.
///
/// Public because it is the plan's *interface*: a caller building a graph, and the test
/// that checks every declared port is reachable, both need to read it. Everything else in
/// the registry is admission's.
#[must_use]
pub fn ports(kind: IrNodeKind, stream: ChannelLayout) -> Vec<PortSpec> {
    port_specs(kind, stream).into_iter().collect()
}

pub(crate) fn port_specs(
    kind: IrNodeKind,
    stream: ChannelLayout,
) -> DescriptorValues<'static, PortSpec> {
    match descriptor(kind) {
        Some(descriptor) => descriptor.ports,
        None => DescriptorValues::one(PortSpec::new(
            crate::ir::PortId::FIRST,
            PortDirection::Input,
            SignalDomain::Audio,
            stream,
        )),
    }
}

/// The compiler's own copy operation, which no authored node declares.
///
/// ADR-0002 clause 7 makes a mono-to-stereo widening a scheduled operation with an
/// identity; this is the descriptor the compiler schedules it under.
pub(crate) fn copy_descriptor() -> NodeDescriptor<'static> {
    const PORTS: &[PortSpec] = &[audio_in(crate::ir::PortId::FIRST), audio_out()];
    NodeDescriptor {
        kernel: kernels::COPY,
        ports: DescriptorValues::borrowed(PORTS),
        controls: DescriptorValues::borrowed(&[]),
        // A copy exists to produce a second buffer. Writing it over its own input would
        // leave one buffer where the plan needs two.
        in_place_safe: false,
        note_control: None,
    }
}

/// Sample-rate conversion writes a shorter, separately allocated output.
pub(crate) fn decimator_descriptor() -> NodeDescriptor<'static> {
    NodeDescriptor {
        kernel: kernels::DECIMATOR,
        ..copy_descriptor()
    }
}

/// The descriptor of the compiler-inserted voice sum's accumulate step (`P06-S001`).
///
/// Two audio inputs — the instance's output and the sum itself, which is also the step's
/// output — and no controls. Not in-place safe with respect to its first input: the sum must
/// never take over an instance's buffer, and its second input is the sum by construction.
pub(crate) fn accumulate_descriptor() -> NodeDescriptor<'static> {
    const PORTS: &[PortSpec] = &[
        audio_in(crate::ir::PortId::FIRST),
        audio_in(crate::ir::PortId::new(1)),
        audio_out(),
    ];
    NodeDescriptor {
        kernel: kernels::ACCUMULATE,
        ports: DescriptorValues::borrowed(PORTS),
        controls: DescriptorValues::borrowed(&[]),
        in_place_safe: false,
        note_control: None,
    }
}

pub(crate) fn control_slot_bytes<'a>(controls: impl IntoIterator<Item = ControlSpec<'a>>) -> u64 {
    let writable = controls
        .into_iter()
        .filter(|control| control.law.admits_writes());
    writable.fold(0_u64, |total, control| {
        let buffer = match control.rate {
            ControlRate::Quantum => crate::render::slot::RAMP_BUFFER_BYTES,
            ControlRate::Sample => 0,
        };
        // The slot, its buffer offset, its buffer, and the one-byte mark that says
        // whether a modulation edge lands on it (`SOUND-INV-027`), which decides
        // where in the quantum the slot advances.
        total
            .saturating_add(size_of::<crate::render::slot::SlotState>() as u64)
            .saturating_add(size_of::<usize>() as u64)
            .saturating_add(size_of::<bool>() as u64)
            .saturating_add(buffer)
    })
}

/// Build the prepared data for one node, against the stream it will render into.
///
/// Everything derived from the stream is derived **here**, once — a sine's per-frame
/// phase step rather than a divide per quantum.
pub(crate) fn prepare(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    match declaration(kind) {
        Some(declared) => (declared.prepare)(node, kind, ctx),
        // The output node has no kernel and no prepared data of its own; it is given a
        // record so that the prepared and state tables stay indexed by the same slot.
        None => Ok(PreparedNode::Silence),
    }
}

/// How many frames a duration lasts at a rate, or `None` where that is not a frame count.
///
/// `Seconds` admits any finite non-negative value, and the largest of them is more frames
/// than a counter can hold — `f32::MAX` seconds is longer than the universe has run. The
/// conversion is where that stops being a quantity and becomes a number this node cannot
/// use, so it is where the plan is refused rather than silently given a segment that
/// never advances. `u32::MAX` frames is a little over a day at 48 kHz.
fn frames_in_scaled(
    duration: Seconds,
    time_scale: crate::voice::EnvelopeTimeScale,
    rate: SampleRate,
) -> Option<SegmentFrames> {
    // Rounded, not truncated. A decimal duration is not exactly representable, so ten
    // milliseconds at 48 kHz is 479.999989 frames — and truncating it would make every
    // ordinary duration one frame short of what was written. At `time_scale == 1.0`,
    // `f64::from(duration) * 1.0 * f64::from(rate)` is bit-for-bit identical to unscaled.
    let frames =
        (f64::from(duration.as_f32()) * f64::from(time_scale.as_f32()) * f64::from(rate.as_f32()))
            .round();
    if frames.is_finite() && frames >= 0.0 && frames <= f64::from(u32::MAX) {
        Some(SegmentFrames::new(frames as u32))
    } else {
        None
    }
}

/// The coefficients of a two-pole low-pass, or why this stream cannot have one.
///
/// The topology-preserving state-variable form: `g = tan(pi f / fs)` and a damping of
/// `1/Q`, from which the three integrator coefficients follow. Evaluated once, in `f64`,
/// off the audio thread.
///
/// A corner frequency at or above the stream's Nyquist frequency is **refused rather
/// than clamped**: clamping would render a filter the caller did not ask for, and a plan
/// whose corner frequency is above the rate it is being admitted against is a mistake
/// worth a diagnostic.
fn low_pass(
    node: NodeId,
    cutoff: CutoffFrequency,
    resonance: Resonance,
    rate: SampleRate,
) -> Result<PreparedNode, CompileError> {
    let nyquist = rate.nyquist();
    if cutoff.as_f32() >= nyquist.as_f32() {
        return Err(CompileError::NodeNotPreparable {
            node,
            fault: PreparationFault::CutoffAboveNyquist { cutoff, nyquist },
        });
    }

    let integrator = kernels::low_pass_coefficients(
        f64::from(cutoff.as_f32()),
        f64::from(resonance.as_f32()),
        f64::from(rate.as_f32()),
    );

    // The **derived** values are what the kernel reads, so they are what is checked, and
    // the check is what the form makes possible: this filter's gain at DC is one by
    // construction, so the only way it can be wrong is for a coefficient to leave the
    // representable range. A quality factor small enough to be subnormal drives the
    // damping past `1e45` and takes the coefficients down with it, producing a plan that
    // admits, renders, and is silent forever with nothing saying so.
    //
    // **Subnormal counts as unusable**, not merely zero. A subnormal coefficient has
    // lost most of its significand, so it is already the wrong filter — and it would go
    // on to be multiplied on the audio thread, where subnormal arithmetic is a stall on
    // several of the processors this runs on. Exact zero stays legal for the last
    // coefficient, which is `g²` scaled and is genuinely zero for a corner frequency
    // near the bottom of the range.
    if !kernels::coefficients_representable(integrator) {
        return Err(CompileError::NodeNotPreparable {
            node,
            fault: PreparationFault::CoefficientsUnusable { cutoff, resonance },
        });
    }

    // Representable is not the same as stable, and the difference is a filter that grows
    // without bound. The check is over the **rounded** coefficients — the ones the kernel
    // will actually multiply — because rounding is what moves a pole: this recurrence's
    // state matrix is `[[2a1-1, -2a2], [2a2, 1-2a3]]`, and Jury's criterion for a
    // second-order system puts both of its eigenvalues inside the unit circle exactly
    // when the determinant is below one and the trace is inside `1 + determinant`. A
    // quality factor in the tens of millions rounds `a1` up far enough to fail it, after
    // which an impulse response climbs for as long as the stream runs.
    if !kernels::coefficients_stable(integrator) {
        return Err(CompileError::NodeNotPreparable {
            node,
            fault: PreparationFault::CoefficientsUnstable { cutoff, resonance },
        });
    }

    Ok(PreparedNode::Filter {
        integrator,
        cutoff,
        resonance,
        rate: f64::from(rate.as_f32()),
    })
}

/// The prepared data the compiler's copy operation carries.
pub(crate) const fn prepare_copy() -> PreparedNode {
    PreparedNode::Copy
}

/// The bytes one node's prepared data occupies.
///
/// **Measured from the representation, not declared per kind.** ADR-0004's registry gives
/// every node one [`PreparedNode`] record whatever its kind, so this is what a plan
/// actually allocates — which is what `HOST-INV-014` asks the report to state. The kind
/// with the widest payload therefore sets the cost of every node, and
/// [`prepared_payload_bytes`] is how the report says which kind that was.
#[must_use]
pub const fn prepared_bytes_per_node() -> u64 {
    size_of::<PreparedNode>() as u64
}

/// The bytes one node's mutable state occupies.
#[must_use]
pub const fn state_bytes_per_node() -> u64 {
    size_of::<kernels::NodeState>() as u64
}

/// The prepared payload one kind carries, before the representation rounds it up.
///
/// Not what a node costs — [`prepared_bytes_per_node`] is that. This is what the report
/// attributes *with*: every node costs the same, so the object responsible for that cost
/// is the one whose payload is widest, and a reader who wants the row smaller needs to
/// know which kind that is.
///
/// Each figure is `size_of` a tuple of the variant's own field types rather than a sum of
/// their sizes. The difference is alignment: a payload of one `f64` and two `f32`s is
/// wider than one of four `f32`s even though the sums are equal, and it is the wider one
/// that sets the record. Summing by hand named the wrong node for exactly that reason.
#[must_use]
pub fn prepared_payload_bytes(kind: IrNodeKind) -> u64 {
    let declared = declaration(kind);
    (match kind {
        // Declared: the arm defers and states nothing.
        IrNodeKind::Saw { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Silence => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Constant { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ControlConstant { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::TransportClock { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Impulse { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Sine { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Amplifier => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VoiceAmplifier { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Monitor => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::StereoMonitor => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::StereoToMono => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Gain { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VelocityScaler { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::StereoVelocityScaler { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Channel { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Mix => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::MonoSum => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ControlSum => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Balance { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Trim { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::MasterGain { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Send { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::PostFaderSend { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::SoftClip => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Waveshaper { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Phaser { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Univibe { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Flanger { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::EnsembleChorus { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::TransientShaper { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::CrossoverSplitter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::FrequencyShifter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ModalResonator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::BbdDelay { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Reverb { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Chorus { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Eq { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Limiter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ReverseGateReverb { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::GranularFx { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ShimmerReverb { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Convolver { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::PhaseVocoder { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::SpectralBlur { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Vocoder { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::BodyResonance { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VectorMixer { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::LadderFilter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::FormantFilter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::DriftGenerator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::SubOscillator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::AdditiveOsc { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::AmFormant { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::RingMod { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Noise { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Mixer { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ControlMixer { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Wavetable { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Mseg { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::AudioInput { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::MechanicalNoise { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::KineticModulator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Fooglers { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::PadSynth { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::ChaoticOsc { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::MathOscillator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::BeatDetector { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::PitchTracker { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::KeyboardPanner { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::FractalOsc { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Euclidean { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::RandomGates { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::TuringMachine { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::GranularOsc { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VocalTract { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::SpatialPanner { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Fof { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VoiceSynth { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::SidOscillator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Oscillator { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::MultimodeFilter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::LaSynth { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::EnvelopeFollower { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::MidSide { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::TiltEq { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::HardClamp => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Distortion { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::HardClipDistortion { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::TubeDistortion { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::FoldbackDistortion { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::BitcrushDistortion { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VariableDistortion { .. } => return declared.map_or(0, |d| d.prepared_bytes),

        IrNodeKind::Delay { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Latency { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Compressor { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::VoiceOutput { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::FeedbackDelay => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Sampler { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::NoteSampler { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Filter { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        // The output node has no kernel, so it carries no prepared data of its own.
        IrNodeKind::Output => 0,
        IrNodeKind::Envelope { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::AuxEnvelope { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Controller { .. } | IrNodeKind::NoteSource { .. } => {
            return declared.map_or(0, |d| d.prepared_bytes);
        }
        IrNodeKind::Lfo { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::Script { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::AudioScript { .. } => return declared.map_or(0, |d| d.prepared_bytes),
        IrNodeKind::NoteScript { .. } => return declared.map_or(0, |d| d.prepared_bytes),
    }) as u64
}

/// The bytes the renderer holds for one kind's parameter slots — `SOUND-INV-023`'s
/// composition state, one per control that admits a write, with `SOUND-INV-024`'s
/// per-frame buffer and its offset.
///
/// Beside the state payload rather than inside it, because a slot is not part of the node's
/// state record: the record bound `a_declared_payload_never_exceeds_the_record_that_holds_it`
/// holds is over the state alone. `HOST` admits parameter slots through
/// `mutable_state_bytes` rather than as a count of their own, so
/// [`crate::ir::GraphIr::mutable_bytes`] sums this with the state payload per node.
#[must_use]
pub fn slot_payload_bytes(kind: IrNodeKind) -> u64 {
    declaration(kind).map_or(0, NodeDeclaration::slot_bytes)
}

/// The latency, tail and history `kind` declares at `rate` (`SOUND-INV-033`); none for the
/// output node, which has no declaration.
pub fn timing_of(kind: IrNodeKind, rate: SampleRate) -> NodeTiming {
    declaration(kind).map_or(NodeTiming::STATELESS, |declared| {
        (declared.timing)(kind, rate)
    })
}

/// The bytes the renderer keeps for `kind`'s declared history at `rate`: its history frames at
/// its output port's width. One count for the report row and the allocation.
#[must_use]
pub fn history_bytes(kind: IrNodeKind, rate: SampleRate) -> u64 {
    let channels = declaration(kind).map_or(0, |declared| {
        declared
            .ports
            .iter()
            .find(|port| port.direction() == PortDirection::Output)
            .map_or(0, |port| port.layout().channels() as u64)
    });
    timing_of(kind, rate)
        .history
        .as_u64()
        .saturating_mul(channels)
        .saturating_mul(size_of::<f32>() as u64)
}

/// The bytes the renderer keeps per scheduled record beside its state: the entry of the
/// per-node run table that hands a kernel its quantum-rate buffers (`SOUND-INV-024`).
/// One `usize` per record plus a terminator, which [`crate::ir::GraphIr::mutable_bytes`]
/// charges with the records.
#[must_use]
pub const fn ramp_table_bytes_per_record() -> u64 {
    size_of::<usize>() as u64
}

/// The history owner cell for one scheduled state record (`SOUND-INV-033`).
/// Its payload is charged separately; this table has no terminator.
#[must_use]
pub const fn history_table_bytes_per_record() -> u64 {
    size_of::<Box<[f32]>>() as u64
}

/// The mutable payload one kind carries, for the same attribution and by the same rule.
#[must_use]
pub fn state_payload_bytes(kind: IrNodeKind) -> u64 {
    let declared = declaration(kind);
    (match kind {
        // Declared: the arm defers and states nothing.
        IrNodeKind::Saw { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Sine { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Silence => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Constant { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ControlConstant { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::TransportClock { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Impulse { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Filter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Amplifier => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VoiceAmplifier { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Monitor => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::StereoMonitor => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::StereoToMono => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Gain { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VelocityScaler { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::StereoVelocityScaler { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Channel { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Mix => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::MonoSum => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ControlSum => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Balance { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Trim { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::MasterGain { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Send { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::PostFaderSend { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::SoftClip => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Waveshaper { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Phaser { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Univibe { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Flanger { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::EnsembleChorus { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::TransientShaper { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::CrossoverSplitter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::FrequencyShifter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ModalResonator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::BbdDelay { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Reverb { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Chorus { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Eq { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Limiter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ReverseGateReverb { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::GranularFx { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ShimmerReverb { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Convolver { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::PhaseVocoder { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::SpectralBlur { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Vocoder { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::BodyResonance { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VectorMixer { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::LadderFilter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::FormantFilter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::DriftGenerator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::SubOscillator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::AdditiveOsc { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::AmFormant { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::RingMod { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Noise { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Mixer { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ControlMixer { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Wavetable { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Mseg { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::AudioInput { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::MechanicalNoise { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::KineticModulator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Fooglers { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::PadSynth { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::ChaoticOsc { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::MathOscillator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::BeatDetector { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::PitchTracker { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::KeyboardPanner { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::FractalOsc { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Euclidean { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::RandomGates { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::TuringMachine { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::GranularOsc { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VocalTract { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::SpatialPanner { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Fof { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VoiceSynth { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::SidOscillator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Oscillator { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::MultimodeFilter { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::LaSynth { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::EnvelopeFollower { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::MidSide { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::TiltEq { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::HardClamp => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Distortion { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::HardClipDistortion { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::TubeDistortion { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::FoldbackDistortion { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::BitcrushDistortion { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VariableDistortion { .. } => return declared.map_or(0, |d| d.state_bytes),

        IrNodeKind::Delay { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Latency { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Compressor { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::VoiceOutput { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::FeedbackDelay => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Sampler { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::NoteSampler { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Envelope { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::AuxEnvelope { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Controller { .. } | IrNodeKind::NoteSource { .. } => {
            return declared.map_or(0, |d| d.state_bytes);
        }
        IrNodeKind::Lfo { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Script { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::AudioScript { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::NoteScript { .. } => return declared.map_or(0, |d| d.state_bytes),
        IrNodeKind::Output => 0,
    }) as u64
}

/// Stereo compressor. The second audio input is a detector, never audible by itself.
static COMPRESSOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::Compressor,
    name: "compressor",
    kernel: kernels::COMPRESSOR,
    ports: &[
        PortSpec::new(
            crate::ir::PortId::FIRST,
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Stereo,
        ),
        PortSpec::new(
            crate::ir::PortId::new(1),
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Stereo,
        ),
        PortSpec::new(
            crate::ir::PortId::FIRST,
            PortDirection::Output,
            SignalDomain::Audio,
            ChannelLayout::Stereo,
        ),
    ],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_compressor,
    timing: stateless_timing,
    prepared_bytes: size_of::<(crate::dynamics::CompressorSettings, [f32; 3])>() as u64,
    state_bytes: size_of::<[f32; 3]>() as u64,
};

fn prepare_compressor(
    node: NodeId,
    kind: IrNodeKind,
    ctx: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::Compressor { settings } = kind else {
        return Err(declared_for_another_kind(node));
    };
    let rate = ctx.rate.as_f32();
    let attack = (-1.0 / (settings.attack.to_seconds().as_f32() * rate).max(1.0)).exp();
    let release = (-1.0 / (settings.release.to_seconds().as_f32() * rate).max(1.0)).exp();
    let high_pass = match settings.detector {
        crate::dynamics::CompressorDetector::External { cutoff } if cutoff.as_f32() > 20.0 => {
            let rc = 1.0 / (2.0 * std::f32::consts::PI * cutoff.as_f32());
            rc / (rc + 1.0 / rate)
        }
        _ => 0.0,
    };
    Ok(PreparedNode::Compressor {
        settings,
        attack,
        release,
        high_pass,
    })
}

/// An explicit state boundary. Input is captured by a deferred plan operation.
static FEEDBACK_DELAY: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::FeedbackDelay,
    name: "feedback_delay",
    kernel: kernels::FEEDBACK_READ,
    ports: &[
        PortSpec::new(
            crate::ir::PortId::FIRST,
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Stereo,
        ),
        PortSpec::new(
            crate::ir::PortId::FIRST,
            PortDirection::Output,
            SignalDomain::Audio,
            ChannelLayout::Stereo,
        ),
    ],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_feedback,
    timing: feedback_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};
fn prepare_feedback(
    _: NodeId,
    _: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    Ok(PreparedNode::FeedbackDelay)
}
fn feedback_timing(_: IrNodeKind, _: SampleRate) -> NodeTiming {
    NodeTiming {
        latency: FrameCount::QUANTUM,
        tail: None,
        history: FrameCount::QUANTUM,
    }
}

/// Stereo observation uses the same copy kernel and host subscription as the mono tap.
pub(crate) static STEREO_MONITOR: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::StereoMonitor,
    name: "stereo_monitor",
    kernel: kernels::MONITOR,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: MONITOR.taps,
    prepare: prepare_stereomonitor,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

/// An explicit layout-changing operation; differing layouts forbid in-place reuse.
pub(crate) static STEREO_TO_MONO: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::StereoToMono,
    name: "stereo_to_mono",
    kernel: kernels::STEREO_TO_MONO,
    ports: &[STEREO_AUDIO_IN, AUDIO_OUT],
    controls: &[],
    in_place_safe: false,
    note_control: None,
    taps: &[],
    prepare: prepare_stereotomono,
    timing: stateless_timing,
    prepared_bytes: 0,
    state_bytes: 0,
};

fn prepare_stereotomono(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    if !matches!(kind, IrNodeKind::StereoToMono) {
        return Err(declared_for_another_kind(node));
    }
    Ok(PreparedNode::Copy)
}

/// The velocity destination after a stereo terminating node.
pub(crate) static STEREO_VELOCITY_SCALER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::StereoVelocityScaler,
    name: "stereo_velocity_scaler",
    kernel: kernels::VELOCITY_SCALER,
    ports: &[STEREO_AUDIO_IN, STEREO_AUDIO_OUT],
    controls: VELOCITY_SCALER.controls,
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_stereovelocityscaler,
    timing: stateless_timing,
    prepared_bytes: VELOCITY_SCALER.prepared_bytes,
    state_bytes: VELOCITY_SCALER.state_bytes,
};

fn prepare_stereomonitor(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::StereoMonitor = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::Copy)
}

fn prepare_stereovelocityscaler(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::StereoVelocityScaler { sensitivity } = kind else {
        return Err(declared_for_another_kind(node));
    };
    Ok(PreparedNode::VelocityScaler { sensitivity })
}

/// Native voice amplifier with quantum-smoothed level (`P05-R001`), pan,
/// mono (`in`) or direct stereo (`AMPLIFIER_IN_L`/`AMPLIFIER_IN_R`) audio inputs
/// (dedicated stereo inputs take precedence over mono `in` at the kernel boundary;
/// `synth_native_render` rejects mixed mono+stereo inputs), and unipolar or bipolar CV.
pub(crate) static VOICE_AMPLIFIER: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VoiceAmplifier,
    name: "voice_amplifier",
    kernel: kernels::VOICE_AMPLIFIER,
    ports: &[
        AUDIO_IN,
        PortSpec::new(
            AMPLIFIER_CONTROL,
            PortDirection::Input,
            SignalDomain::Control,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            AMPLIFIER_IN_L,
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            AMPLIFIER_IN_R,
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        AUDIO_OUT,
        PortSpec::new(
            crate::ir::PortId::new(1),
            PortDirection::Output,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            crate::ir::PortId::new(2),
            PortDirection::Output,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
    ],
    controls: &[
        ControlSpec {
            controller: false,
            parameter: parameters::VOICE_AMPLIFIER_LEVEL,
            name: "level",
            default: ParameterDefault::LinearAmplitude(crate::quantities::Amplitude::UNITY),
            law: ModulationLaw::DecibelAdditive,
            smoothing: Smoothing::Quantum,
            control: kernels::VOICE_AMPLIFIER_LEVEL,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
        ControlSpec {
            controller: false,
            parameter: parameters::VOICE_AMPLIFIER_PAN,
            name: "pan",
            default: ParameterDefault::BipolarValue(crate::controller::BipolarValue::ZERO),
            law: ModulationLaw::BipolarAdditive,
            smoothing: Smoothing::None,
            control: kernels::VOICE_AMPLIFIER_PAN,
            rate: ControlRate::Quantum,
            magnitude: None,
        },
    ],
    in_place_safe: true,
    note_control: None,
    taps: &[],
    prepare: prepare_voiceamplifier,
    timing: stateless_timing,
    prepared_bytes: size_of::<(
        crate::quantities::Amplitude,
        crate::controller::BipolarValue,
        [f32; 2],
        bool,
    )>() as u64,
    state_bytes: 0,
};

fn prepare_voiceamplifier(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VoiceAmplifier {
        level,
        pan,
        cv_bipolar,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    let (left, right) = crate::dsp_math::pan_gains(pan.as_f32());
    Ok(PreparedNode::VoiceAmplifier {
        level,
        pan,
        left,
        right,
        cv_bipolar,
    })
}

/// Terminating stereo voice output with master gain, pan, limiting, and optional
/// per-voice 24-bit first-order error-feedback noise-shaped quantization (`H(z) = 1 - z^-1`,
/// deterministic without additive RNG noise). Declares zero latency, history slab, and tail
/// (`stateless_timing`) while holding 8 bytes of per-channel `VoiceOutputState`.
pub(crate) static VOICE_OUTPUT: NodeDeclaration = NodeDeclaration {
    id: NodeKindId::VoiceOutput,
    name: "voice_output",
    kernel: kernels::VOICE_OUTPUT,
    ports: &[
        STEREO_AUDIO_IN,
        PortSpec::new(
            crate::ir::PortId::new(1),
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        PortSpec::new(
            crate::ir::PortId::new(2),
            PortDirection::Input,
            SignalDomain::Audio,
            ChannelLayout::Mono,
        ),
        STEREO_AUDIO_OUT,
    ],
    controls: &[],
    in_place_safe: true,
    note_control: None,
    taps: MONITOR.taps,
    prepare: prepare_voiceoutput,
    timing: stateless_timing,
    prepared_bytes: size_of::<([f32; 3], bool, crate::output::OutputLimiting, bool)>() as u64,
    state_bytes: size_of::<crate::output::VoiceOutputState>() as u64,
};

fn prepare_voiceoutput(
    node: NodeId,
    kind: IrNodeKind,
    _: &mut PrepareContext<'_>,
) -> Result<PreparedNode, CompileError> {
    let IrNodeKind::VoiceOutput {
        master,
        pan,
        muted,
        limiting,
        dither,
    } = kind
    else {
        return Err(declared_for_another_kind(node));
    };
    let angle = (pan.as_f32() + 1.0) * std::f32::consts::FRAC_PI_4;
    Ok(PreparedNode::VoiceOutput {
        left: master.as_f32() * angle.cos(),
        right: master.as_f32() * angle.sin(),
        threshold: crate::dsp_math::db_to_linear_f32(-0.3),
        muted,
        limiting,
        dither,
    })
}

#[cfg(test)]
pub(crate) mod metadata_original;
#[cfg(test)]
mod metadata_tests;

/// Build cold-start tables in the history allocation quoted by admission.
pub fn initialize_history(prepared: &kernels::PreparedNode, buffer: &mut [f32]) -> bool {
    match prepared {
        kernels::PreparedNode::Convolver {
            settings,
            rate,
            layout,
        } => crate::convolution::initialize(*settings, *rate, *layout, buffer),
        kernels::PreparedNode::Wavetable { settings, .. } => {
            crate::voice::wavetable::prepare(settings.bank, buffer)
        }
        kernels::PreparedNode::GranularOsc { settings, rate, .. } => {
            crate::voice::prepare_grain_table(*settings, *rate, buffer)
        }
        kernels::PreparedNode::PadSynth { settings, rate, .. } => {
            crate::spectral::prepare_pad(*settings, *rate, buffer)
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::quantities::{Amplitude, Gain};
    use crate::time::PlanPosition;

    /// An IR holding one prepared sample and a one-zone map naming it, so the sampler
    /// kind can be prepared like every other (ADR-0026).
    fn sampler_fixture() -> crate::ir::GraphIr {
        use crate::sample::{
            PlaybackRegion, PreparedSample, SampleFrame, SampleMap, SampleRef, SampleZone,
        };
        let sample = PreparedSample::prepare(
            vec![0.0, 0.5, -0.5, 0.25],
            ChannelLayout::Mono,
            SampleRate::new(48_000.0).expect("a real rate"),
        )
        .expect("four finite frames prepare");
        let region = PlaybackRegion::new(SampleFrame::FIRST, SampleFrame::new(4))
            .expect("a region of four frames");
        let zone = SampleZone::new(
            SampleRef::new(0),
            crate::quantities::MidiNote::new(60).expect("a keyboard position"),
            region,
        );
        crate::ir::GraphIr::builder()
            .sample(sample)
            .sample_map(SampleMap::new(vec![zone]))
            .build()
            .expect("a plan with one sample and one map builds")
    }

    /// Every kind this phase has, so a scan over them is a scan over all of them.
    /// `SOUND-INV-033` and `SOUND-INV-035`: the latency kind alone imposes a latency, exactly
    /// its authored frames, and each kind's tail is stated or honestly unstated — `Some(0)`
    /// for a per-frame kind or a source, `None` for the kinds that keep signal without a rule.
    #[test]
    fn only_the_latency_kind_declares_a_latency_and_it_is_its_authored_frames() {
        let rate = SampleRate::new(48_000.0).expect("a rate");
        for kind in every_kind() {
            let timing = timing_of(kind, rate);
            let expected_latency = match kind {
                IrNodeKind::Latency { frames } => frames,
                IrNodeKind::Limiter { settings } => {
                    FrameCount::new(limiter_line(settings, rate) as u64)
                }
                IrNodeKind::Convolver { .. } => {
                    FrameCount::new(crate::convolution::LATENCY_FRAMES as u64)
                }
                IrNodeKind::PhaseVocoder { settings } => {
                    FrameCount::new((settings.fft_size.size() - 1) as u64)
                }
                IrNodeKind::SpectralBlur { settings } => {
                    FrameCount::new((settings.fft_size.size() - 1) as u64)
                }
                IrNodeKind::FeedbackDelay => FrameCount::QUANTUM,
                _ => FrameCount::ZERO,
            };
            assert_eq!(timing.latency, expected_latency, "{kind:?}");
            let expected_tail = match kind {
                IrNodeKind::FeedbackDelay
                | IrNodeKind::Filter { .. }
                | IrNodeKind::Envelope { .. }
                | IrNodeKind::AuxEnvelope { .. }
                | IrNodeKind::Sampler { .. }
                | IrNodeKind::NoteSampler { .. }
                | IrNodeKind::Script { .. }
                | IrNodeKind::AudioScript { .. }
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
                | IrNodeKind::BodyResonance { .. }
                | IrNodeKind::VectorMixer { .. }
                | IrNodeKind::LadderFilter { .. }
                | IrNodeKind::FormantFilter { .. }
                | IrNodeKind::DriftGenerator { .. }
                | IrNodeKind::SubOscillator { .. }
                | IrNodeKind::AdditiveOsc { .. }
                | IrNodeKind::AmFormant { .. }
                | IrNodeKind::RingMod { .. }
                | IrNodeKind::Noise { .. }
                | IrNodeKind::Wavetable { .. }
                | IrNodeKind::Mseg { .. }
                | IrNodeKind::MechanicalNoise { .. }
                | IrNodeKind::KineticModulator { .. }
                | IrNodeKind::Fooglers { .. }
                | IrNodeKind::PadSynth { .. }
                | IrNodeKind::ChaoticOsc { .. }
                | IrNodeKind::MathOscillator { .. }
                | IrNodeKind::BeatDetector { .. }
                | IrNodeKind::PitchTracker { .. }
                | IrNodeKind::KeyboardPanner { .. }
                | IrNodeKind::FractalOsc { .. }
                | IrNodeKind::Euclidean { .. }
                | IrNodeKind::RandomGates { .. }
                | IrNodeKind::TuringMachine { .. }
                | IrNodeKind::GranularOsc { .. }
                | IrNodeKind::VocalTract { .. }
                | IrNodeKind::SpatialPanner { .. }
                | IrNodeKind::Fof { .. }
                | IrNodeKind::VoiceSynth { .. }
                | IrNodeKind::SidOscillator { .. }
                | IrNodeKind::Oscillator { .. }
                | IrNodeKind::MultimodeFilter { .. }
                | IrNodeKind::LaSynth { .. }
                | IrNodeKind::EnvelopeFollower { .. }
                | IrNodeKind::Phaser { .. }
                | IrNodeKind::Univibe { .. }
                | IrNodeKind::Flanger { .. }
                | IrNodeKind::EnsembleChorus { .. }
                | IrNodeKind::NoteScript { .. } => None,
                IrNodeKind::TiltEq { .. }
                | IrNodeKind::Distortion { .. }
                | IrNodeKind::HardClipDistortion { .. }
                | IrNodeKind::TubeDistortion { .. }
                | IrNodeKind::FoldbackDistortion { .. }
                | IrNodeKind::BitcrushDistortion { .. }
                | IrNodeKind::VariableDistortion { .. }
                | IrNodeKind::Delay { .. } => Some(timing.tail.expect("stated")),
                IrNodeKind::Latency { frames } => Some(frames),
                _ => Some(FrameCount::ZERO),
            };
            assert_eq!(timing.tail, expected_tail, "{kind:?}");
            let keeps_history = matches!(
                kind,
                IrNodeKind::Flanger { .. }
                    | IrNodeKind::ModalResonator { .. }
                    | IrNodeKind::BbdDelay { .. }
                    | IrNodeKind::Reverb { .. }
                    | IrNodeKind::Chorus { .. }
                    | IrNodeKind::Limiter { .. }
                    | IrNodeKind::ReverseGateReverb { .. }
                    | IrNodeKind::GranularFx { .. }
                    | IrNodeKind::ShimmerReverb { .. }
                    | IrNodeKind::Convolver { .. }
                    | IrNodeKind::PhaseVocoder { .. }
                    | IrNodeKind::SpectralBlur { .. }
                    | IrNodeKind::Vocoder { .. }
                    | IrNodeKind::EnsembleChorus { .. }
                    | IrNodeKind::Delay { .. }
                    | IrNodeKind::Latency { .. }
                    | IrNodeKind::SpatialPanner { .. }
                    | IrNodeKind::Fof { .. }
                    | IrNodeKind::VoiceSynth { .. }
                    | IrNodeKind::VocalTract { .. }
                    | IrNodeKind::Wavetable { .. }
                    | IrNodeKind::GranularOsc { .. }
                    | IrNodeKind::FractalOsc { .. }
                    | IrNodeKind::PitchTracker { .. }
                    | IrNodeKind::PadSynth { .. }
                    | IrNodeKind::Fooglers { .. }
                    | IrNodeKind::AdditiveOsc { .. }
                    | IrNodeKind::FeedbackDelay
            );
            assert_eq!(timing.history > FrameCount::ZERO, keeps_history, "{kind:?}");
        }
        assert_eq!(
            timing_of(
                IrNodeKind::Latency {
                    frames: FrameCount::ZERO
                },
                rate
            ),
            NodeTiming::STATELESS,
            "a latency of no frames is a pass-through and declares nothing"
        );
    }

    #[test]
    fn every_declared_control_is_below_the_reserved_floor() {
        // ADR-0058 reserves two control indices to the render loop — a reset and a fade —
        // and a declaration using either would have its control moved by a steal.
        for kind in every_kind() {
            let Some(descriptor) = descriptor(kind) else {
                continue;
            };
            for spec in &descriptor.controls {
                assert!(
                    spec.control < kernels::ControlIndex::RESERVED_FLOOR,
                    "{kind:?} declares control {:?}, a loop-reserved index",
                    spec.control
                );
            }
        }
    }

    pub(super) fn every_kind() -> Vec<IrNodeKind> {
        vec![
            IrNodeKind::Script {
                program: crate::script::ScriptRef::new(0),
            },
            IrNodeKind::AudioScript {
                program: crate::script::ScriptRef::new(0),
            },
            IrNodeKind::NoteScript {
                program: crate::script::ScriptRef::new(0),
            },
            IrNodeKind::Controller {
                kind: crate::controller::ControllerKind::ModWheel,
            },
            IrNodeKind::Controller {
                kind: crate::controller::ControllerKind::Aftertouch,
            },
            IrNodeKind::Controller {
                kind: crate::controller::ControllerKind::PitchBend,
            },
            IrNodeKind::Controller {
                kind: crate::controller::ControllerKind::MidiCc(
                    crate::controller::MidiCcNumber::new(2).expect("CC"),
                ),
            },
            IrNodeKind::NoteSource {
                kind: crate::controller::NoteSource::Velocity,
            },
            IrNodeKind::NoteSource {
                kind: crate::controller::NoteSource::NoteNumber,
            },
            IrNodeKind::NoteSource {
                kind: crate::controller::NoteSource::Pressure,
            },
            IrNodeKind::NoteSource {
                kind: crate::controller::NoteSource::ReleaseVelocity,
            },
            IrNodeKind::Silence,
            IrNodeKind::Constant {
                level: Amplitude::UNITY,
            },
            IrNodeKind::ControlConstant {
                value: NormalizedValue::FULL,
            },
            IrNodeKind::TransportClock {
                source: crate::ir::TransportClockSource::BeatPhase,
                tempo: crate::tempo::Bpm::DEFAULT,
                bar_beats: crate::ir::BarBeats::FOUR_FOUR,
            },
            IrNodeKind::Impulse {
                position: PlanPosition::ZERO,
            },
            IrNodeKind::Sine {
                frequency: crate::quantities::Hertz::ZERO,
                amplitude: Amplitude::UNITY,
            },
            IrNodeKind::Saw {
                frequency: crate::quantities::Hertz::ZERO,
                amplitude: Amplitude::UNITY,
            },
            IrNodeKind::Gain {
                factor: Gain::UNITY,
            },
            IrNodeKind::Sampler {
                pitch_tracking: crate::sample::PitchTracking::Follow,
                fine_tune: crate::quantities::Cents::ZERO,
                map: crate::sample::SampleMapRef::new(0),
                level: Amplitude::UNITY,
                velocity_sensitivity: NormalizedValue::FULL,
                start_offset: NormalizedValue::ZERO,
                play_mode: crate::sample::PlayMode::Sustain,
                direction: crate::sample::PlayDirection::Forward,
            },
            IrNodeKind::NoteSampler {
                pitch_tracking: crate::sample::PitchTracking::Follow,
                fine_tune: crate::quantities::Cents::ZERO,
                map: crate::sample::SampleMapRef::new(0),
                level: Amplitude::UNITY,
                velocity_sensitivity: NormalizedValue::FULL,
                start_offset: NormalizedValue::ZERO,
                play_mode: crate::sample::PlayMode::Sustain,
                direction: crate::sample::PlayDirection::Forward,
            },
            IrNodeKind::VelocityScaler {
                sensitivity: crate::quantities::NormalizedValue::FULL,
            },
            IrNodeKind::Channel {
                fader: Amplitude::UNITY,
                pan: crate::controller::BipolarValue::ZERO,
                muted: false,
            },
            IrNodeKind::Mix,
            IrNodeKind::MonoSum,
            IrNodeKind::ControlSum,
            IrNodeKind::Balance {
                level: Amplitude::UNITY,
                pan: crate::controller::BipolarValue::ZERO,
                muted: false,
            },
            IrNodeKind::Trim {
                level: Amplitude::UNITY,
            },
            IrNodeKind::MasterGain {
                level: Amplitude::UNITY,
            },
            IrNodeKind::Send {
                level: Amplitude::UNITY,
                muted: false,
            },
            IrNodeKind::PostFaderSend {
                fader: Amplitude::UNITY,
                pan: crate::controller::BipolarValue::ZERO,
                muted: false,
                level: Amplitude::UNITY,
            },
            IrNodeKind::SoftClip,
            IrNodeKind::HardClamp,
            IrNodeKind::Waveshaper {
                settings: crate::inserts::WaveshaperSettings {
                    curve: crate::inserts::WaveshaperCurve::SineFold,
                    drive: crate::quantities::NormalizedValue::new(0.65).unwrap(),
                    bias: crate::controller::BipolarValue::new(-0.1).unwrap(),
                    symmetry: crate::controller::BipolarValue::new(0.3).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                },
            },
            IrNodeKind::Phaser {
                settings: crate::inserts::PhaserSettings {
                    rate: crate::quantities::Hertz::new(0.45).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                    feedback: crate::controller::BipolarValue::new(-0.4).unwrap(),
                    center_freq: crate::quantities::Hertz::new(1234.5).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.65).unwrap(),
                },
            },
            IrNodeKind::Univibe {
                settings: crate::inserts::UnivibeSettings {
                    rate: crate::quantities::Hertz::new(1.2).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(0.85).unwrap(),
                    feedback: crate::quantities::NormalizedValue::new(0.6).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.75).unwrap(),
                },
            },
            IrNodeKind::Flanger {
                settings: crate::inserts::FlangerSettings {
                    rate: crate::quantities::Hertz::new(1.1).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                    feedback: crate::controller::BipolarValue::new(-0.55).unwrap(),
                    delay: crate::quantities::Milliseconds::new(2.3).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                },
            },
            IrNodeKind::EnsembleChorus {
                settings: crate::inserts::EnsembleChorusSettings {
                    rate: crate::quantities::Hertz::new(0.65).unwrap(),
                    depth: crate::quantities::Milliseconds::new(1.7).unwrap(),
                    base_delay: crate::quantities::Milliseconds::new(15.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    tone: crate::quantities::NormalizedValue::new(0.67).unwrap(),
                    noise: crate::quantities::NormalizedValue::new(0.2).unwrap(),
                    stereo_width: crate::quantities::NormalizedValue::new(0.75).unwrap(),
                    voices: crate::inserts::NodeVoiceCount::DUAL,
                },
            },
            IrNodeKind::TransientShaper {
                settings: crate::inserts::TransientShaperSettings {
                    attack: crate::quantities::Decibels::new(0.0).unwrap(),
                    sustain: crate::quantities::Decibels::new(0.0).unwrap(),
                    sensitivity: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    window: crate::quantities::Milliseconds::new(10.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::CrossoverSplitter {
                settings: crate::inserts::CrossoverSplitterSettings {
                    frequency: crate::quantities::Hertz::new(1000.0).unwrap(),
                    low_gain: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    high_gain: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::FrequencyShifter {
                settings: crate::inserts::FrequencyShifterSettings {
                    shift: crate::quantities::Hertz::new(0.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    mode: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                },
            },
            IrNodeKind::ModalResonator {
                settings: crate::inserts::ModalResonatorSettings {
                    base_note: crate::quantities::MidiNote::new(60).unwrap(),
                    spread: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    modes: crate::inserts::NodeVoiceCount::new(8),
                    decay: crate::quantities::NormalizedValue::new(0.6).unwrap(),
                    brightness: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::BbdDelay {
                settings: crate::inserts::BbdDelaySettings {
                    time: crate::quantities::Seconds::new(0.3).unwrap(),
                    feedback: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    tone: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    wow_flutter: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    clock_noise: crate::quantities::NormalizedValue::new(0.2).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                },
            },
            IrNodeKind::Reverb {
                settings: crate::inserts::ReverbSettings {
                    room_size: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    pre_delay: crate::quantities::Seconds::new(0.0).unwrap(),
                    damping: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    width: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    decay: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    diffusion: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    low_cut: crate::quantities::Hertz::new(80.0).unwrap(),
                },
            },
            IrNodeKind::Chorus {
                settings: crate::inserts::ChorusSettings {
                    rate: crate::quantities::Hertz::new(0.5).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    voices: crate::inserts::NodeVoiceCount::new(2),
                },
            },
            IrNodeKind::Eq {
                settings: crate::inserts::EqSettings {
                    low_frequency: crate::quantities::Hertz::new(200.0).unwrap(),
                    low_gain: crate::quantities::Decibels::new(0.0).unwrap(),
                    mid_frequency: crate::quantities::Hertz::new(1000.0).unwrap(),
                    mid_gain: crate::quantities::Decibels::new(0.0).unwrap(),
                    mid_q: crate::quantities::Resonance::new(1.0).unwrap(),
                    high_frequency: crate::quantities::Hertz::new(4000.0).unwrap(),
                    high_gain: crate::quantities::Decibels::new(0.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::Limiter {
                settings: crate::inserts::LimiterSettings {
                    ceiling: crate::quantities::Decibels::new(-0.3).unwrap(),
                    look_ahead: crate::quantities::Milliseconds::new(3.0).unwrap(),
                    release: crate::quantities::Milliseconds::new(100.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::ReverseGateReverb {
                settings: crate::inserts::ReverseGateReverbSettings {
                    window: crate::quantities::Milliseconds::new(600.0).unwrap(),
                    mode: crate::inserts::ReverseGateMode::Reverse,
                    trigger: crate::inserts::ReverseGateTrigger::Periodic,
                    threshold: crate::quantities::Decibels::new(-24.0).unwrap(),
                    gate_time: crate::quantities::Milliseconds::new(120.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::GranularFx {
                settings: crate::inserts::GranularFxSettings {
                    buffer: crate::quantities::Seconds::new(2.0).unwrap(),
                    grain_size: crate::quantities::Milliseconds::new(40.0).unwrap(),
                    density: crate::quantities::NormalizedValue::new(0.6).unwrap(),
                    position: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    pos_spread: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    pitch_spread: crate::quantities::NormalizedValue::new(0.2).unwrap(),
                    pan_spread: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    freeze: false,
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::ShimmerReverb {
                settings: crate::inserts::ShimmerReverbSettings {
                    room_size: crate::quantities::NormalizedValue::new(0.6).unwrap(),
                    decay: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    damping: crate::quantities::NormalizedValue::new(0.4).unwrap(),
                    pre_delay: crate::quantities::Seconds::new(0.0).unwrap(),
                    pitch: crate::quantities::Semitones::new(12.0).unwrap(),
                    shimmer: crate::quantities::NormalizedValue::new(0.35).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.4).unwrap(),
                },
            },
            IrNodeKind::Convolver {
                settings: crate::inserts::ConvolverSettings {
                    ir_type: crate::inserts::ImpulseResponse::Plate,
                    mix: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    pre_delay: crate::quantities::Milliseconds::new(0.0).unwrap(),
                    decay: crate::inserts::ConvolverDecay::FULL,
                    brightness: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                    dynamic: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                },
            },
            IrNodeKind::PhaseVocoder {
                settings: crate::inserts::PhaseVocoderSettings {
                    fft_size: crate::inserts::FftSizeOption::Fft1024,
                    mix: crate::quantities::NormalizedValue::MAX,
                    freeze: false,
                    pitch_shift: crate::quantities::Semitones::new(0.0).unwrap(),
                },
            },
            IrNodeKind::SpectralBlur {
                settings: crate::inserts::SpectralBlurSettings {
                    fft_size: crate::inserts::FftSizeOption::Fft1024,
                    mix: crate::quantities::NormalizedValue::MAX,
                    freeze: false,
                    blur_time: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    blur_freq: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                },
            },
            IrNodeKind::Vocoder {
                settings: crate::inserts::VocoderSettings {
                    order: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    window_size: crate::quantities::Milliseconds::new(20.0).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::BodyResonance {
                settings: crate::voice::BodyResonanceSettings {
                    freq: crate::quantities::Hertz::new(200.0).unwrap(),
                    resonance: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    size: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    bright: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                },
            },
            IrNodeKind::VectorMixer {
                x: crate::controller::BipolarValue::CENTER,
                y: crate::controller::BipolarValue::CENTER,
            },
            IrNodeKind::LadderFilter {
                settings: crate::voice::LadderFilterSettings {
                    cutoff: crate::quantities::Hertz::new(1000.0).unwrap(),
                    resonance: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    drive: crate::quantities::Gain::new(1.0).unwrap(),
                },
            },
            IrNodeKind::FormantFilter {
                settings: crate::voice::FormantFilterSettings {
                    vowel: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    cutoff: crate::quantities::Hertz::new(1000.0).unwrap(),
                    resonance: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    mix: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::DriftGenerator {
                settings: crate::voice::DriftGeneratorSettings {
                    seed: crate::voice::VoiceNoiseSeed::from_identity(1),
                    rate: crate::quantities::Hertz::new(0.2).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    smoothness: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                },
            },
            IrNodeKind::SubOscillator {
                settings: crate::voice::SubOscillatorSettings {
                    waveform: crate::voice::SubOscWaveform::Square,
                    octave: crate::voice::SubOscOctave::MinusOne,
                    level: crate::quantities::Gain::new(0.5).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                },
            },
            IrNodeKind::AdditiveOsc {
                settings: crate::voice::AdditiveOscSettings {
                    tilt: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    odd_even: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    brightness: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    stretch: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    randomize: crate::quantities::NormalizedValue::new(0.1).unwrap(),
                    level: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                },
            },
            IrNodeKind::AmFormant {
                settings: crate::voice::AmFormantSettings {
                    vowel: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    carrier_ratio: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                    level: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                },
            },
            IrNodeKind::RingMod {
                settings: crate::voice::RingModSettings {
                    carrier_freq: crate::quantities::Hertz::new(440.0).unwrap(),
                    carrier_wave: crate::voice::Waveform::Sine,
                    mix: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    freq_ratio: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    key_track: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                },
            },
            IrNodeKind::Noise {
                settings: crate::voice::NoiseSettings {
                    color: crate::voice::NoiseColor::Pink,
                    seed: crate::voice::VoiceNoiseSeed::new(1),
                    level: crate::quantities::Gain::new(1.0).unwrap(),
                },
            },
            IrNodeKind::Mixer {
                settings: crate::voice::MixerSettings {
                    input_levels: [crate::quantities::Gain::new(1.0).unwrap(); 8],
                    master: crate::quantities::Gain::new(1.0).unwrap(),
                    mute: false,
                    limiter_enabled: false,
                },
            },
            IrNodeKind::ControlMixer {
                settings: crate::voice::MixerSettings {
                    input_levels: [crate::quantities::Gain::new(1.0).unwrap(); 8],
                    master: crate::quantities::Gain::new(1.0).unwrap(),
                    mute: false,
                    limiter_enabled: false,
                },
            },
            IrNodeKind::AudioInput {
                settings: crate::quantities::Gain::new(1.0).unwrap(),
            },
            IrNodeKind::Wavetable {
                settings: crate::voice::WavetableSettings {
                    bank: crate::voice::WaveBank::Basic,
                    position: crate::quantities::NormalizedValue::ZERO,
                    detune: crate::quantities::PitchCents::new(0.0).unwrap(),
                    octave: crate::quantities::Semitones::new(0.0).unwrap(),
                    level: crate::quantities::Gain::new(1.0).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                },
            },
            IrNodeKind::Mseg {
                settings: crate::voice::MsegSettings {
                    segments: [crate::voice::MsegSegment {
                        time: crate::quantities::Seconds::new(0.01).unwrap(),
                        target: crate::quantities::NormalizedValue::MAX,
                        curve: crate::controller::BipolarValue::ZERO,
                    }; 16],
                    active: crate::voice::StepCount::new(4),
                    sustain: crate::voice::MsegSlot::new(2).unwrap(),
                    loop_start: crate::voice::MsegSlot::new(0).unwrap(),
                    loop_end: crate::voice::MsegSlot::new(1).unwrap(),
                    loop_enabled: false,
                    scale: crate::voice::EnvelopeTimeScale::UNITY,
                },
            },
            IrNodeKind::MechanicalNoise {
                settings: crate::voice::MechanicalNoiseSettings {
                    seed: crate::voice::VoiceNoiseSeed::from_identity(1),
                    noise_type: crate::voice::MechanicalNoiseType::KeyDown,
                    duration: crate::quantities::Milliseconds::new(10.0).unwrap(),
                    cutoff: crate::quantities::Hertz::new(3000.0).unwrap(),
                    vel_sens: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    level: crate::quantities::Gain::new(0.1).unwrap(),
                },
            },
            IrNodeKind::KineticModulator {
                settings: crate::voice::KineticModulatorSettings {
                    duration: crate::quantities::Seconds::new(0.5).unwrap(),
                    curve: crate::voice::EasingCurve::CubicOut,
                    overshoot: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    loop_mode: crate::voice::KineticLoopMode::OneShot,
                    bipolar: false,
                    retrigger: true,
                },
            },
            IrNodeKind::Fooglers {
                settings: crate::voice::FooglersSettings {
                    tap1: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    tap2: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    feedback: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                    damping: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    level: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                },
            },
            IrNodeKind::LaSynth {
                settings: crate::voice::LaSynthSettings {
                    attack_type: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    attack_time: crate::quantities::Milliseconds::new(30.0).unwrap(),
                    attack_level: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    x_fade_time: crate::quantities::Milliseconds::new(50.0).unwrap(),
                    brightness: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                },
            },
            IrNodeKind::PadSynth {
                settings: crate::voice::PadSynthSettings {
                    bandwidth: crate::quantities::NormalizedValue::new(0.4).unwrap(),
                    tilt: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    detune: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    base_freq: crate::quantities::Hertz::new(261.63).unwrap(),
                    level: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                },
            },
            IrNodeKind::ChaoticOsc {
                settings: crate::voice::ChaoticOscSettings {
                    system: crate::voice::ChaoticSystem::Rossler,
                    rate: crate::quantities::Hertz::new(1.0).unwrap(),
                    chaos: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    depth: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::MathOscillator {
                settings: crate::voice::MathOscillatorSettings {
                    algorithm: crate::voice::MathAlgo::SineFM,
                    frequency: crate::quantities::Hertz::new(440.0).unwrap(),
                    param_a: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    param_b: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    param_c: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    level: crate::quantities::Gain::new(1.0).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                },
            },
            IrNodeKind::BeatDetector {
                settings: crate::voice::BeatDetectorSettings {
                    sensitivity: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    filter_freq: crate::quantities::Hertz::new(150.0).unwrap(),
                    hold_time: crate::quantities::Milliseconds::new(50.0).unwrap(),
                },
            },
            IrNodeKind::PitchTracker {
                settings: crate::voice::PitchTrackerSettings {
                    sensitivity: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    min_freq: crate::quantities::Hertz::new(50.0).unwrap(),
                    max_freq: crate::quantities::Hertz::new(2000.0).unwrap(),
                    smoothing: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                },
            },
            IrNodeKind::KeyboardPanner {
                settings: crate::voice::KeyboardPannerSettings {
                    spread: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    center: crate::quantities::MidiNote::new(60).unwrap(),
                    curve: crate::controller::BipolarValue::new(0.0).unwrap(),
                    invert: crate::voice::Polarity::Normal,
                },
            },
            IrNodeKind::FractalOsc {
                settings: crate::voice::FractalOscSettings {
                    roughness: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    spacing: crate::quantities::NormalizedValue::new(0.11).unwrap(),
                    dispersion: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    spread: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    level: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                },
            },
            IrNodeKind::Euclidean {
                settings: crate::voice::EuclideanSettings {
                    tempo: crate::tempo::Bpm::DEFAULT,
                    steps: crate::voice::StepCount::new(16),
                    pulses: crate::voice::StepCount::new(4),
                    rotation: crate::voice::StepCount::new(0),
                    swing: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                },
            },
            IrNodeKind::RandomGates {
                settings: crate::voice::RandomGatesSettings {
                    tempo: crate::tempo::Bpm::DEFAULT,
                    density: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    seed: crate::voice::VoiceNoiseSeed::new(42),
                    burst: crate::quantities::NormalizedValue::new(0.1).unwrap(),
                    gate_len: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                },
            },
            IrNodeKind::TuringMachine {
                settings: crate::voice::TuringMachineSettings {
                    tempo: crate::tempo::Bpm::DEFAULT,
                    mutation: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    range: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    scale: crate::voice::TuringScale::Chromatic,
                    length: crate::voice::StepCount::new(16),
                },
            },
            IrNodeKind::GranularOsc {
                settings: crate::voice::GranularOscSettings {
                    grain_size: crate::quantities::Milliseconds::new(50.0).unwrap(),
                    density: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    position: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    pos_spread: crate::quantities::NormalizedValue::new(0.1).unwrap(),
                    pitch_spread: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    pan_spread: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    freeze: false,
                    window: crate::voice::GrainWindow::Hann,
                    source: crate::voice::GrainSource::Saw,
                    level: crate::quantities::Gain::new(1.0).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                },
            },
            IrNodeKind::VocalTract {
                settings: crate::voice::VocalTractSettings {
                    tongue: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    constriction: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    lips: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    length: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    nasality: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    breathiness: crate::quantities::NormalizedValue::new(0.1).unwrap(),
                    level: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                },
            },
            IrNodeKind::SpatialPanner {
                settings: crate::voice::SpatialPannerSettings {
                    x: crate::controller::BipolarValue::new(0.0).unwrap(),
                    y: crate::controller::BipolarValue::new(0.4).unwrap(),
                    z: crate::controller::BipolarValue::new(0.0).unwrap(),
                    diffusion: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    er_level: crate::quantities::NormalizedValue::new(0.4).unwrap(),
                    direct_level: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                    absorption: crate::quantities::NormalizedValue::new(0.4).unwrap(),
                    air_absorption: crate::quantities::NormalizedValue::new(0.1).unwrap(),
                    distance: crate::quantities::NormalizedValue::new(1.0).unwrap(),
                },
            },
            IrNodeKind::Fof {
                settings: crate::voice::FofSettings {
                    vowel: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    formant_shift: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    skirt: crate::quantities::NormalizedValue::new(0.3).unwrap(),
                    bandwidth: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    breathiness: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    vibrato_rate: crate::quantities::Hertz::new(5.5).unwrap(),
                    vibrato_depth: crate::quantities::PitchCents::new(0.0).unwrap(),
                    unison_voices: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    unison_detune: crate::quantities::PitchCents::new(15.0).unwrap(),
                    unison_spread: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    level: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                },
            },
            IrNodeKind::VoiceSynth {
                settings: crate::voice::VoiceSynthSettings {
                    vowel: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    formant_shift: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    breathiness: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    open_quotient: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    tilt: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    vibrato_rate: crate::quantities::Hertz::new(5.5).unwrap(),
                    vibrato_depth: crate::quantities::PitchCents::new(0.0).unwrap(),
                    unison_voices: crate::quantities::NormalizedValue::new(0.0).unwrap(),
                    unison_detune: crate::quantities::PitchCents::new(15.0).unwrap(),
                    unison_spread: crate::quantities::NormalizedValue::new(0.7).unwrap(),
                    level: crate::quantities::NormalizedValue::new(0.8).unwrap(),
                },
            },
            IrNodeKind::SidOscillator {
                settings: crate::voice::SidOscillatorSettings {
                    noise_seed: crate::voice::SidNoiseSeed::DEFAULT,
                    freq_reg: crate::voice::SidFrequencyRegister::DEFAULT,
                    pw_reg: crate::voice::SidPulseWidthRegister::DEFAULT,
                    seq_len: crate::voice::SidSequenceLength::DEFAULT,
                    seq_rate: crate::voice::SidSequenceRate::DEFAULT,
                    waveform_steps: [crate::voice::SidWaveformMask::DEFAULT; 16],
                    seq_freq_mask: crate::voice::SidFrequencyMask::DEFAULT,
                    frequency_steps: [crate::voice::SidFrequencyRegister::DEFAULT; 16],
                    triangle: false,
                    sawtooth: true,
                    pulse: false,
                    noise: false,
                    track_pitch: true,
                    test: false,
                    ring_mod: false,
                    hard_sync: false,
                    model: crate::voice::SidModel::Mos6581,
                    clock: crate::voice::SidClock::Pal,
                    quality: crate::voice::SidQuality::Fast,
                    dc_block: true,
                    level: crate::quantities::Gain::new(1.0).unwrap(),
                    glide_time: crate::quantities::Seconds::new(0.0).unwrap(),
                    seq_loop: false,
                },
            },
            IrNodeKind::Oscillator {
                settings: crate::voice::OscillatorSettings {
                    waveform: crate::voice::OscillatorWaveform::Sawtooth,
                    frequency: crate::quantities::Hertz::A4,
                    detune: crate::quantities::PitchCents::ZERO,
                    octave: crate::quantities::Semitones::ZERO,
                    pulse_width: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    level: crate::quantities::Gain::UNITY,
                    phase: crate::quantities::NormalizedValue::ZERO,
                    fm_mode: crate::voice::OscillatorFmMode::Exponential,
                    fm_amount: crate::controller::BipolarValue::MAX,
                    unison_voices: crate::voice::OscillatorUnisonCount::ONE,
                    unison_detune: crate::quantities::PitchCents::new(10.0).unwrap(),
                    unison_spread: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                    unison_phase_random: crate::quantities::NormalizedValue::ZERO,
                    cross_mod_amount: crate::quantities::NormalizedValue::ZERO,
                    anti_alias: crate::voice::OscillatorAntiAlias::PolyBlep,
                    glide_time: crate::quantities::Seconds::ZERO,
                    seed: crate::voice::VoiceNoiseSeed::from_identity(1),
                },
            },
            IrNodeKind::MultimodeFilter {
                settings: crate::voice::MultimodeFilterSettings {
                    mode: crate::voice::FilterMode::Lowpass,
                    model: crate::voice::FilterModel::Standard,
                    cutoff: crate::quantities::Hertz::new(2400.0).unwrap(),
                    resonance: crate::quantities::NormalizedValue::new(0.24).unwrap(),
                    velocity_sensitivity: crate::quantities::NormalizedValue::ZERO,
                    key_tracking: crate::quantities::NormalizedValue::ZERO,
                    drive: crate::quantities::Gain::UNITY,
                    envelope_amount: crate::controller::BipolarValue::ZERO,
                    cutoff_mod: crate::controller::BipolarValue::ZERO,
                    morph: crate::quantities::NormalizedValue::ZERO,
                },
            },
            IrNodeKind::EnvelopeFollower {
                settings: crate::voice::EnvelopeFollowerSettings {
                    attack: crate::quantities::Milliseconds::new(5.0).unwrap(),
                    release: crate::quantities::Milliseconds::new(50.0).unwrap(),
                    sensitivity: crate::quantities::NormalizedValue::new(0.5).unwrap(),
                },
            },
            IrNodeKind::MidSide {
                width: NormalizedValue::FULL,
                mid_gain: crate::quantities::Gain::UNITY,
                side_gain: crate::quantities::Gain::UNITY,
                rotation: crate::controller::BipolarValue::ZERO,
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::TiltEq {
                tilt: crate::controller::BipolarValue::ZERO,
                center: CutoffFrequency::new(800.0).expect("positive"),
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::Distortion {
                drive: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::HardClipDistortion {
                drive: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::TubeDistortion {
                drive: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::FoldbackDistortion {
                drive: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::BitcrushDistortion {
                drive: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
                mix: NormalizedValue::FULL,
                bit_depth: crate::quantities::BitDepth::DEFAULT,
            },
            IrNodeKind::VariableDistortion {
                drive: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
                mix: NormalizedValue::FULL,
            },
            IrNodeKind::Delay {
                sync_division: None,
                mode: crate::inserts::DelayMode::Mono,
                time_left: crate::quantities::DelayTime::MIN,
                time_right: crate::quantities::DelayTime::MIN,
                feedback: crate::quantities::DelayFeedback::ZERO,
                mix: NormalizedValue::ZERO,
                tone: NormalizedValue::FULL,
            },
            IrNodeKind::Latency {
                frames: FrameCount::new(7),
            },
            IrNodeKind::Compressor {
                settings: crate::dynamics::CompressorSettings::default(),
            },
            IrNodeKind::FeedbackDelay,
            IrNodeKind::Amplifier,
            IrNodeKind::Monitor,
            IrNodeKind::VoiceAmplifier {
                level: crate::quantities::Amplitude::UNITY,
                pan: crate::controller::BipolarValue::ZERO,
                cv_bipolar: false,
            },
            IrNodeKind::VoiceOutput {
                master: crate::quantities::NormalizedValue::FULL,
                pan: crate::controller::BipolarValue::ZERO,
                muted: false,
                limiting: crate::output::OutputLimiting::SoftKnee,
                dither: false,
            },
            IrNodeKind::StereoVelocityScaler {
                sensitivity: crate::quantities::NormalizedValue::FULL,
            },
            IrNodeKind::StereoMonitor,
            IrNodeKind::StereoToMono,
            IrNodeKind::Envelope {
                attack: crate::quantities::Seconds::ZERO,
                decay: crate::quantities::Seconds::ZERO,
                sustain: crate::quantities::NormalizedValue::FULL,
                release: crate::quantities::Seconds::ZERO,
                velocity_sensitivity: crate::quantities::NormalizedValue::FULL,
                shaping: crate::voice::EnvelopeShaping::LINEAR,
            },
            IrNodeKind::AuxEnvelope {
                attack: crate::quantities::Seconds::ZERO,
                decay: crate::quantities::Seconds::ZERO,
                sustain: crate::quantities::NormalizedValue::FULL,
                release: crate::quantities::Seconds::ZERO,
                velocity_sensitivity: crate::quantities::NormalizedValue::FULL,
                shaping: crate::voice::EnvelopeShaping::LINEAR,
            },
            IrNodeKind::Lfo {
                restart_on_assignment: false,
                waveform: crate::ir::LfoWaveform::Sine,
                rate: crate::quantities::Hertz::ONE,
                depth: NormalizedValue::FULL,
                phase_offset: crate::quantities::PhaseOffset::ZERO,
                polarity: crate::ir::LfoPolarity::Bipolar,
                tempo_sync: None,
                seed: None,
            },
            IrNodeKind::Filter {
                cutoff: CutoffFrequency::new(1_000.0).expect("positive"),
                resonance: Resonance::BUTTERWORTH,
            },
            IrNodeKind::Output,
        ]
    }

    #[test]
    fn descriptor_destinations_are_sample_positioned() {
        // `SOUND-INV-021`: a note's magnitudes must be in force at the sample its gate
        // rises. A destination declared at quantum rate could not be — its write would
        // wait for the boundary after the gate — so the pairing is checked rather than
        // remembered. This is the assertion `ControlSpec::magnitude`'s documentation
        // names, and it fails for a kind added with the wrong rate.
        for kind in every_kind() {
            let Some(descriptor) = descriptor(kind) else {
                continue;
            };
            for spec in &descriptor.controls {
                if let Some(magnitude) = spec.magnitude {
                    assert_eq!(
                        spec.rate,
                        if matches!(magnitude, NoteMagnitude::Source(_)) {
                            ControlRate::Quantum
                        } else {
                            ControlRate::Sample
                        },
                        "{kind:?} declares a {magnitude} destination at quantum rate, which \
                         cannot be in force at the sample its note's gate rises"
                    );
                }
            }
        }
    }

    #[test]
    fn a_playable_kind_declares_no_magnitude_twice() {
        // The renderer writes one control per declared destination, so a kind naming the
        // same control as both a pitch and a velocity destination — or naming one twice —
        // would produce two writes racing for one value with no rule about which wins.
        for kind in every_kind() {
            let Some(descriptor) = descriptor(kind) else {
                continue;
            };
            let mut seen: Vec<ControlIndex> = Vec::new();
            for spec in &descriptor.controls {
                if spec.magnitude.is_some() {
                    assert!(
                        !seen.contains(&spec.control),
                        "{kind:?} declares control {:?} as a note destination twice",
                        spec.control
                    );
                    seen.push(spec.control);
                }
            }
        }
    }

    #[test]
    fn a_declared_payload_never_exceeds_the_record_that_holds_it() {
        // The payload figures are written by hand beside the variants they describe, so
        // they drift when a variant changes — one already did, and a reviewer caught it
        // rather than a test. A payload larger than the record it lives in is that drift
        // made checkable: it cannot be true, and it is what an out-of-date figure looks
        // like when the variant shrank.
        for kind in every_kind() {
            assert!(
                prepared_payload_bytes(kind) <= prepared_bytes_per_node(),
                "{kind:?} declares a prepared payload larger than a whole prepared record"
            );
            assert!(
                state_payload_bytes(kind) <= state_bytes_per_node(),
                "{kind:?} declares a state payload larger than a whole state record"
            );
        }
    }

    #[test]
    fn the_widest_payload_accounts_for_the_record_it_sets() {
        // The other direction: the widest declared payload is what makes the record as
        // wide as it is, so the two may differ only by the discriminant and the padding
        // that follows it. A figure that is far *under* the record is the same drift seen
        // from the other side — a variant grew and its line was not updated.
        let widest = every_kind()
            .into_iter()
            .map(prepared_payload_bytes)
            .max()
            .unwrap_or(0);
        let record = prepared_bytes_per_node();
        assert!(
            record.saturating_sub(widest) <= size_of::<u64>() as u64,
            "the widest declared payload is {widest} bytes and a record is {record}; one of \
             the payload figures is out of date"
        );
    }

    /// `P05-S006`: what discovery presents is derived from the declarations and states
    /// nothing of its own, and the names it presents can be looked up.
    ///
    /// Each catalog entry is compared field by field against the declaration it came from
    /// and against the descriptor admission reads, so a catalog that restated a port or a
    /// parameter — the only way discovery and validation could disagree — fails here. Names
    /// are unique across kinds and within a kind, because a discovery surface whose names
    /// collide cannot be addressed by name.
    #[test]
    fn discovery_is_derived_from_the_declarations_admission_reads() {
        let catalog = catalog();
        assert_eq!(catalog.len(), DECLARED.len());
        let mut kind_names = std::collections::BTreeSet::new();
        let mut kind_ids = std::collections::BTreeSet::new();
        for (entry, declared) in catalog.iter().zip(DECLARED) {
            assert_eq!(entry.id, declared.id);
            assert!(
                kind_ids.insert(entry.id),
                "{:?} is declared twice",
                entry.id
            );
            assert_eq!(entry.name, declared.name);
            assert!(
                kind_names.insert(entry.name),
                "{} is declared twice",
                entry.name
            );
            let ports: Vec<PortDescription> = entry.ports.clone();
            assert_eq!(ports.len(), declared.ports.len(), "{}", entry.name);
            for (port, spec) in ports.iter().zip(declared.ports) {
                assert_eq!(
                    (port.id, port.direction, port.domain, port.layout),
                    (spec.id(), spec.direction(), spec.domain(), spec.layout()),
                    "{}",
                    entry.name
                );
            }
            assert_eq!(
                entry.parameters.len(),
                declared.controls.len(),
                "{}",
                entry.name
            );
            let mut parameter_names = std::collections::BTreeSet::new();
            for (parameter, spec) in entry.parameters.iter().zip(declared.controls) {
                assert_eq!(parameter.id, spec.parameter, "{}", entry.name);
                assert_eq!(parameter.controller, spec.controller);
                assert_eq!(parameter.name, spec.name, "{}", entry.name);
                assert_eq!(parameter.unit, spec.default.unit(), "{}", entry.name);
                assert_eq!(parameter.default, spec.default, "{}", entry.name);
                assert_eq!(parameter.law, spec.law, "{}", entry.name);
                assert_eq!(parameter.smoothing, spec.smoothing, "{}", entry.name);
                assert_eq!(parameter.rate, spec.rate, "{}", entry.name);
                assert_eq!(parameter.magnitude, spec.magnitude, "{}", entry.name);
                assert!(
                    parameter_names.insert(parameter.name),
                    "{}: {} twice",
                    entry.name,
                    parameter.name
                );
                assert!(parameter.default.as_f32().is_finite());
            }
            assert_eq!(entry.playable, declared.note_control.is_some());
            assert_eq!(entry.in_place_safe, declared.in_place_safe);
        }
    }

    #[test]
    fn extreme_retained_grain_gain_and_vibrato_render_finite_audio_and_history() {
        use crate::time::{QuantumOffset, QuantumTimeline};
        use kernels::{InputBuffer, MAX_INPUTS, NodeIo, NodeState, TimedControl};
        let rate = SampleRate::DVD_QUALITY;
        for kind in every_kind() {
            let (node, kernel) = match kind {
                IrNodeKind::VoiceSynth { mut settings } => {
                    settings.vibrato_rate = crate::quantities::Hertz::new(1.0).unwrap();
                    settings.vibrato_depth = crate::quantities::PitchCents::new(240_000.0).unwrap();
                    (
                        PreparedNode::VoiceSynth {
                            settings,
                            rate,
                            glide: crate::voice::PreparedPitchGlide::SNAP,
                        },
                        kernels::VOICE_SYNTH,
                    )
                }
                IrNodeKind::GranularOsc { mut settings } => {
                    settings.level = crate::quantities::Gain::new(f32::MAX).unwrap();
                    settings.density = crate::quantities::NormalizedValue::MAX;
                    (
                        PreparedNode::GranularOsc {
                            settings,
                            rate,
                            glide: crate::voice::PreparedPitchGlide::SNAP,
                        },
                        kernels::GRANULAR_OSC,
                    )
                }
                _ => continue,
            };
            let mut state = NodeState::initial(&node);
            let mut history = vec![0.0; kernels::history_frames(&node)];
            assert!(initialize_history(&node, &mut history));
            if matches!(node, PreparedNode::GranularOsc { .. }) {
                let (table, slots) =
                    history.split_at_mut(crate::voice::grain_table_samples(rate.as_f32()));
                table.fill(1.0);
                for slot in slots
                    .as_chunks_mut::<{ crate::voice::GRAIN_RECORD_SAMPLES }>()
                    .0
                {
                    *slot = [0.0, 128.0, 256.0, 1.0, 1.0, 1.0, 0.0];
                }
            }
            let trigger = [TimedControl::parameter(
                QuantumOffset::ZERO,
                kernels::SAMPLER_TRIGGER,
                crate::quantities::ParameterValue::ONE,
            )];
            let mut heard = false;
            for block in 0..256 {
                let mut out = [0.0; 64];
                kernel.run(
                    &node,
                    &mut state,
                    &mut NodeIo {
                        assignments: Default::default(),
                        auxiliary: [None, None, None],
                        out: &mut out,
                        inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                        channels: crate::quantities::ChannelLayout::Mono,
                        history: &mut history,
                        timeline: QuantumTimeline::linear(None),
                        controls: if block == 0 { &trigger } else { &[] },
                        ramps: &[],
                        samples: &[],
                        scripts: Default::default(),
                        sampler_maps: Default::default(),
                    },
                );
                assert!(out.iter().all(|v| v.is_finite()));
                heard |= out.iter().any(|v| *v != 0.0);
            }
            assert!(heard && history.iter().all(|v| v.is_finite()));
        }
    }

    #[test]
    fn stochastic_nodes_keep_their_instance_stream_across_a_reset() {
        use crate::{
            plan::VoiceInstanceIndex,
            time::{QuantumOffset, QuantumTimeline},
            voice::VoiceNoiseSeed,
        };
        use kernels::{ControlIndex, InputBuffer, MAX_INPUTS, NodeIo, NodeState, TimedControl};
        let low = VoiceNoiseSeed::from_identity(9);
        let high = VoiceNoiseSeed::from_identity((1_u64 << 48) | 9);
        assert_ne!(low, high);
        let rate = SampleRate::CD_QUALITY;
        for kind in every_kind() {
            let (node, kernel) = match kind {
                IrNodeKind::MechanicalNoise { mut settings } => {
                    settings.seed = high;
                    (
                        PreparedNode::MechanicalNoise { settings, rate },
                        kernels::MECHANICAL_NOISE,
                    )
                }
                IrNodeKind::DriftGenerator { mut settings } => {
                    settings.seed = high;
                    (
                        PreparedNode::DriftGenerator { settings, rate },
                        kernels::DRIFT_GENERATOR,
                    )
                }
                _ => continue,
            };
            let original = NodeState::initial(&node);
            let mut voice = original;
            voice.initialize_noise_instance(&node, VoiceInstanceIndex::measured(1));
            assert_ne!(voice, original);
            let fresh = voice;
            let render = |state: &mut NodeState, control| {
                kernel.run(
                    &node,
                    state,
                    &mut NodeIo {
                        assignments: Default::default(),
                        auxiliary: [None, None, None],
                        out: &mut [0.0; 8],
                        inputs: [InputBuffer::Unpatched; MAX_INPUTS],
                        channels: crate::quantities::ChannelLayout::Mono,
                        history: &mut [],
                        timeline: QuantumTimeline::linear(None),
                        controls: &[TimedControl::parameter(
                            QuantumOffset::ZERO,
                            control,
                            crate::quantities::ParameterValue::ONE,
                        )],
                        ramps: &[],
                        samples: &[],
                        scripts: Default::default(),
                        sampler_maps: Default::default(),
                    },
                );
            };
            render(&mut voice, kernels::SAMPLER_TRIGGER);
            assert_ne!(voice, fresh);
            let mut reference = fresh;
            render(&mut reference, ControlIndex::RESET);
            render(&mut voice, ControlIndex::RESET);
            assert_eq!(voice, reference);
            let mut other = original;
            render(&mut other, ControlIndex::RESET);
            assert_ne!(voice, other);
        }
    }

    #[test]
    fn voice_modules_and_inserts_refuse_out_of_range_settings_before_rendering() {
        let ir = sampler_fixture();
        let rate = SampleRate::new(48_000.0).expect("sample rate");
        let mut context = PrepareContext {
            base_rate: rate,
            rate,
            ir: &ir,
            samples: &[],
            plan: crate::plan::PlanId::FILL,
            tuning: None,
            sampler_maps: &mut Vec::new(),
            sampler_preparation: &mut crate::sample::preparation::NativeSamplerPreparation,
        };
        let node = NodeId::new(0);
        let smallest_tempo = crate::tempo::Bpm::new(f64::from(f32::from_bits(1))).unwrap();
        for mut kind in every_kind() {
            match &mut kind {
                IrNodeKind::RandomGates { settings } => settings.tempo = smallest_tempo,
                IrNodeKind::TuringMachine { settings } => settings.tempo = smallest_tempo,
                IrNodeKind::Euclidean { settings } => settings.tempo = smallest_tempo,
                _ => continue,
            }
            assert!(prepare(node, kind, &mut context).is_ok());
        }
        // V1 retains these saved values beyond the advertised knob ranges.
        for mut kind in every_kind() {
            match &mut kind {
                IrNodeKind::PadSynth { settings } => {
                    settings.base_freq = crate::quantities::Hertz::new(3000.0).unwrap()
                }
                IrNodeKind::GranularOsc { settings } => {
                    settings.grain_size = crate::quantities::Milliseconds::new(2.0).unwrap();
                    settings.level = crate::quantities::Gain::new(-0.5).unwrap();
                }
                IrNodeKind::MathOscillator { settings } => {
                    settings.level = crate::quantities::Gain::new(-0.5).unwrap()
                }
                IrNodeKind::SidOscillator { settings } => {
                    settings.level = crate::quantities::Gain::new(-0.5).unwrap()
                }
                IrNodeKind::Fof { settings } => {
                    settings.vibrato_rate = crate::quantities::Hertz::new(13.0).unwrap()
                }
                IrNodeKind::VoiceSynth { settings } => {
                    settings.unison_detune = crate::quantities::PitchCents::new(51.0).unwrap()
                }
                _ => continue,
            }
            assert!(prepare(node, kind, &mut context).is_ok(), "{kind:?}");
        }
        let mut checked = 0;
        let mut unit_checked = 0;
        let mut refuses = |kind, rate, field| {
            context.rate = rate;
            assert!(
                matches!(prepare(node, kind, &mut context),
                Err(CompileError::NodeNotPreparable { node: id, fault: PreparationFault::InsertRange { field: actual } })
                if id == node && actual == field),
                "{kind:?}: {field}"
            );
            checked += 1;
        };
        let low_rate = SampleRate::new(16.0).unwrap();
        let high_rate = SampleRate::new(SampleRate::MAX_SUPPORTED.as_f32() * 2.0).unwrap();
        let invalid_feedback = crate::controller::BipolarValue::new(1.0).unwrap();
        macro_rules! refuses_field {
            ($kind:ident, $settings:ident, $field:ident, $value:expr) => {{
                let mut invalid = $settings;
                invalid.$field = $value;
                refuses(
                    IrNodeKind::$kind { settings: invalid },
                    rate,
                    stringify!($field),
                );
            }};
        }
        for kind in every_kind() {
            match kind {
                IrNodeKind::SpatialPanner { .. } => {
                    assert!(crate::quantities::NormalizedValue::new(f32::NAN).is_err());
                    unit_checked += 1;
                }
                IrNodeKind::VectorMixer { .. } => {
                    assert!(crate::controller::BipolarValue::new(f32::NAN).is_err());
                    unit_checked += 1;
                }
                IrNodeKind::MathOscillator { settings } => refuses_field!(
                    MathOscillator,
                    settings,
                    frequency,
                    crate::quantities::Hertz::new(25_000.0).unwrap()
                ),
                IrNodeKind::TuringMachine { mut settings } => {
                    for length in [0, 10, 17, 255] {
                        settings.length = crate::voice::StepCount::new(length);
                        refuses(
                            IrNodeKind::TuringMachine { settings },
                            rate,
                            "Turing register length",
                        );
                    }
                }
                IrNodeKind::PadSynth { .. } => {
                    assert!(crate::quantities::NormalizedValue::new(f32::NAN).is_err());
                    unit_checked += 1;
                }
                IrNodeKind::SpectralBlur { .. } => {
                    assert!(crate::quantities::NormalizedValue::new(f32::NAN).is_err());
                    unit_checked += 1;
                }
                IrNodeKind::PhaseVocoder { .. } => {
                    assert!(crate::quantities::NormalizedValue::new(f32::NAN).is_err());
                    unit_checked += 1;
                }
                IrNodeKind::SubOscillator { settings } => {
                    refuses_field!(
                        SubOscillator,
                        settings,
                        level,
                        crate::quantities::Gain::new(1.1).unwrap()
                    );
                }
                IrNodeKind::AdditiveOsc { .. } => {
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::RingMod { settings } => {
                    refuses_field!(
                        RingMod,
                        settings,
                        carrier_freq,
                        crate::quantities::Hertz::new(0.0).unwrap()
                    )
                }
                IrNodeKind::BodyResonance { settings } => {
                    refuses_field!(
                        BodyResonance,
                        settings,
                        freq,
                        crate::quantities::Hertz::new(-1.0).unwrap()
                    )
                }
                IrNodeKind::MechanicalNoise { settings } => {
                    assert!(crate::quantities::Milliseconds::new(-1.0).is_err());
                    unit_checked += 1;
                    refuses_field!(
                        MechanicalNoise,
                        settings,
                        cutoff,
                        crate::quantities::Hertz::new(-1.0).unwrap()
                    );
                    assert!(crate::quantities::Gain::new(f32::NAN).is_err());
                    unit_checked += 1;
                }
                IrNodeKind::LadderFilter { settings } => {
                    refuses_field!(
                        LadderFilter,
                        settings,
                        cutoff,
                        crate::quantities::Hertz::new(19.0).unwrap()
                    );
                    assert!(crate::quantities::Gain::new(f32::INFINITY).is_err());
                    unit_checked += 1;
                    refuses(kind, low_rate, "sample rate");
                }
                IrNodeKind::FormantFilter { settings } => {
                    refuses_field!(
                        FormantFilter,
                        settings,
                        cutoff,
                        crate::quantities::Hertz::new(199.0).unwrap()
                    );
                    refuses(kind, low_rate, "sample rate");
                }
                IrNodeKind::EnvelopeFollower { settings } => {
                    refuses_field!(
                        EnvelopeFollower,
                        settings,
                        attack,
                        crate::quantities::Milliseconds::new(0.0).unwrap()
                    );
                    refuses_field!(
                        EnvelopeFollower,
                        settings,
                        release,
                        crate::quantities::Milliseconds::new(0.0).unwrap()
                    );
                }
                IrNodeKind::DriftGenerator { settings } => {
                    refuses_field!(
                        DriftGenerator,
                        settings,
                        rate,
                        crate::quantities::Hertz::new(0.0).unwrap()
                    )
                }
                IrNodeKind::Phaser { settings } => {
                    refuses_field!(
                        Phaser,
                        settings,
                        rate,
                        crate::quantities::Hertz::new(0.01).unwrap()
                    );
                    refuses_field!(Phaser, settings, feedback, invalid_feedback);
                    refuses_field!(
                        Phaser,
                        settings,
                        center_freq,
                        crate::quantities::Hertz::new(50.0).unwrap()
                    );
                    refuses(kind, low_rate, "sample rate");
                }
                IrNodeKind::Univibe { settings } => {
                    refuses_field!(
                        Univibe,
                        settings,
                        rate,
                        crate::quantities::Hertz::new(10.1).unwrap()
                    );
                    refuses_field!(Univibe, settings, feedback, NormalizedValue::FULL);
                    refuses(kind, low_rate, "sample rate");
                }
                IrNodeKind::Flanger { settings } => {
                    refuses_field!(
                        Flanger,
                        settings,
                        rate,
                        crate::quantities::Hertz::new(0.01).unwrap()
                    );
                    refuses_field!(Flanger, settings, feedback, invalid_feedback);
                    refuses_field!(
                        Flanger,
                        settings,
                        delay,
                        crate::quantities::Milliseconds::new(0.01).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::EnsembleChorus { settings } => {
                    refuses_field!(
                        EnsembleChorus,
                        settings,
                        rate,
                        crate::quantities::Hertz::new(0.1).unwrap()
                    );
                    refuses_field!(
                        EnsembleChorus,
                        settings,
                        depth,
                        crate::quantities::Milliseconds::new(3.0).unwrap()
                    );
                    refuses_field!(
                        EnsembleChorus,
                        settings,
                        base_delay,
                        crate::quantities::Milliseconds::new(24.0).unwrap()
                    );
                    refuses_field!(
                        EnsembleChorus,
                        settings,
                        voices,
                        crate::inserts::NodeVoiceCount::new(4)
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::TransientShaper { settings } => {
                    refuses_field!(
                        TransientShaper,
                        settings,
                        attack,
                        crate::quantities::Decibels::new(25.0).unwrap()
                    );
                    refuses_field!(
                        TransientShaper,
                        settings,
                        window,
                        crate::quantities::Milliseconds::new(0.5).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::CrossoverSplitter { settings } => {
                    refuses_field!(
                        CrossoverSplitter,
                        settings,
                        frequency,
                        crate::quantities::Hertz::new(19.0).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                    refuses(kind, SampleRate::new(4.0).unwrap(), "sample rate");
                }
                IrNodeKind::FrequencyShifter { settings } => {
                    refuses_field!(
                        FrequencyShifter,
                        settings,
                        shift,
                        crate::quantities::Hertz::new(1001.0).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::ModalResonator { settings } => {
                    refuses_field!(
                        ModalResonator,
                        settings,
                        base_note,
                        crate::quantities::MidiNote::new(20).unwrap()
                    );
                    refuses_field!(
                        ModalResonator,
                        settings,
                        modes,
                        crate::inserts::NodeVoiceCount::new(3)
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::BbdDelay { settings } => {
                    refuses_field!(
                        BbdDelay,
                        settings,
                        time,
                        crate::quantities::Seconds::new(0.005).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::ReverseGateReverb { settings } => {
                    refuses_field!(
                        ReverseGateReverb,
                        settings,
                        window,
                        crate::quantities::Milliseconds::new(1.0).unwrap()
                    );
                    refuses_field!(
                        ReverseGateReverb,
                        settings,
                        threshold,
                        crate::quantities::Decibels::new(-65.0).unwrap()
                    );
                    refuses_field!(
                        ReverseGateReverb,
                        settings,
                        gate_time,
                        crate::quantities::Milliseconds::new(5.0).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::GranularFx { settings } => {
                    refuses_field!(
                        GranularFx,
                        settings,
                        buffer,
                        crate::quantities::Seconds::new(5.0).unwrap()
                    );
                    refuses_field!(
                        GranularFx,
                        settings,
                        grain_size,
                        crate::quantities::Milliseconds::new(1.0).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                    refuses(kind, SampleRate::new(4.0).unwrap(), "sample rate");
                }
                IrNodeKind::ShimmerReverb { settings } => {
                    refuses_field!(
                        ShimmerReverb,
                        settings,
                        pre_delay,
                        crate::quantities::Seconds::new(1.0).unwrap()
                    );
                    refuses_field!(
                        ShimmerReverb,
                        settings,
                        pitch,
                        crate::quantities::Semitones::new(30.0).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                IrNodeKind::Vocoder { settings } => {
                    assert!(crate::quantities::Milliseconds::new(f32::NAN).is_err());
                    unit_checked += 1;
                    refuses_field!(
                        Vocoder,
                        settings,
                        window_size,
                        crate::quantities::Milliseconds::new(4.99).unwrap()
                    );
                    refuses_field!(
                        Vocoder,
                        settings,
                        window_size,
                        crate::quantities::Milliseconds::new(50.01).unwrap()
                    );
                    refuses(kind, high_rate, "sample rate");
                }
                _ => {}
            }
        }
        assert_eq!(checked + unit_checked, 69);
    }

    /// `P05-S001`, extended by `P05-S002`: every registry fact about a declared kind is the
    /// declaration's.
    ///
    /// Read back through the registry functions rather than from the constant, so this
    /// fails if any of them stops forwarding: the descriptor's kernel, ports, controls,
    /// in-place eligibility and note control, and both byte attributions, must be the
    /// declaration's own values, for every kind `declaration` knows. Mutation-verified by
    /// restating any one of them in the function's own arm — the scan in
    /// `tests/node_representation.rs` catches the form, and this catches a restated value
    /// that happens to differ.
    #[test]
    fn a_declared_kinds_registry_facts_derive_from_its_declaration() {
        let declared: Vec<IrNodeKind> = every_kind()
            .into_iter()
            .filter(|kind| declaration(*kind).is_some())
            .collect();
        assert_eq!(
            declared.len(),
            DECLARED.len(),
            "every kind but the output node is declared"
        );

        for kind in declared {
            let declared = declaration(kind).expect("filtered on it");
            let descriptor = descriptor(kind).expect("a declared kind has a descriptor");
            assert!(descriptor.kernel.is_same(declared.kernel), "{kind:?}");
            assert_eq!(
                descriptor.ports.iter().collect::<Vec<_>>(),
                declared.ports.to_vec(),
                "{kind:?}"
            );
            assert_eq!(
                descriptor.controls.iter().collect::<Vec<_>>(),
                declared.controls.to_vec(),
                "{kind:?}"
            );
            assert_eq!(descriptor.in_place_safe, declared.in_place_safe, "{kind:?}");
            assert_eq!(descriptor.note_control, declared.note_control, "{kind:?}");
            assert_eq!(
                ports(kind, ChannelLayout::Stereo),
                declared.ports.to_vec(),
                "{kind:?}: the public port set is the declaration's, for any stream"
            );
            assert_eq!(
                prepared_payload_bytes(kind),
                declared.prepared_bytes,
                "{kind:?}"
            );
            assert_eq!(state_payload_bytes(kind), declared.state_bytes, "{kind:?}");
            // The declaration's preparation builds **this** kind's record: a declaration
            // wired to another kind's `prepare_*` is refused rather than rendered.
            let rate = SampleRate::new(48_000.0).expect("a real rate");
            // The sampler prepares against a plan's sample table (ADR-0026), so every kind
            // is prepared against an IR holding one sample and a one-zone map naming it.
            let ir = if matches!(
                kind,
                IrNodeKind::Script { .. }
                    | IrNodeKind::AudioScript { .. }
                    | IrNodeKind::NoteScript { .. }
            ) {
                let mut identity = crate::script::ScriptIdentity::new(
                    NodeId::new(0),
                    crate::script::ScriptStateId::new(1),
                    crate::script::ProjectSeed::new(2),
                );
                let program = match kind {
                    IrNodeKind::AudioScript { .. } => {
                        identity.compile_audio("out = 1", rate, ChannelLayout::Mono, &[])
                    }
                    IrNodeKind::NoteScript { .. } => {
                        identity.compile_note("out.pitch = note_pitch", rate, &[])
                    }
                    _ => identity.compile_control("out = 1", rate, &[]),
                }
                .expect("program");
                crate::ir::GraphIr::builder()
                    .script(program, crate::ir::ExecutionScope::Global)
                    .build()
                    .expect("IR")
            } else {
                sampler_fixture()
            };
            let slots = [Some(crate::plan::SampleSlot::new(
                crate::plan::PlanId::FILL,
                0,
            ))];
            let mut sampler_maps = Vec::new();
            let mut context = PrepareContext {
                base_rate: rate,
                rate,
                ir: &ir,
                samples: &slots,
                plan: crate::plan::PlanId::FILL,
                tuning: None,
                sampler_maps: &mut sampler_maps,
                sampler_preparation: &mut crate::sample::preparation::NativeSamplerPreparation,
            };
            let prepared =
                prepare(NodeId::new(0), kind, &mut context).expect("a declared kind prepares");
            let matches_kind = matches!(
                (kind, &prepared),
                (IrNodeKind::Silence, PreparedNode::Silence)
                    | (
                        IrNodeKind::Script { .. }
                            | IrNodeKind::AudioScript { .. }
                            | IrNodeKind::NoteScript { .. },
                        PreparedNode::Script { .. }
                    )
                    | (IrNodeKind::Constant { .. }, PreparedNode::Constant { .. })
                    | (
                        IrNodeKind::ControlConstant { .. },
                        PreparedNode::ControlConstant { .. }
                    )
                    | (
                        IrNodeKind::TransportClock { .. },
                        PreparedNode::TransportClock { .. }
                    )
                    | (IrNodeKind::Impulse { .. }, PreparedNode::Impulse { .. })
                    | (IrNodeKind::Sine { .. }, PreparedNode::Sine { .. })
                    | (IrNodeKind::Saw { .. }, PreparedNode::Saw { .. })
                    | (IrNodeKind::Gain { .. }, PreparedNode::Gain { .. })
                    | (
                        IrNodeKind::VelocityScaler { .. },
                        PreparedNode::VelocityScaler { .. }
                    )
                    | (IrNodeKind::Channel { .. }, PreparedNode::Channel { .. })
                    | (IrNodeKind::Mix, PreparedNode::Mix)
                    | (IrNodeKind::MonoSum, PreparedNode::Mix)
                    | (IrNodeKind::ControlSum, PreparedNode::Mix)
                    | (IrNodeKind::Balance { .. }, PreparedNode::Balance { .. })
                    | (IrNodeKind::Trim { .. }, PreparedNode::Trim { .. })
                    | (
                        IrNodeKind::MasterGain { .. },
                        PreparedNode::MasterGain { .. }
                    )
                    | (IrNodeKind::Send { .. }, PreparedNode::Send { .. })
                    | (
                        IrNodeKind::PostFaderSend { .. },
                        PreparedNode::PostFaderSend { .. }
                    )
                    | (IrNodeKind::SoftClip, PreparedNode::SoftClip)
                    | (
                        IrNodeKind::Waveshaper { .. },
                        PreparedNode::Waveshaper { .. }
                    )
                    | (IrNodeKind::Phaser { .. }, PreparedNode::Phaser { .. })
                    | (IrNodeKind::Univibe { .. }, PreparedNode::Univibe { .. })
                    | (IrNodeKind::Flanger { .. }, PreparedNode::Flanger { .. })
                    | (
                        IrNodeKind::EnsembleChorus { .. },
                        PreparedNode::EnsembleChorus { .. }
                    )
                    | (
                        IrNodeKind::TransientShaper { .. },
                        PreparedNode::TransientShaper { .. }
                    )
                    | (
                        IrNodeKind::CrossoverSplitter { .. },
                        PreparedNode::CrossoverSplitter { .. }
                    )
                    | (
                        IrNodeKind::FrequencyShifter { .. },
                        PreparedNode::FrequencyShifter { .. }
                    )
                    | (
                        IrNodeKind::ModalResonator { .. },
                        PreparedNode::ModalResonator { .. }
                    )
                    | (IrNodeKind::BbdDelay { .. }, PreparedNode::BbdDelay { .. })
                    | (IrNodeKind::Reverb { .. }, PreparedNode::Reverb { .. })
                    | (IrNodeKind::Chorus { .. }, PreparedNode::Chorus { .. })
                    | (IrNodeKind::Eq { .. }, PreparedNode::Eq { .. })
                    | (IrNodeKind::Limiter { .. }, PreparedNode::Limiter { .. })
                    | (
                        IrNodeKind::ReverseGateReverb { .. },
                        PreparedNode::ReverseGateReverb { .. }
                    )
                    | (
                        IrNodeKind::GranularFx { .. },
                        PreparedNode::GranularFx { .. }
                    )
                    | (
                        IrNodeKind::ShimmerReverb { .. },
                        PreparedNode::ShimmerReverb { .. }
                    )
                    | (IrNodeKind::Convolver { .. }, PreparedNode::Convolver { .. })
                    | (
                        IrNodeKind::PhaseVocoder { .. },
                        PreparedNode::PhaseVocoder { .. }
                    )
                    | (
                        IrNodeKind::SpectralBlur { .. },
                        PreparedNode::SpectralBlur { .. }
                    )
                    | (IrNodeKind::Vocoder { .. }, PreparedNode::Vocoder { .. })
                    | (
                        IrNodeKind::BodyResonance { .. },
                        PreparedNode::BodyResonance { .. }
                    )
                    | (
                        IrNodeKind::VectorMixer { .. },
                        PreparedNode::VectorMixer { .. }
                    )
                    | (
                        IrNodeKind::LadderFilter { .. },
                        PreparedNode::LadderFilter { .. }
                    )
                    | (
                        IrNodeKind::FormantFilter { .. },
                        PreparedNode::FormantFilter { .. }
                    )
                    | (
                        IrNodeKind::DriftGenerator { .. },
                        PreparedNode::DriftGenerator { .. }
                    )
                    | (
                        IrNodeKind::SubOscillator { .. },
                        PreparedNode::SubOscillator { .. }
                    )
                    | (
                        IrNodeKind::AdditiveOsc { .. },
                        PreparedNode::AdditiveOsc { .. }
                    )
                    | (IrNodeKind::Noise { .. }, PreparedNode::Noise { .. })
                    | (IrNodeKind::Mixer { .. }, PreparedNode::Mixer { .. })
                    | (IrNodeKind::ControlMixer { .. }, PreparedNode::Mixer { .. })
                    | (
                        IrNodeKind::AudioInput { .. },
                        PreparedNode::AudioInput { .. }
                    )
                    | (IrNodeKind::Wavetable { .. }, PreparedNode::Wavetable { .. })
                    | (IrNodeKind::Mseg { .. }, PreparedNode::Mseg { .. })
                    | (IrNodeKind::AmFormant { .. }, PreparedNode::AmFormant { .. })
                    | (IrNodeKind::RingMod { .. }, PreparedNode::RingMod { .. })
                    | (
                        IrNodeKind::MechanicalNoise { .. },
                        PreparedNode::MechanicalNoise { .. }
                    )
                    | (
                        IrNodeKind::KineticModulator { .. },
                        PreparedNode::KineticModulator { .. }
                    )
                    | (IrNodeKind::Fooglers { .. }, PreparedNode::Fooglers { .. })
                    | (IrNodeKind::LaSynth { .. }, PreparedNode::LaSynth { .. })
                    | (IrNodeKind::PadSynth { .. }, PreparedNode::PadSynth { .. })
                    | (
                        IrNodeKind::ChaoticOsc { .. },
                        PreparedNode::ChaoticOsc { .. }
                    )
                    | (
                        IrNodeKind::MathOscillator { .. },
                        PreparedNode::MathOscillator { .. }
                    )
                    | (
                        IrNodeKind::BeatDetector { .. },
                        PreparedNode::BeatDetector { .. }
                    )
                    | (
                        IrNodeKind::PitchTracker { .. },
                        PreparedNode::PitchTracker { .. }
                    )
                    | (
                        IrNodeKind::KeyboardPanner { .. },
                        PreparedNode::KeyboardPanner { .. }
                    )
                    | (
                        IrNodeKind::FractalOsc { .. },
                        PreparedNode::FractalOsc { .. }
                    )
                    | (IrNodeKind::Euclidean { .. }, PreparedNode::Euclidean { .. })
                    | (
                        IrNodeKind::RandomGates { .. },
                        PreparedNode::RandomGates { .. }
                    )
                    | (
                        IrNodeKind::TuringMachine { .. },
                        PreparedNode::TuringMachine { .. }
                    )
                    | (
                        IrNodeKind::GranularOsc { .. },
                        PreparedNode::GranularOsc { .. }
                    )
                    | (
                        IrNodeKind::VocalTract { .. },
                        PreparedNode::VocalTract { .. }
                    )
                    | (
                        IrNodeKind::SpatialPanner { .. },
                        PreparedNode::SpatialPanner { .. }
                    )
                    | (IrNodeKind::Fof { .. }, PreparedNode::Fof { .. })
                    | (
                        IrNodeKind::VoiceSynth { .. },
                        PreparedNode::VoiceSynth { .. }
                    )
                    | (
                        IrNodeKind::SidOscillator { .. },
                        PreparedNode::SidOscillator { .. }
                    )
                    | (IrNodeKind::Oscillator { .. }, PreparedNode::Oscillator(_))
                    | (
                        IrNodeKind::MultimodeFilter { .. },
                        PreparedNode::MultimodeFilter(_),
                    )
                    | (
                        IrNodeKind::EnvelopeFollower { .. },
                        PreparedNode::EnvelopeFollower { .. }
                    )
                    | (IrNodeKind::MidSide { .. }, PreparedNode::MidSide { .. })
                    | (IrNodeKind::TiltEq { .. }, PreparedNode::TiltEq { .. })
                    | (IrNodeKind::HardClamp, PreparedNode::HardClamp)
                    | (
                        IrNodeKind::Distortion { .. },
                        PreparedNode::Distortion { .. }
                    )
                    | (
                        IrNodeKind::HardClipDistortion { .. },
                        PreparedNode::HardClipDistortion { .. }
                    )
                    | (
                        IrNodeKind::TubeDistortion { .. },
                        PreparedNode::TubeDistortion { .. }
                    )
                    | (
                        IrNodeKind::FoldbackDistortion { .. },
                        PreparedNode::FoldbackDistortion { .. }
                    )
                    | (
                        IrNodeKind::BitcrushDistortion { .. },
                        PreparedNode::BitcrushDistortion { .. }
                    )
                    | (
                        IrNodeKind::VariableDistortion { .. },
                        PreparedNode::VariableDistortion { .. }
                    )
                    | (IrNodeKind::Delay { .. }, PreparedNode::Delay { .. })
                    | (IrNodeKind::Latency { .. }, PreparedNode::Latency { .. })
                    | (
                        IrNodeKind::Compressor { .. },
                        PreparedNode::Compressor { .. }
                    )
                    | (IrNodeKind::FeedbackDelay, PreparedNode::FeedbackDelay)
                    | (IrNodeKind::Amplifier, PreparedNode::Amplifier)
                    | (
                        IrNodeKind::Monitor | IrNodeKind::StereoMonitor | IrNodeKind::StereoToMono,
                        PreparedNode::Copy
                    )
                    | (
                        IrNodeKind::VoiceAmplifier { .. },
                        PreparedNode::VoiceAmplifier { .. }
                    )
                    | (
                        IrNodeKind::VoiceOutput { .. },
                        PreparedNode::VoiceOutput { .. }
                    )
                    | (
                        IrNodeKind::StereoVelocityScaler { .. },
                        PreparedNode::VelocityScaler { .. }
                    )
                    | (IrNodeKind::Filter { .. }, PreparedNode::Filter { .. })
                    | (IrNodeKind::Envelope { .. }, PreparedNode::Envelope { .. })
                    | (
                        IrNodeKind::AuxEnvelope { .. },
                        PreparedNode::AuxEnvelope { .. }
                    )
                    | (IrNodeKind::Sampler { .. }, PreparedNode::Sampler { .. })
                    | (
                        IrNodeKind::NoteSampler { .. },
                        PreparedNode::NoteSampler { .. }
                    )
                    | (IrNodeKind::Lfo { .. }, PreparedNode::Lfo { .. })
                    | (
                        IrNodeKind::Controller { .. },
                        PreparedNode::Controller { .. }
                    )
                    | (IrNodeKind::NoteSource { .. }, PreparedNode::NoteSource)
            );
            assert!(matches_kind, "{kind:?} prepared as {prepared:?}");
            // The kind resolves to the identity its declaration states.
            assert_eq!(kind_id(kind), Some(declared.id), "{kind:?}");
            // And the kind's declaration is one discovery walks — by address, so a second
            // declaration with equal contents would not satisfy it.
            assert!(
                DECLARED
                    .iter()
                    .any(|listed| std::ptr::eq(*listed, declared)),
                "{kind:?}'s declaration is not in `DECLARED`, so it cannot be discovered"
            );
            // What each kind prepares and keeps, so a zero written where a layout belongs
            // — or a layout where nothing is kept — is caught by kind.
            let (prepares, keeps) = match kind {
                IrNodeKind::Saw { .. }
                | IrNodeKind::Sine { .. }
                | IrNodeKind::Envelope { .. }
                | IrNodeKind::AuxEnvelope { .. } => (true, true),
                IrNodeKind::Controller { .. }
                | IrNodeKind::Constant { .. }
                | IrNodeKind::ControlConstant { .. }
                | IrNodeKind::TransportClock { .. }
                | IrNodeKind::Impulse { .. }
                | IrNodeKind::Trim { .. }
                | IrNodeKind::MasterGain { .. }
                | IrNodeKind::Gain { .. }
                | IrNodeKind::VoiceAmplifier { .. }
                | IrNodeKind::VectorMixer { .. }
                | IrNodeKind::Waveshaper { .. }
                | IrNodeKind::Mixer { .. }
                | IrNodeKind::ControlMixer { .. }
                | IrNodeKind::AudioInput { .. }
                | IrNodeKind::MidSide { .. } => (true, false),
                IrNodeKind::VoiceOutput { .. }
                | IrNodeKind::Filter { .. }
                | IrNodeKind::VelocityScaler { .. }
                | IrNodeKind::StereoVelocityScaler { .. }
                | IrNodeKind::Channel { .. }
                | IrNodeKind::Send { .. }
                | IrNodeKind::PostFaderSend { .. }
                | IrNodeKind::Balance { .. }
                | IrNodeKind::Sampler { .. }
                | IrNodeKind::NoteSampler { .. }
                | IrNodeKind::Script { .. }
                | IrNodeKind::AudioScript { .. }
                | IrNodeKind::NoteScript { .. }
                | IrNodeKind::Lfo { .. }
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
                | IrNodeKind::BodyResonance { .. }
                | IrNodeKind::LadderFilter { .. }
                | IrNodeKind::FormantFilter { .. }
                | IrNodeKind::DriftGenerator { .. }
                | IrNodeKind::SubOscillator { .. }
                | IrNodeKind::AdditiveOsc { .. }
                | IrNodeKind::AmFormant { .. }
                | IrNodeKind::RingMod { .. }
                | IrNodeKind::Noise { .. }
                | IrNodeKind::Wavetable { .. }
                | IrNodeKind::Mseg { .. }
                | IrNodeKind::MechanicalNoise { .. }
                | IrNodeKind::KineticModulator { .. }
                | IrNodeKind::Fooglers { .. }
                | IrNodeKind::PadSynth { .. }
                | IrNodeKind::ChaoticOsc { .. }
                | IrNodeKind::MathOscillator { .. }
                | IrNodeKind::BeatDetector { .. }
                | IrNodeKind::PitchTracker { .. }
                | IrNodeKind::KeyboardPanner { .. }
                | IrNodeKind::FractalOsc { .. }
                | IrNodeKind::Euclidean { .. }
                | IrNodeKind::RandomGates { .. }
                | IrNodeKind::TuringMachine { .. }
                | IrNodeKind::GranularOsc { .. }
                | IrNodeKind::VocalTract { .. }
                | IrNodeKind::SpatialPanner { .. }
                | IrNodeKind::Fof { .. }
                | IrNodeKind::VoiceSynth { .. }
                | IrNodeKind::SidOscillator { .. }
                | IrNodeKind::Oscillator { .. }
                | IrNodeKind::MultimodeFilter { .. }
                | IrNodeKind::LaSynth { .. }
                | IrNodeKind::EnvelopeFollower { .. }
                | IrNodeKind::Phaser { .. }
                | IrNodeKind::Univibe { .. }
                | IrNodeKind::Flanger { .. }
                | IrNodeKind::EnsembleChorus { .. }
                | IrNodeKind::TiltEq { .. }
                | IrNodeKind::Distortion { .. }
                | IrNodeKind::HardClipDistortion { .. }
                | IrNodeKind::TubeDistortion { .. }
                | IrNodeKind::FoldbackDistortion { .. }
                | IrNodeKind::BitcrushDistortion { .. }
                | IrNodeKind::VariableDistortion { .. }
                | IrNodeKind::Delay { .. }
                | IrNodeKind::Compressor { .. }
                | IrNodeKind::Latency { .. } => (true, true),
                IrNodeKind::NoteSource { .. }
                | IrNodeKind::Silence
                | IrNodeKind::Amplifier
                | IrNodeKind::Mix
                | IrNodeKind::MonoSum
                | IrNodeKind::ControlSum
                | IrNodeKind::SoftClip
                | IrNodeKind::HardClamp
                | IrNodeKind::FeedbackDelay
                | IrNodeKind::StereoMonitor
                | IrNodeKind::StereoToMono
                | IrNodeKind::Monitor => (false, false),
                other => panic!("{other:?} is declared but this test does not know its shape"),
            };
            assert_eq!(
                (declared.prepared_bytes > 0, declared.state_bytes > 0),
                (prepares, keeps),
                "{kind:?}"
            );
            // ADR-0005 clause 5's first condition, per kind: the three kinds that take an
            // input each compute an output sample from that sample and their own state, so
            // writing over the input changes nothing; a source has no input to overwrite.
            // Flipping the flag is behaviour-preserving — the arena simply allocates — so
            // nothing else notices, and this is what holds the declaration to the fact.
            assert_eq!(
                declared.in_place_safe,
                matches!(
                    kind,
                    IrNodeKind::Amplifier
                        | IrNodeKind::VoiceAmplifier { .. }
                        | IrNodeKind::VoiceOutput { .. }
                        | IrNodeKind::StereoVelocityScaler { .. }
                        | IrNodeKind::StereoMonitor
                        | IrNodeKind::Monitor
                        | IrNodeKind::Gain { .. }
                        | IrNodeKind::VelocityScaler { .. }
                        | IrNodeKind::Channel { .. }
                        | IrNodeKind::Mix
                        | IrNodeKind::MonoSum
                        | IrNodeKind::ControlSum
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
                        | IrNodeKind::Latency { .. }
                        | IrNodeKind::Filter { .. }
                ),
                "{kind:?}"
            );
        }

        // And each declaration says what its kind is. The sawtooth is a pitched source: its
        // frequency is a sample-positioned pitch destination and no note plays it directly.
        assert!(
            SAW.controls
                .iter()
                .any(|c| c.magnitude == Some(NoteMagnitude::Pitch) && c.rate == ControlRate::Sample)
                && SAW.note_control.is_none()
        );
        // The envelope is the played node: its gate is the note control, sample-positioned,
        // and its velocity is the velocity destination, also sample-positioned.
        let gate = ENVELOPE
            .controls
            .iter()
            .find(|c| Some(c.control) == ENVELOPE.note_control)
            .expect("the note control is one of the declared controls");
        assert_eq!(gate.rate, ControlRate::Sample);
        assert!(
            ENVELOPE
                .controls
                .iter()
                .any(|c| c.magnitude == Some(NoteMagnitude::Velocity)
                    && c.rate == ControlRate::Sample)
        );
    }

    #[test]
    fn only_the_monitor_declares_a_tap_and_a_tap_names_an_output_port() {
        // `SOUND-INV-022`: a declaration is the only source of tap capability, and a tap
        // names a signal point — one of the kind's **output** ports. Every kind but the
        // monitor declares none; the monitor declares exactly one, on its output, carrying
        // audio; and discovery presents the same taps the declaration holds.
        for declared in DECLARED {
            for tap in declared.taps {
                // Port identities are per direction, so the tap's port is looked up among
                // the outputs: a kind with no output of that identity has no such tap.
                assert!(
                    declared.ports.iter().any(|port| {
                        port.direction() == PortDirection::Output && port.id() == tap.port
                    }),
                    "{}'s tap names no output port of its own",
                    declared.name
                );
            }
            let expected = if matches!(
                declared.id,
                NodeKindId::Monitor
                    | NodeKindId::StereoMonitor
                    | NodeKindId::Channel
                    | NodeKindId::VoiceOutput
            ) {
                1
            } else {
                0
            };
            assert_eq!(
                declared.taps.len(),
                expected,
                "{} declares {} taps",
                declared.name,
                declared.taps.len()
            );
        }
        assert_eq!(MONITOR.taps[0].data, TapData::Audio);
        for entry in catalog() {
            let declared = DECLARED
                .iter()
                .find(|declared| declared.id == entry.id)
                .expect("every catalog entry is declared");
            assert_eq!(entry.taps.len(), declared.taps.len(), "{}", entry.name);
            for (presented, spec) in entry.taps.iter().zip(declared.taps) {
                assert_eq!(presented.port, spec.port, "{}", entry.name);
                assert_eq!(presented.data, spec.data, "{}", entry.name);
            }
        }
    }

    #[test]
    fn a_declared_control_pairs_its_law_with_its_unit() {
        // `SOUND-INV-023`: one law per parameter, and a law whose arithmetic reads the
        // base in a unit the parameter is not stated in — a semitone offset on a level, a
        // decibel offset on a gate — is a declaration error this holds against every kind.
        // The pairing is the record's: a frequency is semitone-additive, a linear
        // amplitude decibel-additive, a level normalized-additive, and a gate thresholded
        // because the envelope explicitly supports it. A kind declaring a control in a
        // fifth unit extends this table, not the exemptions.
        for declared in DECLARED {
            for spec in declared.controls {
                let expected = match spec.default.unit() {
                    ParameterUnit::ScriptScalar(_) => ModulationLaw::PhysicalLinearAdditive,
                    ParameterUnit::Hertz => ModulationLaw::SemitoneAdditive,
                    ParameterUnit::LinearAmplitude => ModulationLaw::DecibelAdditive,
                    ParameterUnit::LinearGain => ModulationLaw::PhysicalLinearAdditive,
                    ParameterUnit::NormalizedValue => ModulationLaw::NormalizedAdditive,
                    ParameterUnit::BipolarValue => ModulationLaw::BipolarAdditive,
                    ParameterUnit::Gate => ModulationLaw::ThresholdedBoolean,
                    ParameterUnit::QualityFactor
                    | ParameterUnit::Seconds
                    | ParameterUnit::DelayTime => ModulationLaw::PhysicalLinearAdditive,
                    ParameterUnit::DelayFeedback => ModulationLaw::NormalizedAdditive,
                };
                assert_eq!(
                    spec.law,
                    expected,
                    "{}'s {} is a {:?} parameter under {:?}",
                    declared.name,
                    spec.name,
                    spec.default.unit(),
                    spec.law
                );
            }
        }

        // `SOUND-INV-024`: the policy is `None` for a gate and for every sample-positioned
        // destination, whose timing `SOUND-INV-016` owns — a smoothed gate or pitch would
        // land somewhere other than its render position.
        for declared in DECLARED {
            for spec in declared.controls {
                let sample_positioned = matches!(spec.rate, ControlRate::Sample)
                    || matches!(spec.default.unit(), ParameterUnit::Gate);
                assert!(
                    !sample_positioned || spec.smoothing == Smoothing::None,
                    "{}'s {} is sample-positioned and declares smoothing",
                    declared.name,
                    spec.name
                );
            }
        }

        // And every note destination admits a write: a gate is an override-layer write and a
        // magnitude is one too, so a not-modulatable control can be neither. The compiler
        // refuses a plan whose declaration breaks this; this is what keeps that unreachable.
        for declared in DECLARED {
            for spec in declared.controls {
                let destination =
                    spec.magnitude.is_some() || declared.note_control == Some(spec.control);
                assert!(
                    !destination || spec.law.admits_writes(),
                    "{}'s {} is a note destination that admits no write",
                    declared.name,
                    spec.name
                );
            }
        }
    }

    #[test]
    fn prepare_compressor_rejects_mismatched_kind_and_declarations_match_phase2() {
        let ir = crate::ir::GraphIr::builder()
            .node(
                NodeId::new(1),
                IrNodeKind::Output,
                crate::ir::ExecutionScope::Global,
            )
            .build()
            .expect("empty output graph");
        let mut sampler_maps = Vec::new();
        let mut sampler_preparation = crate::sample::preparation::NativeSamplerPreparation;
        let mut ctx = PrepareContext {
            base_rate: SampleRate::DVD_QUALITY,
            rate: SampleRate::DVD_QUALITY,
            ir: &ir,
            samples: &[],
            plan: crate::plan::PlanId::FILL,
            tuning: None,
            sampler_maps: &mut sampler_maps,
            sampler_preparation: &mut sampler_preparation,
        };
        let err = prepare_compressor(NodeId::new(9), IrNodeKind::Silence, &mut ctx)
            .expect_err("prepare_compressor must reject a mismatched IrNodeKind");
        assert!(matches!(
            err,
            CompileError::DeclaredForAnotherKind { node } if node == NodeId::new(9)
        ));
        assert!(
            NOISE.controls.is_empty(),
            "NOISE must not declare unused controls"
        );
        assert!(
            SPECTRAL_BLUR.controls.iter().any(|spec| {
                spec.parameter == crate::ir::parameters::SPECTRAL_BLUR_FREEZE
                    && spec.rate == ControlRate::Quantum
                    && spec.smoothing == Smoothing::None
                    && spec.law == ModulationLaw::ThresholdedBoolean
            }),
            "SPECTRAL_BLUR must declare quantum-rate freeze control"
        );
        assert!(
            GRANULAR_FX.controls.iter().any(|spec| {
                spec.parameter == crate::ir::parameters::GRANULAR_FX_FREEZE
                    && spec.rate == ControlRate::Quantum
                    && spec.smoothing == Smoothing::None
                    && spec.law == ModulationLaw::ThresholdedBoolean
            }),
            "GRANULAR_FX must declare quantum-rate freeze control"
        );
    }

    #[test]
    fn all_stateful_voice_and_insert_kernels_survive_nonfinite_and_extreme_inputs() {
        use crate::time::{QuantumOffset, QuantumTimeline};
        use kernels::{InputBuffer, MAX_INPUTS, NodeIo, NodeState, TimedControl};

        let rate = SampleRate::DVD_QUALITY;
        let ir = crate::ir::GraphIr::builder()
            .node(
                NodeId::new(1),
                IrNodeKind::Output,
                crate::ir::ExecutionScope::Global,
            )
            .build()
            .expect("minimal IR");

        let mut cases: Vec<(&'static str, IrNodeKind, ChannelLayout, bool)> = Vec::new();
        for mut kind in every_kind() {
            // Force 100% wet (`mix = FULL`) on every mix-bearing kernel so recovery cannot be
            // masked by dry passthrough if stateful wet processing latches after a fault.
            let (name, layout, require_recovery) = match &mut kind {
                IrNodeKind::Filter { .. } => ("Filter", ChannelLayout::Mono, true),
                IrNodeKind::LadderFilter { .. } => ("LadderFilter", ChannelLayout::Mono, true),
                IrNodeKind::BodyResonance { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("BodyResonance", ChannelLayout::Mono, true)
                }
                IrNodeKind::FormantFilter { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("FormantFilter", ChannelLayout::Mono, true)
                }
                IrNodeKind::EnvelopeFollower { .. } => {
                    ("EnvelopeFollower", ChannelLayout::Mono, true)
                }
                IrNodeKind::Fooglers { .. } => ("Fooglers", ChannelLayout::Mono, true),
                IrNodeKind::BeatDetector { .. } => ("BeatDetector", ChannelLayout::Mono, true),
                IrNodeKind::PitchTracker { .. } => ("PitchTracker", ChannelLayout::Mono, false),
                IrNodeKind::SpatialPanner { .. } => ("SpatialPanner", ChannelLayout::Mono, true),
                IrNodeKind::Distortion { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("Distortion", ChannelLayout::Stereo, true)
                }
                IrNodeKind::HardClipDistortion { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("HardClipDistortion", ChannelLayout::Stereo, true)
                }
                IrNodeKind::TubeDistortion { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("TubeDistortion", ChannelLayout::Stereo, true)
                }
                IrNodeKind::FoldbackDistortion { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("FoldbackDistortion", ChannelLayout::Stereo, true)
                }
                IrNodeKind::BitcrushDistortion { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("BitcrushDistortion", ChannelLayout::Stereo, true)
                }
                IrNodeKind::VariableDistortion { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("VariableDistortion", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Delay { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("Delay", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Reverb { settings } => {
                    settings.pre_delay = Seconds::ZERO;
                    settings.mix = NormalizedValue::FULL;
                    ("Reverb", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Eq { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Eq", ChannelLayout::Stereo, true)
                }
                IrNodeKind::TransientShaper { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("TransientShaper", ChannelLayout::Stereo, true)
                }
                IrNodeKind::CrossoverSplitter { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("CrossoverSplitter", ChannelLayout::Stereo, true)
                }
                IrNodeKind::FrequencyShifter { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("FrequencyShifter", ChannelLayout::Stereo, true)
                }
                IrNodeKind::ModalResonator { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("ModalResonator", ChannelLayout::Stereo, true)
                }
                IrNodeKind::BbdDelay { settings } => {
                    settings.time = Seconds::new(0.01).unwrap();
                    settings.mix = NormalizedValue::FULL;
                    ("BbdDelay", ChannelLayout::Stereo, true)
                }
                IrNodeKind::ShimmerReverb { settings } => {
                    settings.pre_delay = Seconds::ZERO;
                    settings.mix = NormalizedValue::FULL;
                    ("ShimmerReverb", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Vocoder { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Vocoder", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Phaser { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Phaser", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Univibe { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Univibe", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Flanger { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Flanger", ChannelLayout::Stereo, true)
                }
                IrNodeKind::EnsembleChorus { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("EnsembleChorus", ChannelLayout::Stereo, true)
                }
                IrNodeKind::TiltEq { mix, .. } => {
                    *mix = NormalizedValue::FULL;
                    ("TiltEq", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Compressor { .. } => ("Compressor", ChannelLayout::Stereo, true),
                IrNodeKind::Convolver { settings } => {
                    settings.pre_delay = crate::quantities::Milliseconds::ZERO;
                    settings.mix = NormalizedValue::FULL;
                    ("Convolver", ChannelLayout::Stereo, true)
                }
                IrNodeKind::SpectralBlur { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("SpectralBlur", ChannelLayout::Stereo, true)
                }
                IrNodeKind::PhaseVocoder { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("PhaseVocoder", ChannelLayout::Stereo, true)
                }
                IrNodeKind::GranularFx { settings } => {
                    settings.position = NormalizedValue::ZERO;
                    settings.mix = NormalizedValue::FULL;
                    ("GranularFx", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Waveshaper { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Waveshaper", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Limiter { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Limiter", ChannelLayout::Stereo, true)
                }
                IrNodeKind::Chorus { settings } => {
                    settings.mix = NormalizedValue::FULL;
                    ("Chorus", ChannelLayout::Stereo, true)
                }
                IrNodeKind::ReverseGateReverb { settings } => {
                    settings.window = crate::quantities::Milliseconds::new(100.0).unwrap();
                    settings.trigger = crate::inserts::ReverseGateTrigger::Threshold;
                    settings.threshold = crate::quantities::Decibels::new(-40.0).unwrap();
                    settings.mix = NormalizedValue::FULL;
                    ("ReverseGateReverb", ChannelLayout::Stereo, true)
                }
                _ => continue,
            };
            cases.push((name, kind, layout, require_recovery));
        }
        assert!(
            cases.len() >= 38,
            "expected all 25+ stateful voice/insert kernels plus distortion modes"
        );

        let frames = 64;
        for (name, kind, layout, require_recovery) in cases {
            let channels = layout.channels();
            let sample_len = frames * channels;
            let mut sampler_maps = Vec::new();
            let mut sampler_preparation = crate::sample::preparation::NativeSamplerPreparation;
            let mut ctx = PrepareContext {
                base_rate: rate,
                rate,
                ir: &ir,
                samples: &[],
                plan: crate::plan::PlanId::FILL,
                tuning: None,
                sampler_maps: &mut sampler_maps,
                sampler_preparation: &mut sampler_preparation,
            };
            let prepared = prepare(NodeId::new(1), kind, &mut ctx)
                .unwrap_or_else(|e| panic!("prepare {name}: {e:?}"));
            let kernel = declaration(kind)
                .unwrap_or_else(|| panic!("declaration {name}"))
                .kernel;

            for fault in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, 1e35_f32] {
                let mut state = NodeState::initial(&prepared);
                let mut history = vec![0.0_f32; kernels::history_frames(&prepared) * channels];
                assert!(initialize_history(&prepared, &mut history));

                let mut recovered_nonzero = false;
                let blocks = if matches!(name, "ReverseGateReverb" | "ShimmerReverb") {
                    100
                } else {
                    48
                };
                for block in 0..blocks {
                    let mut in0 = vec![0.0_f32; sample_len];
                    let mut in1 = vec![0.0_f32; sample_len];
                    for f in 0..frames {
                        let t = (block * frames + f) as f32 / rate.as_f32();
                        let s0 = (t * std::f32::consts::TAU * 440.0).sin() * 0.5;
                        let s1 = (t * std::f32::consts::TAU * 220.0).sin() * 0.4;
                        for ch in 0..channels {
                            in0[f * channels + ch] = s0;
                            in1[f * channels + ch] = s1;
                        }
                    }
                    if block == 4 {
                        for ch in 0..channels {
                            in0[7 * channels + ch] = fault;
                            in1[7 * channels + ch] = fault;
                        }
                    }
                    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
                    inputs[0] = InputBuffer::Patched(&in0);
                    inputs[1] = InputBuffer::Patched(&in1);

                    let mut out = vec![0.0_f32; sample_len];
                    let mut aux0 = vec![0.0_f32; sample_len];
                    let mut aux1 = vec![0.0_f32; sample_len];
                    let mut aux2 = vec![0.0_f32; sample_len];
                    let controls = if block == 0 {
                        vec![
                            TimedControl::parameter(
                                QuantumOffset::ZERO,
                                kernels::SAMPLER_PITCH,
                                crate::quantities::ParameterValue::new(440.0).unwrap(),
                            ),
                            TimedControl::parameter(
                                QuantumOffset::ZERO,
                                kernels::SAMPLER_TRIGGER,
                                crate::quantities::ParameterValue::ONE,
                            ),
                        ]
                    } else {
                        Vec::new()
                    };
                    kernel.run(
                        &prepared,
                        &mut state,
                        &mut NodeIo {
                            assignments: Default::default(),
                            auxiliary: [Some(&mut aux0), Some(&mut aux1), Some(&mut aux2)],
                            out: &mut out,
                            inputs,
                            channels: layout,
                            history: &mut history,
                            timeline: QuantumTimeline::linear(None),
                            controls: &controls,
                            ramps: &[],
                            samples: &[],
                            scripts: Default::default(),
                            sampler_maps: Default::default(),
                        },
                    );
                    assert!(
                        out.iter().all(|v| v.is_finite()),
                        "{name} produced non-finite primary output after fault={fault:?} at block {block}"
                    );
                    assert!(
                        aux0.iter().all(|v| v.is_finite())
                            && aux1.iter().all(|v| v.is_finite())
                            && aux2.iter().all(|v| v.is_finite()),
                        "{name} produced non-finite auxiliary output after fault={fault:?} at block {block}"
                    );
                    assert!(
                        history.iter().all(|v| v.is_finite()),
                        "{name} retained non-finite history after fault={fault:?} at block {block}"
                    );
                    if block >= 8 {
                        recovered_nonzero |= out.iter().any(|v| v.abs() > 1e-6)
                            || aux0.iter().any(|v| v.abs() > 1e-6);
                    }
                }
                if require_recovery {
                    assert!(
                        recovered_nonzero,
                        "{name} failed to produce finite non-zero recovery after fault={fault:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn spatial_panner_snaps_all_smoothers_on_cold_start_and_reset() {
        use crate::controller::BipolarValue;
        use crate::quantities::ParameterValue;
        use crate::time::{QuantumOffset, QuantumTimeline};
        use crate::voice::SpatialPannerSettings;
        use kernels::{InputBuffer, MAX_INPUTS, NodeIo, NodeState, TimedControl};

        let rate = SampleRate::DVD_QUALITY;
        let silent_settings = SpatialPannerSettings {
            x: BipolarValue::new(1.0).unwrap(),
            y: BipolarValue::CENTER,
            z: BipolarValue::CENTER,
            diffusion: NormalizedValue::new(0.5).unwrap(),
            er_level: NormalizedValue::ZERO,
            direct_level: NormalizedValue::ZERO,
            absorption: NormalizedValue::new(0.3).unwrap(),
            air_absorption: NormalizedValue::new(0.1).unwrap(),
            distance: NormalizedValue::FULL,
        };
        let node = PreparedNode::SpatialPanner {
            settings: silent_settings,
            rate,
        };
        let mut state = NodeState::initial(&node);
        let mut history = vec![0.0_f32; kernels::history_frames(&node)];
        assert!(initialize_history(&node, &mut history));

        let mut impulse = [0.0_f32; 64];
        impulse[0] = 1.0;
        let zeros = [0.0_f32; 64];
        for block in 0..32 {
            let mut out = [0.0_f32; 64];
            let mut left = [0.0_f32; 64];
            let mut right = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(if block == 0 { &impulse } else { &zeros });
            kernels::SPATIAL_PANNER.run(
                &node,
                &mut state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut left), Some(&mut right), None],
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
                },
            );
            assert!(
                out.iter().all(|&v| v == 0.0)
                    && left.iter().all(|&v| v == 0.0)
                    && right.iter().all(|&v| v == 0.0),
                "SpatialPanner with er_level=0 and direct_level=0 leaked audio at block {block}"
            );
        }

        let direct_settings = SpatialPannerSettings {
            er_level: NormalizedValue::ZERO,
            direct_level: NormalizedValue::FULL,
            x: BipolarValue::new(1.0).unwrap(),
            distance: NormalizedValue::FULL,
            ..silent_settings
        };
        let node_direct = PreparedNode::SpatialPanner {
            settings: direct_settings,
            rate,
        };
        let run_blocks =
            |mut st: NodeState, mut hist: Vec<f32>, reset_first: bool| -> (Vec<f32>, Vec<f32>) {
                let mut all_l = Vec::new();
                let mut all_r = Vec::new();
                for block in 0..8 {
                    let mut out = [0.0_f32; 64];
                    let mut right = [0.0_f32; 64];
                    let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
                    inputs[0] = InputBuffer::Patched(if block == 0 { &impulse } else { &zeros });
                    let reset_ev = [TimedControl::parameter(
                        QuantumOffset::ZERO,
                        kernels::ControlIndex::RESET,
                        ParameterValue::ONE,
                    )];
                    kernels::SPATIAL_PANNER.run(
                        &node_direct,
                        &mut st,
                        &mut NodeIo {
                            assignments: Default::default(),
                            auxiliary: [Some(&mut right), None, None],
                            out: &mut out,
                            inputs,
                            channels: ChannelLayout::Mono,
                            history: &mut hist,
                            timeline: QuantumTimeline::linear(None),
                            controls: if reset_first && block == 0 {
                                &reset_ev
                            } else {
                                &[]
                            },
                            ramps: &[],
                            samples: &[],
                            scripts: Default::default(),
                            sampler_maps: Default::default(),
                        },
                    );
                    all_l.extend_from_slice(&out);
                    all_r.extend_from_slice(&right);
                }
                (all_l, all_r)
            };

        let cold_state = NodeState::initial(&node_direct);
        let mut cold_hist = vec![0.0_f32; kernels::history_frames(&node_direct)];
        assert!(initialize_history(&node_direct, &mut cold_hist));
        let (cold_l, cold_r) = run_blocks(cold_state, cold_hist, false);

        let mut warm_state = NodeState::initial(&node_direct);
        let mut warm_hist = vec![0.0_f32; kernels::history_frames(&node_direct)];
        assert!(initialize_history(&node_direct, &mut warm_hist));
        let loud = [0.7_f32; 64];
        let cv_left = [-1.0_f32; 64];
        for _ in 0..8 {
            let mut out = [0.0_f32; 64];
            let mut left = [0.0_f32; 64];
            let mut right = [0.0_f32; 64];
            let mut inputs = [InputBuffer::Unpatched; MAX_INPUTS];
            inputs[0] = InputBuffer::Patched(&loud);
            inputs[1] = InputBuffer::Patched(&cv_left);
            kernels::SPATIAL_PANNER.run(
                &node_direct,
                &mut warm_state,
                &mut NodeIo {
                    assignments: Default::default(),
                    auxiliary: [Some(&mut left), Some(&mut right), None],
                    out: &mut out,
                    inputs,
                    channels: ChannelLayout::Mono,
                    history: &mut warm_hist,
                    timeline: QuantumTimeline::linear(None),
                    controls: &[],
                    ramps: &[],
                    samples: &[],
                    scripts: Default::default(),
                    sampler_maps: Default::default(),
                },
            );
        }
        let (reset_l, reset_r) = run_blocks(warm_state, warm_hist, true);
        assert_eq!(cold_l, reset_l, "post-RESET left must match cold start");
        assert_eq!(cold_r, reset_r, "post-RESET right must match cold start");
        let energy_l: f32 = cold_l.iter().map(|v| v * v).sum();
        let energy_r: f32 = cold_r.iter().map(|v| v * v).sum();
        assert!(
            energy_r > energy_l * 1.5,
            "hard-right SpatialPanner must pan immediately (L={energy_l}, R={energy_r})"
        );
    }

    #[test]
    fn voice_synth_updates_block_norm_on_mid_quantum_vowel_cv() {
        use crate::quantities::ParameterValue;
        use crate::time::{QuantumOffset, QuantumTimeline};
        use crate::voice::VoiceSynthSettings;
        use kernels::{InputBuffer, MAX_INPUTS, NodeIo, NodeState, TimedControl};

        let rate = SampleRate::DVD_QUALITY;
        let settings = VoiceSynthSettings {
            vowel: NormalizedValue::ZERO,
            formant_shift: NormalizedValue::new(0.5).unwrap(),
            open_quotient: NormalizedValue::new(0.5).unwrap(),
            tilt: NormalizedValue::new(0.5).unwrap(),
            breathiness: NormalizedValue::ZERO,
            vibrato_rate: crate::quantities::Hertz::new(5.0).unwrap(),
            vibrato_depth: crate::quantities::PitchCents::ZERO,
            unison_voices: NormalizedValue::ZERO,
            unison_detune: crate::quantities::PitchCents::ZERO,
            unison_spread: NormalizedValue::ZERO,
            level: NormalizedValue::FULL,
        };
        let node = PreparedNode::VoiceSynth {
            settings,
            rate,
            glide: crate::voice::PreparedPitchGlide::SNAP,
        };
        let trigger = [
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

        // Single 64-frame quantum where vowel_cv steps from 0.0 -> 1.0 at frame 32.
        let mut state_a = NodeState::initial(&node);
        let mut hist_a = vec![0.0_f32; kernels::history_frames(&node)];
        assert!(initialize_history(&node, &mut hist_a));
        let mut cv_step = [0.0_f32; 64];
        cv_step[32..].fill(1.0);
        let mut out_a = [0.0_f32; 64];
        let mut inputs_a = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs_a[1] = InputBuffer::Patched(&cv_step);
        kernels::VOICE_SYNTH.run(
            &node,
            &mut state_a,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out_a,
                inputs: inputs_a,
                channels: ChannelLayout::Mono,
                history: &mut hist_a,
                timeline: QuantumTimeline::linear(None),
                controls: &trigger,
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );

        // Split one frame AFTER the CV transition (0..33 and 33..64): at frame 32 block 0
        // updates `state.vowel` to 0.5, so block 1 enters `block_start` with `state.vowel == 0.5`
        // and computes the exact target `block_norm`. On the old implementation (which left
        // `block_norm` stale after frame 32 in the unsplit quantum), frames 33..64 diverge.
        let mut state_b = NodeState::initial(&node);
        let mut hist_b = vec![0.0_f32; kernels::history_frames(&node)];
        assert!(initialize_history(&node, &mut hist_b));
        let mut out_b0 = [0.0_f32; 33];
        let mut out_b1 = [0.0_f32; 31];
        let mut inputs_b0 = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs_b0[1] = InputBuffer::Patched(&cv_step[..33]);
        kernels::VOICE_SYNTH.run(
            &node,
            &mut state_b,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out_b0,
                inputs: inputs_b0,
                channels: ChannelLayout::Mono,
                history: &mut hist_b,
                timeline: QuantumTimeline::linear(None),
                controls: &trigger,
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );
        let mut inputs_b1 = [InputBuffer::Unpatched; MAX_INPUTS];
        inputs_b1[1] = InputBuffer::Patched(&cv_step[33..]);
        kernels::VOICE_SYNTH.run(
            &node,
            &mut state_b,
            &mut NodeIo {
                assignments: Default::default(),
                auxiliary: [None, None, None],
                out: &mut out_b1,
                inputs: inputs_b1,
                channels: ChannelLayout::Mono,
                history: &mut hist_b,
                timeline: QuantumTimeline::linear(None),
                controls: &[],
                ramps: &[],
                samples: &[],
                scripts: Default::default(),
                sampler_maps: Default::default(),
            },
        );

        assert!(out_a[33..].iter().any(|v| v.abs() > 1e-4));
        assert_eq!(
            &out_a[33..],
            &out_b1[..],
            "VoiceSynth mid-quantum vowel_cv must update block_norm immediately"
        );
    }

    #[test]
    fn voice_amplifier_kernel_reads_in_place_cv_with_stereo_inlets() {
        let prepared = PreparedNode::VoiceAmplifier {
            level: crate::quantities::Amplitude::UNITY,
            pan: crate::controller::BipolarValue::ZERO,
            left: 1.0,
            right: 1.0,
            cv_bipolar: false,
        };
        let mut state = kernels::NodeState::Stateless;
        let in_l = [0.8_f32; 4];
        let in_r = [0.2_f32; 4];
        // Preload `out` with CV = 0.5 and pass `InputBuffer::InPlace` on `AMPLIFIER_CONTROL`
        // to prove the kernel reads CV before overwriting `out` with `(l + r) * 0.5`.
        let mut out = [0.5_f32; 4];
        let mut out_l = [0.0_f32; 4];
        let mut out_r = [0.0_f32; 4];
        let mut hist = [];
        let mut inputs = [kernels::InputBuffer::Unpatched; kernels::MAX_INPUTS];
        inputs[usize::from(AMPLIFIER_CONTROL.as_raw())] = kernels::InputBuffer::InPlace;
        inputs[usize::from(AMPLIFIER_IN_L.as_raw())] = kernels::InputBuffer::Patched(&in_l);
        inputs[usize::from(AMPLIFIER_IN_R.as_raw())] = kernels::InputBuffer::Patched(&in_r);
        let mut io = kernels::NodeIo {
            assignments: Default::default(),
            auxiliary: [Some(&mut out_l), Some(&mut out_r), None],
            out: &mut out,
            inputs,
            channels: ChannelLayout::Mono,
            history: &mut hist,
            timeline: crate::time::QuantumTimeline::linear(None),
            controls: &[],
            ramps: &[],
            samples: &[],
            scripts: Default::default(),
            sampler_maps: Default::default(),
        };
        kernels::voice_amplifier(&prepared, &mut state, &mut io);
        for frame in 0..4 {
            assert!((out_l[frame] - 0.4).abs() < 1e-6);
            assert!((out_r[frame] - 0.1).abs() < 1e-6);
            assert!((out[frame] - 0.25).abs() < 1e-6);
        }
    }
}
