//! Lowering one instrument's voice patch into a V2 graph.
//!
//! # What the mapping is, and where each half of it comes from
//!
//! Native counterparts preserve the declared V1 laws within the bounded catalog.
//! Resonance lowers as `Q = 1 / (2 - 2 * res)` after V1's own clamp (EVD-0013).
//! P08-S007 carries the amplifier's mono pan stage and the terminating stereo
//! gain, pan and limiter explicitly, before velocity and voice summation.
//!
//! # Why an unmapped parameter is a diagnostic rather than a default
//!
//! Every saved parameter is either consumed by the mapping or reported. A parameter that V2
//! has no home for is only harmless when the project leaves it at the value that makes it do
//! nothing, so the check is against that neutral value rather than against the key: a filter
//! whose `env_amt` is zero is fully represented, and one whose `env_amt` is `0.5` is not.
//! Silently dropping the second is the "accepting and silently ignoring" that `PROCESS.md`'s
//! phase-exit rule forbids.
//!
//! A key the mapping does not read at all is reported unconditionally. An earlier revision
//! read only the keys the corpus fixture happens to carry, so a filter `model`, a `drive` or
//! an envelope curve vanished while the lowering still reported success. Each kind now
//! declares the keys it consumes, and everything else in the saved map raises a diagnostic
//! naming that parameter.
//!
//! # Why the defaults and clamps are asked for rather than written down
//!
//! A saved parameter map is `serde`-defaulted, so a project may omit a key that V1 then
//! supplies from the module's own default; and V1 clamps most values into a declared range
//! before rendering them, so a saved `master` of `2.0` is unity there and a negative attack
//! is zero. Both facts are needed to lower faithfully, and both were originally transcribed
//! here by reading V1's modules one at a time.
//!
//! That was the wrong shape, and successive independent reads kept finding the transcription
//! incomplete — one more clamp, one more default, each a separate defect. So the lowerer asks
//! V1 instead: `module_factory::create_voice_module` yields the module's own
//! `ModuleDescriptor`, and each `ParameterDescriptor` carries the `ValueRange` that declares
//! its minimum, maximum and default. Every saved value is resolved against that declaration —
//! absent means the declared default, present means the value clamped into the declared range
//! — so a rule V1 declares cannot go missing from here.

use std::collections::{HashMap, HashSet};

use synth_core::{ModuleDescriptor, ModuleType};
use synth_engine::ModuleId;
use synth_engine::instrument::InstrumentId;
use synth_engine_v2::ir::{
    ExecutionScope, GraphIr, IrNodeKind, NodeId, NoteProducerDeclaration, PlanDeclarations, PortId,
    SignalDomain,
};

use synth_engine_v2::quantities::{
    Amplitude, CutoffFrequency, EventCount, HeldNoteCount, Hertz, NormalizedValue, Resonance,
    Seconds,
};
use synth_engine_v2::tuning::PreparedTuning;

use super::diagnostics::{LoweringDiagnostic, LoweringReason, ProjectSubject};
use super::identity::ResolvedIdentities;
use super::modulation::{ModulationRoute, ModulationSource, SongModulators, lower_mod_matrix};
use crate::patch::{ConnectionState, ModuleState, ParamValue};

/// The frequency a lowered oscillator starts at, before any note has played.
///
/// A saved oscillator has no frequency of its own — in V1 the note supplies it, and in V2 the
/// note's key resolves through the plan's tuning and reaches this same control. So this is the
/// value the node is **prepared** with rather than the value it renders: a plan's first note
/// overwrites it, and nothing sounds before that note because the envelope's gate is low.
///
/// Concert A is chosen for being recognisable in a spectrum rather than for being right: an
/// arrangement whose notes all lie past the end of their patterns lowers to a plan with no
/// note at all, and this is the pitch that plan would sound if anything ever opened its gate.
fn placeholder_frequency() -> Hertz {
    // 440 Hz is finite, so this cannot fail; the fallback is silence rather than a panic
    // because a lowerer has no business unwrapping.
    Hertz::new(440.0).unwrap_or(Hertz::ZERO)
}

/// Which V2 oscillator a saved waveform selects.
///
/// A local enum rather than a `bool`, so adding the third waveform V2 grows is an arm here
/// rather than an inversion somewhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Waveform {
    Sine,
    Saw,
}

/// A lowered voice patch, and everything the lowerer could not represent about it.
#[derive(Debug)]
#[must_use]
pub struct LoweredGraph {
    /// The graph, when one could be built at all.
    pub ir: Option<GraphIr>,
    /// What the lowering has to say. Empty means fully represented.
    pub diagnostics: Vec<LoweringDiagnostic>,
    /// The identity mapping the graph was built through, so a caller can name a node.
    pub identities: ResolvedIdentities,
}

/// Lower one instrument's modules and connections.
///
/// Never returns `Err`: a failure that stops the graph is a `Refused` diagnostic with a
/// subject, which is what the exit gate asks for, and a `Result` would lose the subject.
pub fn lower_voice_patch(
    instrument: InstrumentId,
    modules: &[ModuleState],
    connections: &[ConnectionState],
    events_per_quantum: EventCount,
) -> LoweredGraph {
    lower_voice_patch_with(
        instrument,
        modules,
        connections,
        &[],
        events_per_quantum,
        None,
        None,
        &SongModulators::default(),
    )
}

/// The instrument's fader, pan and mute, lowered onto one mix channel (`P08-S001`).
///
/// What V1's channel stage applies once per instrument after the shared effect chain —
/// `mix_channel_busses`: the fader within V1's own `Gain::MIXER_RANGE`, the pan under V1's
/// constant-power law and the mute — carried as the authored bases of a
/// [`IrNodeKind::Channel`] the lowerer places between the voice's output stage and the
/// plan's output, so the render carries the stage V1 renders rather than reporting it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelStrip {
    /// The saved instrument volume, a linear amplitude.
    pub fader: synth_engine_v2::quantities::Amplitude,
    /// The saved instrument pan.
    pub pan: synth_engine_v2::controller::BipolarValue,
    /// The saved mute.
    pub muted: bool,
}

/// The track's volume, pan and audibility, lowered onto one balance stage (`P08-S002`).
///
/// What V1 applies **per voice** before the instrument's shared effect chain —
/// `apply_track_control`: the track volume, the balance pan whose centre is unity, and the
/// audibility that zeroes a muted or soloed-out voice — carried as the authored bases of a
/// [`IrNodeKind::Balance`] the lowerer places in the **voice scope** after the velocity
/// stage, so each voice instance is scaled before the voice sum exactly where V1 scales it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrackStage {
    /// The saved track volume, a linear amplitude in `0..1`.
    pub level: synth_engine_v2::quantities::Amplitude,
    /// The saved track pan.
    pub pan: synth_engine_v2::controller::BipolarValue,
    /// Whether the stage starts muted. A track that plays a note is audible, so this is
    /// `false` for every stage the project lowering inserts; a lane may raise it.
    pub muted: bool,
}

/// One send from an instrument's channel into a bus (`P08-S004`, `SOUND-INV-034`).
///
/// What V1's `apply_send_tap` taps per resolved send: the channel's signal before its fader
/// times the level, or the channel's gain composed with the level, and nothing at all from
/// a channel that is not audible. Lowered as a `Send` or a `PostFaderSend` in the channel's
/// scope, reading what the strip reads and entering the bus's entry sum.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelSend {
    /// The target bus's entry sum.
    pub entry: NodeId,
    /// The saved send level, a linear amplitude in `0..1`.
    pub level: synth_engine_v2::quantities::Amplitude,
    /// V1's tap point: before the fader, or after it with the channel's gain.
    pub pre_fader: bool,
    /// Whether the send starts muted — the channel's own mute or its solo elsewhere, since
    /// V1 taps nothing from a channel that is not audible.
    pub muted: bool,
}

/// The stages the lowerer inserts between an instrument's terminating module and the plan,
/// in V1's order: the velocity stage, the track's balance, the instrument's channel, and V1's
/// channel-stage clipper. Each is present where the caller says so and absent otherwise, and
/// each present stage feeds the next present one. The sends tap beside the channel.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct InstrumentStages {
    /// Constant transport tempo for the voice rhythm clocks.
    pub rhythm_tempo: Option<synth_core::Bpm>,
    /// V1's voice-output velocity stage (ADR-0059), from the instrument's saved sensitivity.
    pub velocity: Option<NormalizedValue>,
    /// V1's per-voice track control (`P08-S002`).
    pub track: Option<TrackStage>,
    /// V1's instrument channel (`P08-S001`).
    pub channel: Option<ChannelStrip>,
    /// V1's channel-stage soft clipper (`P08-S002`), under the parity output policy.
    pub soft_clip: bool,
    /// Bypass the terminating limiter for the explicit float-headroom policy.
    pub headroom: bool,
    /// The channel's sends (`P08-S004`), each reading what the channel reads.
    pub sends: Vec<ChannelSend>,
}

/// Where an instrument's signal ends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Sink {
    /// A separate global sink follows the saved terminating voice stage.
    OwnOutput,
    /// A caller-owned master sum receives the last inserted stage.
    Node(NodeId),
}

/// One plan's nodes, edges and modulation edges as a whole project is lowered into them.
///
/// `GraphIr`'s builder is consuming and has no `Default`, so a lowering that spans several
/// instruments gathers here first and builds once. Nodes are keyed by address: a node two
/// instruments both read — a global Mod Grid modulator — is added once, and an address two
/// different nodes claim is a lowering inconsistency refused by name rather than a silent
/// overwrite. The build feeds the builder in ascending address order, so the plan does not
/// depend on the order instruments were lowered in (`SOUND-INV-008`).
#[derive(Debug, Default)]
#[must_use]
pub(super) struct GraphAccumulator {
    nodes: std::collections::BTreeMap<NodeId, (IrNodeKind, ExecutionScope)>,
    edges: Vec<AccumulatedEdge>,
    modulations: Vec<AccumulatedModulation>,
}

/// One cable as the accumulator holds it: source port, destination port, domain.
type AccumulatedEdge = ((NodeId, PortId), (NodeId, PortId), SignalDomain);

/// One modulation edge as the accumulator holds it: source port, target parameter, depth.
type AccumulatedModulation = (
    (NodeId, PortId),
    (NodeId, synth_engine_v2::ir::ParameterId),
    synth_engine_v2::ir::ModulationDepth,
);

impl GraphAccumulator {
    /// The audio signal entering a compiled channel, before its fader and pan.
    pub(super) fn channel_input(&self, channel: NodeId) -> Option<(NodeId, PortId)> {
        self.edges
            .iter()
            .find(|(_, to, domain)| to.0 == channel && *domain == SignalDomain::Audio)
            .map(|(from, _, _)| *from)
    }

    pub(super) fn external_detector(&self, node: NodeId) -> bool {
        matches!(self.nodes.get(&node), Some((IrNodeKind::Compressor { settings }, _))
            if matches!(settings.detector(), synth_engine_v2::dynamics::CompressorDetector::External { .. }))
    }

    /// Add a node, or name the address another node already holds.
    pub(super) fn node(
        &mut self,
        id: NodeId,
        kind: IrNodeKind,
        scope: ExecutionScope,
    ) -> Result<(), NodeId> {
        match self.nodes.get(&id) {
            None => {
                self.nodes.insert(id, (kind, scope));
                Ok(())
            }
            Some(held) if *held == (kind, scope) => Ok(()),
            Some(_) => Err(id),
        }
    }

    pub(super) fn connect(
        &mut self,
        from: (NodeId, PortId),
        to: (NodeId, PortId),
        domain: SignalDomain,
    ) {
        self.edges.push((from, to, domain));
    }

    fn modulate(
        &mut self,
        source: (NodeId, PortId),
        target: (NodeId, synth_engine_v2::ir::ParameterId),
        depth: synth_engine_v2::ir::ModulationDepth,
    ) {
        self.modulations.push((source, target, depth));
    }

    pub(super) fn needs_delay_clock(&self) -> bool {
        self.nodes.values().any(|(kind, _)| {
            matches!(
                kind,
                IrNodeKind::Delay {
                    sync_division: Some(_),
                    ..
                }
            )
        })
    }

    /// Build the plan's graph with the voice scope's tuning and the plan's declarations.
    pub(super) fn build(
        self,
        tuning: PreparedTuning,
        declarations: PlanDeclarations,
    ) -> Result<GraphIr, synth_engine_v2::ir::IrError> {
        let mut builder = GraphIr::builder();
        for (id, (kind, scope)) in self.nodes {
            builder = builder.node(id, kind, scope);
        }
        for (from, to, domain) in self.edges {
            builder = builder.connect(from, to, domain);
        }
        for (source, target, depth) in self.modulations {
            builder = builder.modulate(source, target, depth);
        }
        builder
            .tuning(ExecutionScope::Voice, tuning)
            .declaring(declarations)
            .build()
    }
}

/// What lowering one instrument into a shared graph produced.
#[derive(Debug)]
#[must_use]
pub(super) struct InstrumentLowering {
    /// The identity mapping the instrument's nodes were addressed through.
    pub identities: ResolvedIdentities,
    /// What the lowering has to say.
    pub diagnostics: Vec<LoweringDiagnostic>,
    /// Whether any of it stops the plan.
    pub refused: bool,
}

/// [`lower_voice_patch`], with V1's voice-output velocity stage (ADR-0059) and the
/// instrument's mix channel (`P08-S001`), into a plan of its own.
///
/// `velocity_amp_sensitivity` is the instrument's saved sensitivity; `Some` places a
/// [`IrNodeKind::VelocityScaler`] between the voice's terminating node and the output, so a
/// note is scaled by V1's `(1 − s) + s × v` there as V1 scales it at the voice's output.
/// `None` lowers the patch as it is, for a caller that lowers no instrument. `channel` is
/// the instrument's strip; `Some` places a [`IrNodeKind::Channel`] after the velocity stage,
/// so the terminating node feeds the scaler, the scaler feeds the channel
/// and the channel feeds the output. `None` leaves the output fed directly, which is what a
/// caller lowering a bare patch gets and what every render before `P08-S001` rendered.
///
/// `modulators` is what the song's Mod Grid adds to this instrument's graph (`P07-S003`):
/// global-scope modulator nodes and their routes into the patch's modules, lowered by
/// `modulation::lower_mod_grid` so that this function stays free of the song. The patch's own
/// Mod Matrix is lowered here, since it is a module of the patch.
///
/// The one-instrument form: the saved output module is the plan's output, the plan declares
/// one compiled producer of one note, and there is no master. A whole project lowers through
/// `lower_instrument_into` and the master `render::smoke_render_project` places.
#[allow(
    clippy::too_many_arguments,
    reason = "the one-instrument form takes each of the project's stages it lowers by name"
)]
pub fn lower_voice_patch_with(
    instrument: InstrumentId,
    modules: &[ModuleState],
    connections: &[ConnectionState],
    effect_chain_order: &[String],
    events_per_quantum: EventCount,
    velocity_amp_sensitivity: Option<NormalizedValue>,
    channel: Option<ChannelStrip>,
    modulators: &SongModulators,
) -> LoweredGraph {
    let mut graph = GraphAccumulator::default();
    let lowered = lower_instrument_into(
        &mut graph,
        instrument,
        modules,
        connections,
        effect_chain_order,
        InstrumentStages {
            rhythm_tempo: None,
            velocity: velocity_amp_sensitivity,
            track: None,
            channel,
            soft_clip: false,
            headroom: false,
            sends: Vec::new(),
        },
        modulators,
        Sink::OwnOutput,
    );
    let InstrumentLowering {
        identities,
        mut diagnostics,
        refused,
    } = lowered;
    if refused {
        return LoweredGraph {
            ir: None,
            diagnostics,
            identities,
        };
    }

    // ADR-0047 clause 3 partitions identity ranges across the producers a plan declares, so a
    // plan that says nothing cannot stamp a note at all. This lowering has exactly one
    // producer, and it is compiled: every note the arrangement places is in the plan, and a
    // compiled producer's releases are in the plan with them, so it owes no release holds.
    // One simultaneous note, because one scalar gate sounds one note — the same fact that
    // makes `lower_performance` refuse an overlap.
    if graph.needs_delay_clock() {
        diagnostics.push(LoweringDiagnostic::refused(
            ProjectSubject::Instrument {
                instrument,
                name: String::new(),
            },
            LoweringReason::UnsupportedParameterValue {
                value: "tempo-synchronized delay requires the song transport".to_owned(),
            },
        ));
        return LoweredGraph {
            ir: None,
            diagnostics,
            identities,
        };
    }
    let declarations = plan_declarations(HeldNoteCount::measured(1), events_per_quantum);
    let tuning = match voice_tuning() {
        Ok(tuning) => tuning,
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Instrument {
                    instrument,
                    name: String::new(),
                },
                LoweringReason::UnsupportedParameterValue {
                    value: error.to_string(),
                },
            ));
            return LoweredGraph {
                ir: None,
                diagnostics,
                identities,
            };
        }
    };
    match graph.build(tuning, declarations) {
        Ok(ir) => LoweredGraph {
            ir: Some(ir),
            diagnostics,
            identities,
        },
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Instrument {
                    instrument,
                    name: String::new(),
                },
                LoweringReason::UnresolvedEndpoint {
                    spelling: error.to_string(),
                },
            ));
            LoweredGraph {
                ir: None,
                diagnostics,
                identities,
            }
        }
    }
}

/// What a lowered plan declares: one compiled producer of `notes` simultaneous notes, the
/// event peak the caller counted from the timeline, and nothing else.
///
/// One producer for the whole plan, however many instruments it holds: every note the
/// arrangement places is in the plan and every compiled release with it, so it owes no
/// release holds; and the voice scope is instantiated once per simultaneous note across the
/// plan, every instrument's chain in every instance, so a note lands on whichever instance is
/// free (`P08-S002`).
pub(super) fn plan_declarations(
    notes: HeldNoteCount,
    events_per_quantum: EventCount,
) -> PlanDeclarations {
    PlanDeclarations {
        note_producers: vec![NoteProducerDeclaration {
            compiled: true,
            simultaneous_notes: notes,
            simultaneous_holds: EventCount::NONE,
        }],
        held_notes: notes,
        // The most note edges the arrangement puts in one quantum, counted from the same
        // timeline the renderer is later given. Admission partitions its event capacity
        // across declared producers, so a plan declaring zero is admitted for a load it does
        // not carry: the edges then arrive under the profile's global cap and never meet the
        // compiled producer's own share. An independent review found exactly that.
        events_per_quantum,
        ..PlanDeclarations::default()
    }
}

/// A live note producer's declared range for the prospective private mixed lowering in
/// EVD-0026's two-source rehearsal host.
///
/// A saved project says nothing about how many notes a live keyboard holds, so the range is
/// the caller's rather than the project's. Mixed-target admission requires a nonempty live
/// range, and plan validation requires no more release holds than notes; this constructor
/// enforces both before building the plan.
#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "only the EVD-0026 mixed lowering control declares one"
    )
)]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[must_use]
pub(crate) struct LiveNoteRange {
    notes: HeldNoteCount,
    holds: EventCount,
}

#[cfg_attr(
    not(test),
    allow(
        dead_code,
        reason = "only the EVD-0026 mixed lowering control declares one"
    )
)]
impl LiveNoteRange {
    /// A live range of `notes` simultaneous notes owing `holds` release holds, or `None`
    /// for an empty range or more holds than notes.
    pub(crate) fn new(notes: HeldNoteCount, holds: EventCount) -> Option<Self> {
        (notes.get() > 0 && holds.get() <= notes.get()).then_some(Self { notes, holds })
    }

    /// The live producer's simultaneous notes.
    pub(crate) fn notes(self) -> HeldNoteCount {
        self.notes
    }
}

/// [`plan_declarations`] with `live` appended after the compiled producer, so the compiled
/// producer keeps its identity range and the plan holds both producers' notes.
///
/// `None` when the summed held notes do not fit.
pub(super) fn mixed_plan_declarations(
    notes: HeldNoteCount,
    events_per_quantum: EventCount,
    live: LiveNoteRange,
) -> Option<PlanDeclarations> {
    let held = notes.get().checked_add(live.notes.get())?;
    let mut declarations = plan_declarations(notes, events_per_quantum);
    declarations.note_producers.push(NoteProducerDeclaration {
        compiled: false,
        simultaneous_notes: live.notes,
        simultaneous_holds: live.holds,
    });
    declarations.held_notes = HeldNoteCount::measured(held);
    Some(declarations)
}

/// The tuning the voice scope's keys resolve through.
///
/// `SOUND-INV-021`: a scope holding a pitch destination states the tuning its keys resolve
/// through, and admission refuses a plan that does not. Every lowered oscillator is in the
/// voice scope, so that is the scope that states one.
///
/// Twelve-tone equal temperament, because that is what a V1 project plays: V1 resolves a
/// note through `MidiNote::to_frequency`, which is 12-TET about A440 and is not selectable
/// per project. A saved project therefore *has* no other tuning to carry, and choosing this
/// one reproduces it rather than substituting for it. Per-project tuning selection is Phase
/// 10A's authored model.
pub(super) fn voice_tuning() -> Result<PreparedTuning, synth_engine_v2::tuning::TuningError> {
    PreparedTuning::equal_temperament()
}

/// Lower one instrument's modules, connections, Mod Matrix and inserted stages into a shared
/// graph, ending at `sink`.
///
/// Never returns `Err`: a failure that stops the graph is a `Refused` diagnostic with a
/// subject, which is what the exit gate asks for, and a `Result` would lose the subject. The
/// graph may be left holding this instrument's nodes after a refusal; a refused lowering is
/// never built.
#[allow(
    clippy::too_many_lines,
    reason = "one walk over one saved patch, stage by stage"
)]
#[allow(
    clippy::too_many_arguments,
    reason = "one walk over one saved patch and its insert order, stage by stage"
)]
pub(super) fn lower_instrument_into(
    graph: &mut GraphAccumulator,
    instrument: InstrumentId,
    modules: &[ModuleState],
    connections: &[ConnectionState],
    effect_chain_order: &[String],
    stages: InstrumentStages,
    modulators: &SongModulators,
    sink: Sink,
) -> InstrumentLowering {
    let mut diagnostics = Vec::new();
    let refusal = |diagnostics: Vec<LoweringDiagnostic>, identities| InstrumentLowering {
        identities,
        diagnostics,
        refused: true,
    };

    let identities = match ResolvedIdentities::resolve(instrument, modules) {
        Ok(identities) => identities,
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Instrument {
                    instrument,
                    name: String::new(),
                },
                LoweringReason::UnresolvedEndpoint {
                    spelling: error.to_string(),
                },
            ));
            return refusal(diagnostics, ResolvedIdentities::default());
        }
    };
    let slot = identities.slot();

    // Which `(module, port)` destinations the patch actually cables. An amplifier's control
    // input is the one place where V1 and V2 disagree about what an *absent* cable means, so
    // the answer has to be known before a module is lowered rather than after.
    // Keyed by the **parsed** identity, not the spelling: V1 resolves `amp-01` and `amp-1` to
    // the same `ModuleId`, so a cable spelled one way into a module declared the other is
    // patched there. A raw-string table called it unpatched; an independent review found it.
    // A spelling that does not parse is left out here and refused by name in
    // `lower_connection`, where the diagnostic can carry it.
    let mut patched: HashMap<ModuleId, HashSet<String>> = HashMap::new();
    for (target_id, port) in connections.iter().filter_map(|c| cable_end(&c.to)) {
        patched.entry(target_id).or_default().insert(port);
    }

    // V1 picks a voice's terminal from `StereoOutput`, then `Amplifier`, then `Mixer`, so a
    // patch without an explicit output still sounds there. V2 requires an `Output` node, and
    // synthesising one would be inventing structure the project does not have — so the
    // topology is refused with a reason rather than lowered into a graph `compile` rejects
    // as `MissingOutput`, which names nothing the user authored.
    // V2 admits exactly one output. V1 resolves a winner among several deterministically, so
    // a two-output patch is valid input there and a plan no profile can compile here.
    // Sorted by identity, so which output is treated as the patch's and which are named as
    // extras does not depend on the array's order. V1 resolves its own winner from a map
    // keyed the same way.
    let mut outputs: Vec<&ModuleState> = modules
        .iter()
        .filter(|m| m.module_type == ModuleType::StereoOutput)
        .collect();
    outputs.sort_by_key(|m| m.id.parse::<ModuleId>().ok());
    if outputs.len() > 1 {
        for extra in outputs.iter().skip(1) {
            let subject = match extra.id.parse::<ModuleId>() {
                Ok(id) => ProjectSubject::Module {
                    instrument,
                    module: id,
                },
                Err(_) => ProjectSubject::Instrument {
                    instrument,
                    name: String::new(),
                },
            };
            diagnostics.push(LoweringDiagnostic::refused(
                subject,
                LoweringReason::OwnedByLaterPhase {
                    capability: "a second output module, which V1 resolves between and V2 \
                                 refuses outright",
                    owner: "P08-R002, before the first lowering consumer of this saved route",
                },
            ));
        }
        return refusal(diagnostics, identities);
    }
    if outputs.is_empty() {
        diagnostics.push(LoweringDiagnostic::refused(
            ProjectSubject::Instrument {
                instrument,
                name: String::new(),
            },
            LoweringReason::OwnedByLaterPhase {
                capability: "a voice patch with no explicit output module, which V1 terminates \
                             at its amplifier or mixer instead",
                owner: "Phase 6, with the voice-instantiation model",
            },
        ));
        return refusal(diagnostics, identities);
    }

    let mut refused = false;
    let mut edges: Vec<(NodeId, NodeId, ConnectionState)> = Vec::new();
    // An address two nodes claim is an inconsistency between two lowerings — a Mod Grid
    // node read by two instruments under two kinds, say — refused by name rather than
    // overwritten.
    let place = |graph: &mut GraphAccumulator,
                 id: NodeId,
                 kind: IrNodeKind,
                 scope: ExecutionScope,
                 diagnostics: &mut Vec<LoweringDiagnostic>|
     -> bool {
        match graph.node(id, kind, scope) {
            Ok(()) => true,
            Err(taken) => {
                diagnostics.push(LoweringDiagnostic::refused(
                    ProjectSubject::Instrument {
                        instrument,
                        name: String::new(),
                    },
                    LoweringReason::UnresolvedEndpoint {
                        spelling: format!("{taken} is claimed by two different nodes"),
                    },
                ));
                false
            }
        }
    };

    // The saved output module is the first stage in the voice signal chain.
    let output_node = outputs
        .first()
        .and_then(|module| module.id.parse::<ModuleId>().ok())
        .and_then(|id| identities.node_for(id));
    // The inserted stages, in V1's order. The scaler and the balance are per voice —
    // V1 scales each voice's output and applies each voice's track control before the
    // voice sum — so both are in the voice scope; the channel and the clipper run once per
    // instrument on the sum.
    let mut chain: Vec<NodeId> = Vec::with_capacity(6);
    chain.extend(output_node);
    if let Some(sensitivity) = stages.velocity {
        let id = slot.voice_output_scaler();
        if !place(
            graph,
            id,
            IrNodeKind::StereoVelocityScaler { sensitivity },
            ExecutionScope::Voice,
            &mut diagnostics,
        ) {
            refused = true;
        }
        chain.push(id);
    }
    if let Some(track) = stages.track {
        let id = slot.balance();
        if !place(
            graph,
            id,
            IrNodeKind::Balance {
                level: track.level,
                pan: track.pan,
                muted: track.muted,
            },
            ExecutionScope::Voice,
            &mut diagnostics,
        ) {
            refused = true;
        }
        chain.push(id);
    }
    // The patch's own inserts (`P08-S003`), in the order the patch authors, on the voice
    // sum: V1 runs its effect chain once per instrument between the summed voices and the
    // channel stage, so each is one node in the **instrument** scope, addressed as the
    // module it is. A refused order or insert stops the instrument; the chain is still
    // walked so every refusal is named.
    match lower_insert_chain(
        instrument,
        modules,
        effect_chain_order,
        &identities,
        &mut diagnostics,
    ) {
        Some(inserts) => {
            for (id, kind) in inserts {
                if !place(
                    graph,
                    id,
                    kind,
                    ExecutionScope::InstrumentInstance,
                    &mut diagnostics,
                ) {
                    refused = true;
                }
                chain.push(id);
            }
        }
        None => refused = true,
    }
    // The strip, the clipper and the sends share the channel's tagged scope, which is how a
    // send says whose send it is (`SOUND-INV-034`).
    let channel_scope = ExecutionScope::Channel(slot.channel_tag());
    // Sends tap the same stereo signal as the channel, after the voice output and inserts.
    let strip_source = chain.last().copied();
    if let Some(channel) = stages.channel {
        let id = slot.channel();
        if !place(
            graph,
            id,
            IrNodeKind::Channel {
                fader: channel.fader,
                pan: channel.pan,
                muted: channel.muted,
            },
            channel_scope,
            &mut diagnostics,
        ) {
            refused = true;
        }
        chain.push(id);
    }
    if stages.soft_clip {
        let id = slot.soft_clip();
        if !place(
            graph,
            id,
            IrNodeKind::SoftClip,
            channel_scope,
            &mut diagnostics,
        ) {
            refused = true;
        }
        chain.push(id);
    }
    if !stages.sends.is_empty() && stages.channel.is_none() {
        diagnostics.push(LoweringDiagnostic::refused(
            ProjectSubject::Instrument {
                instrument,
                name: String::new(),
            },
            LoweringReason::UnsupportedParameterValue {
                value: "a send on an instrument lowered without its channel, which is what \
                        the send taps beside"
                    .to_owned(),
            },
        ));
        refused = true;
    }
    // The terminating module remains per voice; a separate global sink ends the chain.
    let end = match sink {
        Sink::OwnOutput => {
            let id = slot.patch_output();
            if !place(
                graph,
                id,
                IrNodeKind::Output,
                ExecutionScope::Global,
                &mut diagnostics,
            ) {
                refused = true;
            }
            Some(id)
        }
        Sink::Node(node) => Some(node),
    };
    // V1 applies exactly one Mod Matrix per voice: `Voice::from_graph` asks its `BTreeMap`
    // for the first module of the type, which is the lowest identity, and any other matrix
    // in the patch is stored and never walked. The same one is chosen here, by the same
    // ordering, and the others lower to nothing — they are inert in V1, not unrepresented.
    let applied_matrix = modules
        .iter()
        .filter(|module| module.module_type == ModuleType::ModMatrix)
        .filter_map(|module| module.id.parse::<ModuleId>().ok())
        .min();
    let mut routes: Vec<ModulationRoute> = modulators.routes.clone();

    for module in modules {
        let Ok(id) = module.id.parse::<ModuleId>() else {
            continue;
        };
        let Some(node) = identities.node_for(id) else {
            continue;
        };

        // An effect module is an insert, not a voice node: V1 never walks it as part of the
        // voice graph, and `lower_insert_chain` above lowers it in the order's order
        // (`P08-S003`). A cable into or out of one is refused in `lower_connection`, as V1's
        // effect descriptors declare no ports.
        if module.module_type.is_effect() {
            continue;
        }
        // A Mod Matrix is no node: it lowers to the modulation edges its slots describe
        // (`P07-S003`), resolved below once every module has an address.
        if module.module_type == ModuleType::ModMatrix {
            if Some(id) != applied_matrix {
                continue;
            }
            let Some((_, declarations)) =
                crate::module_factory::create_voice_module(module.module_type)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    ProjectSubject::Module {
                        instrument,
                        module: id,
                    },
                    LoweringReason::UnsupportedModuleType {
                        module_type: module.module_type,
                    },
                ));
                refused = true;
                continue;
            };
            match lower_mod_matrix(
                instrument,
                id,
                module,
                &declarations,
                &identities,
                &mut diagnostics,
            ) {
                Some(lowered) => routes.extend(lowered),
                None => refused = true,
            }
            continue;
        }

        match lower_module(
            instrument,
            id,
            node,
            module,
            &patched,
            stages.rhythm_tempo,
            &mut diagnostics,
        ) {
            Some((mut kind, scope)) => {
                if stages.headroom
                    && let IrNodeKind::VoiceOutput { limiting, .. } = &mut kind
                {
                    *limiting = synth_engine_v2::output::OutputLimiting::Unbounded;
                }
                if !place(graph, node, kind, scope, &mut diagnostics) {
                    refused = true;
                }
            }
            None => refused = true,
        }
    }

    // V1 sums every cable arriving at one input; V2 refuses fan-in outright. Two cables into
    // one port therefore build cleanly here and fail at `compile`, with no diagnostic naming
    // either connection — so the second one is refused where the user authored it.
    // A patch may repeat a cable verbatim. V1 keeps its connections in a set, so the repeat
    // is a no-op there and the input still has one cable — treating it as fan-in would refuse
    // a patch V1 plays. Exact duplicates are dropped first; only genuinely different sources
    // arriving at one port are fan-in.
    // Both tables below compare **parsed** endpoints, for the reason `patched` does: a repeat
    // spelled `osc-01` is the cable V1 already has, and a second cable spelled that way into a
    // port is fan-in there. A spelling that does not parse compares by its text, so two such
    // cables are neither merged nor called fan-in on the strength of a name that resolves to
    // nothing; `lower_connection` refuses each by name.
    let same_cable = |a: &ConnectionState, b: &ConnectionState| {
        let key = |c: &ConnectionState| (cable_end(&c.from), cable_end(&c.to));
        match (key(a), key(b)) {
            ((Some(af), Some(at)), (Some(bf), Some(bt))) => af == bf && at == bt,
            _ => a.from == b.from && a.to == b.to,
        }
    };
    let mut seen: Vec<&ConnectionState> = Vec::new();
    let unique: Vec<&ConnectionState> = connections
        .iter()
        .filter(|c| {
            let repeated = seen.iter().any(|prior| same_cable(prior, c));
            if !repeated {
                seen.push(c);
            }
            !repeated
        })
        .collect();

    let mut occupied: Vec<(ModuleId, String)> = Vec::new();
    for connection in unique {
        let destination = cable_end(&connection.to);
        if destination
            .as_ref()
            .is_some_and(|destination| occupied.contains(destination))
        {
            diagnostics.push(LoweringDiagnostic::refused(
                ProjectSubject::Connection {
                    instrument,
                    from: connection.from.clone(),
                    to: connection.to.clone(),
                },
                LoweringReason::OwnedByLaterPhase {
                    capability: "two cables into one input, which V1 sums and V2 refuses",
                    owner: "P08-R002, before the first lowering consumer of this saved route",
                },
            ));
            refused = true;
            continue;
        }
        if let Some(destination) = destination {
            occupied.push(destination);
        }

        match lower_connection(
            instrument,
            connection,
            &identities,
            modules,
            &mut diagnostics,
        ) {
            Some((from, to, domain)) => {
                edges.push((from.0, to.0, connection.clone()));
                graph.connect(from, to, domain);
            }
            None => refused = true,
        }
    }
    // The inserted stages in order, then the end. Each present stage feeds the next.
    if let Some(end) = end {
        chain.push(end);
        for pair in chain.windows(2) {
            graph.connect(
                (pair[0], PortId::FIRST),
                (pair[1], PortId::FIRST),
                SignalDomain::Audio,
            );
        }
    }
    // The sends (`P08-S004`): each reads what the strip reads — the stage before the strip,
    // else the terminating module's own output port — and enters its bus's entry. A
    // post-fader send carries the strip's fader, pan and mute beside its level, forming V1's
    // gain in V1's order (`SOUND-INV-034`); a pre-fader send carries the level and the mute.
    if let Some(channel) = stages.channel {
        for (k, send) in stages.sends.iter().enumerate() {
            let Some(source) = strip_source else {
                diagnostics.push(LoweringDiagnostic::refused(
                    ProjectSubject::Instrument {
                        instrument,
                        name: String::new(),
                    },
                    LoweringReason::UnsupportedParameterValue {
                        value: "a send on a channel that reads no cable".to_owned(),
                    },
                ));
                refused = true;
                break;
            };
            let Ok(k) = u16::try_from(k) else {
                refused = true;
                break;
            };
            let id = slot.send(k);
            let kind = if send.pre_fader {
                IrNodeKind::Send {
                    level: send.level,
                    muted: send.muted,
                }
            } else {
                IrNodeKind::PostFaderSend {
                    fader: channel.fader,
                    pan: channel.pan,
                    muted: send.muted,
                    level: send.level,
                }
            };
            if !place(graph, id, kind, channel_scope, &mut diagnostics) {
                refused = true;
            }
            graph.connect(
                (source, PortId::FIRST),
                (id, PortId::FIRST),
                SignalDomain::Audio,
            );
            graph.connect(
                (id, PortId::FIRST),
                (send.entry, PortId::FIRST),
                SignalDomain::Audio,
            );
        }
    }

    // V2 refuses a cyclic graph at compilation, and `GraphIr::build` does not look. Without
    // this the lowering would report success for a patch that can never render, and the
    // refusal would arrive later naming a plan rather than the cable the user drew.
    if let Some(closing) = cycle_closing_connection(&edges) {
        diagnostics.push(LoweringDiagnostic::refused(
            ProjectSubject::Connection {
                instrument,
                from: closing.from.clone(),
                to: closing.to.clone(),
            },
            LoweringReason::OwnedByLaterPhase {
                capability: "a feedback path, which V2 refuses as a cycle",
                owner: "P08-R002, before the first lowering consumer of this saved route",
            },
        ));
        refused = true;
    }

    if refused {
        return refusal(diagnostics, identities);
    }

    // The modulation edges (`SOUND-INV-027`), each from a slot or a Mod Grid target. An
    // endpoint the patch does not hold is V1's own no-op — a dangling source reads zero and a
    // dangling destination is applied to nothing — and each lowering drops such a route
    // before it is made. A Mod Grid node is added only where a route reads it.
    //
    // No cycle can close through these edges today: the only lowered source is the LFO, and
    // no lowered target is one of its parameters, so nothing modulated feeds a modulator. V2
    // refuses a modulation cycle at compilation; the slice that gives the LFO a lowered
    // target owes the refusal that names the slot.
    //
    // Each edge is a marked difference: V1 reads a source once per host block — the voice's
    // matrix reads the **previous** block's first sample, the grid processes its instance and
    // reads the **current** block's last — and V2 composes the source's first frame of the
    // current quantum, ahead of the quantum's writes (`SOUND-INV-027`). The corpus records that as an intentional
    // correction (`CORPUS-0003-C1`), which ADR-0049's rule maps to `UnsupportedScope` with a
    // diagnostic naming it rather than to a silent translation; an independent read found the
    // edge declared fully represented.
    for source in synth_core::MacroSource::ALL {
        if routes
            .iter()
            .any(|route| route.source == ModulationSource::Macro(source))
        {
            let (id, kind, scope) = super::modulation::macro_node(slot, source);
            if !place(graph, id, kind, scope, &mut diagnostics) {
                return refusal(diagnostics, identities);
            }
        }
    }
    for route in &routes {
        // Both lowerings settle a dangling endpoint before they make a route, so an address
        // the table cannot resolve here is an inconsistency between the two, refused by name
        // rather than skipped.
        let source = match route.source {
            ModulationSource::Module(id) => identities.node_for(id),
            ModulationSource::Grid(node) | ModulationSource::GridController(node) => Some(node),
            ModulationSource::Macro(source) => Some(super::modulation::macro_node(slot, source).0),
        };
        let (Some(source), Some(target)) = (source, identities.node_for(route.target)) else {
            diagnostics.push(LoweringDiagnostic::refused(
                route.subject.clone(),
                LoweringReason::UnresolvedEndpoint {
                    spelling: format!("{} in a modulation route", route.target),
                },
            ));
            return refusal(diagnostics, identities);
        };
        diagnostics.push(LoweringDiagnostic::unrepresented(
            route.subject.clone(),
            LoweringReason::OwnedByLaterPhase {
                capability: if matches!(route.source, ModulationSource::Macro(_)) {
                    "a controller or note macro's timing: V1 reads current voice macro state \
                     once per host block; V2 updates the source at the first quantum boundary \
                     at or after its event"
                } else if matches!(route.source, ModulationSource::GridController(_)) {
                    "a Mod Grid MIDI CC source's timing: V1 reads the engine's live CC state \
                     once per host block; V2 updates the controller at the first quantum \
                     boundary at or after its event"
                } else {
                    "a modulation's timing, which V1 reads once per host block — the \
                     Mod Matrix from the source's previous block, the Mod Grid from \
                     the current block's last sample — and V2 composes from the \
                     current quantum's first frame (CORPUS-0003-C1)"
                },
                owner: "the first A/B consumer, under the corpus's intentional-correction class",
            },
        ));
        graph.modulate(
            (source, PortId::FIRST),
            (target, route.parameter),
            route.depth,
        );
    }
    for (node, kind) in &modulators.nodes {
        let read = routes.iter().any(|route| {
            route.source == ModulationSource::Grid(*node)
                || route.source == ModulationSource::GridController(*node)
        });
        if read {
            // Once per plan: a global Mod Grid graph runs one instance for the whole song,
            // which the accumulator's dedup by address is what makes true across
            // instruments that both read it.
            if !place(
                graph,
                *node,
                *kind,
                ExecutionScope::Global,
                &mut diagnostics,
            ) {
                return refusal(diagnostics, identities);
            }
        }
    }

    InstrumentLowering {
        identities,
        diagnostics,
        refused: false,
    }
}

/// The patch's insert chain, in the order `patch.settings.effect_chain_order` authors it
/// (`P08-S003`, `CORPUS-0005-P4`), or `None` with every refusal recorded.
///
/// The rule, stated so it is a rule rather than a gap: every module whose type
/// `is_effect()` must appear in the order exactly once, and every entry must parse, name a
/// module of the patch and be an effect. Entries and modules compare by **parsed**
/// identity, as cables do — `dst-01` and `dst-1` are one module — so a repeat spelled two
/// ways is a repeat. What V1 does with an incomplete order is to append the unnamed
/// modules with a warning, which makes the rendered order partly V1's choice; ADR-0021
/// part 2 forbids admission from changing authored topology to make it fit, and
/// `CORPUS-0005-C1` records the refusal. A visualizer module is neither an effect nor a
/// voice node and is refused as an unsupported type where the voice loop reaches it.
fn lower_insert_chain(
    instrument: InstrumentId,
    modules: &[ModuleState],
    order: &[String],
    identities: &ResolvedIdentities,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<Vec<(NodeId, IrNodeKind)>> {
    let mut refused = false;
    let refuse = |problem: String, diagnostics: &mut Vec<LoweringDiagnostic>| {
        diagnostics.push(LoweringDiagnostic::refused(
            ProjectSubject::InsertChain { instrument },
            LoweringReason::InsertOrder { problem },
        ));
        true
    };
    let effects: Vec<(ModuleId, &ModuleState)> = modules
        .iter()
        .filter(|module| module.module_type.is_effect())
        .filter_map(|module| module.id.parse::<ModuleId>().ok().map(|id| (id, module)))
        .collect();
    let mut placed: Vec<ModuleId> = Vec::with_capacity(order.len());
    let mut lowered = Vec::with_capacity(order.len());
    for entry in order {
        let Ok(id) = entry.parse::<ModuleId>() else {
            refused |= refuse(
                format!("the insert order names {entry:?}, which is not a module identity"),
                diagnostics,
            );
            continue;
        };
        let Some((_, module)) = effects.iter().find(|(effect, _)| *effect == id) else {
            refused |= refuse(
                format!("the insert order names {id}, which is not an effect module of the patch"),
                diagnostics,
            );
            continue;
        };
        if placed.contains(&id) {
            refused |= refuse(format!("the insert order names {id} twice"), diagnostics);
            continue;
        }
        placed.push(id);
        let Some(node) = identities.node_for(id) else {
            refused |= refuse(format!("{id} has no address"), diagnostics);
            continue;
        };
        let subject = || ProjectSubject::Module {
            instrument,
            module: id,
        };
        let parameter = |key: &str| ProjectSubject::Parameter {
            instrument,
            module: id,
            parameter: key.to_owned(),
        };
        match lower_insert(&subject, &parameter, module, diagnostics) {
            Some(kind) => lowered.push((node, kind)),
            None => refused = true,
        }
    }
    for (id, _) in &effects {
        if !placed.contains(id) {
            refused |= refuse(
                format!(
                    "{id} is an effect module the insert order omits; V1 appends it with a \
                     warning and V2 refuses (CORPUS-0005-C1)"
                ),
                diagnostics,
            );
        }
    }
    if refused { None } else { Some(lowered) }
}

/// The node kind one saved insert lowers to (`P08-S003`), or `None` with the refusal
/// recorded. One kind with V1's law at a time, as the corpus demands them
/// (`SOUND-INV-033`): the distortion in its soft-clip mode and mono, stereo and ping-pong delay;
/// unsupported settings are refused by name.
///
/// The subjects are the caller's, because an insert is an instrument's or a return bus's
/// (`P08-S004`) and the diagnostic names the project object either way.
pub(super) fn lower_insert(
    subject: &dyn Fn() -> ProjectSubject,
    parameter: &dyn Fn(&str) -> ProjectSubject,
    module: &ModuleState,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<IrNodeKind> {
    // V1's own declaration of the effect: the source of every default and every clamp.
    let Some((_, declarations)) = crate::module_factory::create_effect(module.module_type) else {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::UnsupportedModuleType {
                module_type: module.module_type,
            },
        ));
        return None;
    };
    let level = |key: &str, diagnostics: &mut Vec<LoweringDiagnostic>| {
        let value = v1_value(module, &declarations, key, &parameter, diagnostics)?;
        quantity(NormalizedValue::new(value), parameter(key), diagnostics)
    };
    let authored = |effect: &str, key: &str, diagnostics: &mut Vec<LoweringDiagnostic>| {
        let selected = v1_value(module, &declarations, key, &parameter, diagnostics)?;
        if let SavedFloat::Value(saved) = float(module, key)
            && saved != selected
        {
            diagnostics.push(LoweringDiagnostic::refused(
                parameter(key),
                LoweringReason::UnsupportedParameterValue {
                    value: format!(
                        "{effect} {key} {saved} exceeds its range; V1 would use {selected}"
                    ),
                },
            ));
            return None;
        }
        Some(selected)
    };

    let result = match module.module_type {
        ModuleType::Compressor => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "threshold",
                    "ratio",
                    "attack",
                    "release",
                    "makeup",
                    "mix",
                    "sidechain",
                    "sc_filter",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let threshold = v1_value(module, &declarations, "threshold", &parameter, diagnostics)?;
            let ratio = v1_value(module, &declarations, "ratio", &parameter, diagnostics)?;
            let attack = v1_value(module, &declarations, "attack", &parameter, diagnostics)?;
            let release = v1_value(module, &declarations, "release", &parameter, diagnostics)?;
            let makeup = v1_value(module, &declarations, "makeup", &parameter, diagnostics)?;
            let mix = level("mix", diagnostics)?;
            let sidechain = v1_value(module, &declarations, "sidechain", &parameter, diagnostics)?;
            let cutoff = v1_value(module, &declarations, "sc_filter", &parameter, diagnostics)?;
            let detector = if sidechain > 0.5 {
                synth_engine_v2::dynamics::CompressorDetector::External {
                    cutoff: quantity(
                        CutoffFrequency::new(cutoff),
                        parameter("sc_filter"),
                        diagnostics,
                    )?,
                }
            } else {
                synth_engine_v2::dynamics::CompressorDetector::Internal
            };
            let settings = quantity(
                synth_engine_v2::dynamics::CompressorSettings::new(
                    quantity(
                        synth_engine_v2::quantities::Decibels::new(threshold),
                        parameter("threshold"),
                        diagnostics,
                    )?,
                    quantity(
                        synth_engine_v2::quantities::Ratio::new(ratio),
                        parameter("ratio"),
                        diagnostics,
                    )?,
                    quantity(
                        synth_engine_v2::quantities::Milliseconds::new(attack),
                        parameter("attack"),
                        diagnostics,
                    )?,
                    quantity(
                        synth_engine_v2::quantities::Milliseconds::new(release),
                        parameter("release"),
                        diagnostics,
                    )?,
                    quantity(
                        synth_engine_v2::quantities::Decibels::new(makeup),
                        parameter("makeup"),
                        diagnostics,
                    )?,
                    mix,
                    detector,
                ),
                subject(),
                diagnostics,
            )?;
            Some(IrNodeKind::Compressor { settings })
        }
        ModuleType::Waveshaper => {
            if !audit_parameters(
                module,
                &declarations,
                &["curve", "drive", "bias", "symmetry", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let curve_key = choice_or_declared_default(
                module,
                &declarations,
                "curve",
                &parameter,
                diagnostics,
            )?;
            let Some(curve) = synth_engine_v2::inserts::WaveshaperCurve::ALL
                .into_iter()
                .find(|c| c.id() == curve_key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("curve"),
                    LoweringReason::UnsupportedParameterValue { value: curve_key },
                ));
                return None;
            };
            Some(IrNodeKind::Waveshaper {
                settings: synth_engine_v2::inserts::WaveshaperSettings {
                    curve,
                    drive: quantity(
                        NormalizedValue::new(authored("Waveshaper", "drive", diagnostics)?),
                        parameter("drive"),
                        diagnostics,
                    )?,
                    bias: quantity(
                        synth_engine_v2::controller::BipolarValue::new(authored(
                            "Waveshaper",
                            "bias",
                            diagnostics,
                        )?),
                        parameter("bias"),
                        diagnostics,
                    )?,
                    symmetry: quantity(
                        synth_engine_v2::controller::BipolarValue::new(authored(
                            "Waveshaper",
                            "symmetry",
                            diagnostics,
                        )?),
                        parameter("symmetry"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("Waveshaper", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::Phaser => {
            if !audit_parameters(
                module,
                &declarations,
                &["rate", "depth", "feedback", "center_freq", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::Phaser {
                settings: synth_engine_v2::inserts::PhaserSettings {
                    rate: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "Phaser",
                            "rate",
                            diagnostics,
                        )?),
                        parameter("rate"),
                        diagnostics,
                    )?,
                    depth: quantity(
                        NormalizedValue::new(authored("Phaser", "depth", diagnostics)?),
                        parameter("depth"),
                        diagnostics,
                    )?,
                    feedback: quantity(
                        synth_engine_v2::controller::BipolarValue::new(authored(
                            "Phaser",
                            "feedback",
                            diagnostics,
                        )?),
                        parameter("feedback"),
                        diagnostics,
                    )?,
                    center_freq: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "Phaser",
                            "center_freq",
                            diagnostics,
                        )?),
                        parameter("center_freq"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("Phaser", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::Univibe => {
            if !audit_parameters(
                module,
                &declarations,
                &["rate", "depth", "feedback", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::Univibe {
                settings: synth_engine_v2::inserts::UnivibeSettings {
                    rate: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "Univibe",
                            "rate",
                            diagnostics,
                        )?),
                        parameter("rate"),
                        diagnostics,
                    )?,
                    depth: quantity(
                        NormalizedValue::new(authored("Univibe", "depth", diagnostics)?),
                        parameter("depth"),
                        diagnostics,
                    )?,
                    feedback: quantity(
                        NormalizedValue::new(authored("Univibe", "feedback", diagnostics)?),
                        parameter("feedback"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("Univibe", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::Flanger => {
            if !audit_parameters(
                module,
                &declarations,
                &["rate", "depth", "feedback", "delay", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::Flanger {
                settings: synth_engine_v2::inserts::FlangerSettings {
                    rate: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "Flanger",
                            "rate",
                            diagnostics,
                        )?),
                        parameter("rate"),
                        diagnostics,
                    )?,
                    depth: quantity(
                        NormalizedValue::new(authored("Flanger", "depth", diagnostics)?),
                        parameter("depth"),
                        diagnostics,
                    )?,
                    feedback: quantity(
                        synth_engine_v2::controller::BipolarValue::new(authored(
                            "Flanger",
                            "feedback",
                            diagnostics,
                        )?),
                        parameter("feedback"),
                        diagnostics,
                    )?,
                    delay: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "Flanger",
                            "delay",
                            diagnostics,
                        )?),
                        parameter("delay"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("Flanger", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::EnsembleChorus => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "rate",
                    "depth",
                    "base_delay",
                    "mix",
                    "tone",
                    "noise",
                    "stereo_width",
                    "voices",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let count = authored("Ensemble Chorus", "voices", diagnostics)?;
            let voices = if count == 2.0 {
                synth_engine_v2::inserts::NodeVoiceCount::DUAL
            } else if count == 3.0 {
                synth_engine_v2::inserts::NodeVoiceCount::new(3)
            } else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("voices"),
                    LoweringReason::UnsupportedParameterValue {
                        value: count.to_string(),
                    },
                ));
                return None;
            };
            Some(IrNodeKind::EnsembleChorus {
                settings: synth_engine_v2::inserts::EnsembleChorusSettings {
                    rate: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "Ensemble Chorus",
                            "rate",
                            diagnostics,
                        )?),
                        parameter("rate"),
                        diagnostics,
                    )?,
                    depth: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "Ensemble Chorus",
                            "depth",
                            diagnostics,
                        )?),
                        parameter("depth"),
                        diagnostics,
                    )?,
                    base_delay: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "Ensemble Chorus",
                            "base_delay",
                            diagnostics,
                        )?),
                        parameter("base_delay"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("Ensemble Chorus", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                    tone: quantity(
                        NormalizedValue::new(authored("Ensemble Chorus", "tone", diagnostics)?),
                        parameter("tone"),
                        diagnostics,
                    )?,
                    noise: quantity(
                        NormalizedValue::new(authored("Ensemble Chorus", "noise", diagnostics)?),
                        parameter("noise"),
                        diagnostics,
                    )?,
                    stereo_width: quantity(
                        NormalizedValue::new(authored(
                            "Ensemble Chorus",
                            "stereo_width",
                            diagnostics,
                        )?),
                        parameter("stereo_width"),
                        diagnostics,
                    )?,
                    voices,
                },
            })
        }
        ModuleType::TransientShaper => {
            if !audit_parameters(
                module,
                &declarations,
                &["attack", "sustain", "sensitivity", "window", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::TransientShaper {
                settings: synth_engine_v2::inserts::TransientShaperSettings {
                    attack: quantity(
                        synth_engine_v2::quantities::Decibels::new(authored(
                            "TransientShaper",
                            "attack",
                            diagnostics,
                        )?),
                        parameter("attack"),
                        diagnostics,
                    )?,
                    sustain: quantity(
                        synth_engine_v2::quantities::Decibels::new(authored(
                            "TransientShaper",
                            "sustain",
                            diagnostics,
                        )?),
                        parameter("sustain"),
                        diagnostics,
                    )?,
                    sensitivity: quantity(
                        NormalizedValue::new(authored(
                            "TransientShaper",
                            "sensitivity",
                            diagnostics,
                        )?),
                        parameter("sensitivity"),
                        diagnostics,
                    )?,
                    window: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "TransientShaper",
                            "window",
                            diagnostics,
                        )?),
                        parameter("window"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("TransientShaper", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::CrossoverSplitter => {
            if !audit_parameters(
                module,
                &declarations,
                &["frequency", "low_gain", "high_gain", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::CrossoverSplitter {
                settings: synth_engine_v2::inserts::CrossoverSplitterSettings {
                    frequency: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "CrossoverSplitter",
                            "frequency",
                            diagnostics,
                        )?),
                        parameter("frequency"),
                        diagnostics,
                    )?,
                    low_gain: quantity(
                        NormalizedValue::new(authored(
                            "CrossoverSplitter",
                            "low_gain",
                            diagnostics,
                        )?),
                        parameter("low_gain"),
                        diagnostics,
                    )?,
                    high_gain: quantity(
                        NormalizedValue::new(authored(
                            "CrossoverSplitter",
                            "high_gain",
                            diagnostics,
                        )?),
                        parameter("high_gain"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("CrossoverSplitter", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::FrequencyShifter => {
            if !audit_parameters(
                module,
                &declarations,
                &["shift", "mix", "mode"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::FrequencyShifter {
                settings: synth_engine_v2::inserts::FrequencyShifterSettings {
                    shift: quantity(
                        synth_engine_v2::quantities::Hertz::new(authored(
                            "FrequencyShifter",
                            "shift",
                            diagnostics,
                        )?),
                        parameter("shift"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("FrequencyShifter", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                    mode: quantity(
                        NormalizedValue::new(authored("FrequencyShifter", "mode", diagnostics)?),
                        parameter("mode"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::ModalResonator => {
            if !audit_parameters(
                module,
                &declarations,
                &["base_note", "spread", "modes", "decay", "brightness", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let saved = authored("ModalResonator", "base_note", diagnostics)?;
            if saved.fract() != 0.0 {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("base_note"),
                    LoweringReason::UnsupportedParameterValue {
                        value: saved.to_string(),
                    },
                ));
                return None;
            }
            let base_note = quantity(
                synth_engine_v2::quantities::MidiNote::new(saved as u8),
                parameter("base_note"),
                diagnostics,
            )?;
            let saved = authored("ModalResonator", "modes", diagnostics)?;
            if saved.fract() != 0.0 {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("modes"),
                    LoweringReason::UnsupportedParameterValue {
                        value: saved.to_string(),
                    },
                ));
                return None;
            }
            let modes = synth_engine_v2::inserts::NodeVoiceCount::new(saved as u8);
            Some(IrNodeKind::ModalResonator {
                settings: synth_engine_v2::inserts::ModalResonatorSettings {
                    base_note,
                    spread: quantity(
                        NormalizedValue::new(authored("ModalResonator", "spread", diagnostics)?),
                        parameter("spread"),
                        diagnostics,
                    )?,
                    modes,
                    decay: quantity(
                        NormalizedValue::new(authored("ModalResonator", "decay", diagnostics)?),
                        parameter("decay"),
                        diagnostics,
                    )?,
                    brightness: quantity(
                        NormalizedValue::new(authored(
                            "ModalResonator",
                            "brightness",
                            diagnostics,
                        )?),
                        parameter("brightness"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("ModalResonator", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::BbdDelay => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "time",
                    "feedback",
                    "tone",
                    "wow_flutter",
                    "clock_noise",
                    "mix",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::BbdDelay {
                settings: synth_engine_v2::inserts::BbdDelaySettings {
                    time: quantity(
                        synth_engine_v2::quantities::Seconds::new(authored(
                            "BbdDelay",
                            "time",
                            diagnostics,
                        )?),
                        parameter("time"),
                        diagnostics,
                    )?,
                    feedback: quantity(
                        NormalizedValue::new(authored("BbdDelay", "feedback", diagnostics)?),
                        parameter("feedback"),
                        diagnostics,
                    )?,
                    tone: quantity(
                        NormalizedValue::new(authored("BbdDelay", "tone", diagnostics)?),
                        parameter("tone"),
                        diagnostics,
                    )?,
                    wow_flutter: quantity(
                        NormalizedValue::new(authored("BbdDelay", "wow_flutter", diagnostics)?),
                        parameter("wow_flutter"),
                        diagnostics,
                    )?,
                    clock_noise: quantity(
                        NormalizedValue::new(authored("BbdDelay", "clock_noise", diagnostics)?),
                        parameter("clock_noise"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("BbdDelay", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::ReverseGateReverb => {
            if !audit_parameters(
                module,
                &declarations,
                &["window", "mode", "trigger", "threshold", "gate_time", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key =
                choice_or_declared_default(module, &declarations, "mode", &parameter, diagnostics)?;
            let Some(mode) = synth_engine_v2::inserts::ReverseGateMode::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("mode"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let key = choice_or_declared_default(
                module,
                &declarations,
                "trigger",
                &parameter,
                diagnostics,
            )?;
            let Some(trigger) = synth_engine_v2::inserts::ReverseGateTrigger::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("trigger"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            Some(IrNodeKind::ReverseGateReverb {
                settings: synth_engine_v2::inserts::ReverseGateReverbSettings {
                    window: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "ReverseGateReverb",
                            "window",
                            diagnostics,
                        )?),
                        parameter("window"),
                        diagnostics,
                    )?,
                    mode,
                    trigger,
                    threshold: quantity(
                        synth_engine_v2::quantities::Decibels::new(authored(
                            "ReverseGateReverb",
                            "threshold",
                            diagnostics,
                        )?),
                        parameter("threshold"),
                        diagnostics,
                    )?,
                    gate_time: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "ReverseGateReverb",
                            "gate_time",
                            diagnostics,
                        )?),
                        parameter("gate_time"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("ReverseGateReverb", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::GranularFx => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "buffer",
                    "grain_size",
                    "density",
                    "position",
                    "pos_spread",
                    "pitch_spread",
                    "pan_spread",
                    "freeze",
                    "mix",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let freeze = authored("Granular FX", "freeze", diagnostics)? > 0.5;
            Some(IrNodeKind::GranularFx {
                settings: synth_engine_v2::inserts::GranularFxSettings {
                    buffer: quantity(
                        synth_engine_v2::quantities::Seconds::new(authored(
                            "Granular FX",
                            "buffer",
                            diagnostics,
                        )?),
                        parameter("buffer"),
                        diagnostics,
                    )?,
                    grain_size: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "Granular FX",
                            "grain_size",
                            diagnostics,
                        )?),
                        parameter("grain_size"),
                        diagnostics,
                    )?,
                    density: quantity(
                        NormalizedValue::new(authored("Granular FX", "density", diagnostics)?),
                        parameter("density"),
                        diagnostics,
                    )?,
                    position: quantity(
                        NormalizedValue::new(authored("Granular FX", "position", diagnostics)?),
                        parameter("position"),
                        diagnostics,
                    )?,
                    pos_spread: quantity(
                        NormalizedValue::new(authored("Granular FX", "pos_spread", diagnostics)?),
                        parameter("pos_spread"),
                        diagnostics,
                    )?,
                    pitch_spread: quantity(
                        NormalizedValue::new(authored("Granular FX", "pitch_spread", diagnostics)?),
                        parameter("pitch_spread"),
                        diagnostics,
                    )?,
                    pan_spread: quantity(
                        NormalizedValue::new(authored("Granular FX", "pan_spread", diagnostics)?),
                        parameter("pan_spread"),
                        diagnostics,
                    )?,
                    freeze,
                    mix: quantity(
                        NormalizedValue::new(authored("Granular FX", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::ShimmerReverb => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "room_size",
                    "decay",
                    "damping",
                    "pre_delay",
                    "pitch",
                    "shimmer",
                    "mix",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            diagnostics.push(LoweringDiagnostic::unrepresented(
                subject(),
                LoweringReason::ShimmerFeedback,
            ));
            Some(IrNodeKind::ShimmerReverb {
                settings: synth_engine_v2::inserts::ShimmerReverbSettings {
                    room_size: quantity(
                        NormalizedValue::new(authored("ShimmerReverb", "room_size", diagnostics)?),
                        parameter("room_size"),
                        diagnostics,
                    )?,
                    decay: quantity(
                        NormalizedValue::new(authored("ShimmerReverb", "decay", diagnostics)?),
                        parameter("decay"),
                        diagnostics,
                    )?,
                    damping: quantity(
                        NormalizedValue::new(authored("ShimmerReverb", "damping", diagnostics)?),
                        parameter("damping"),
                        diagnostics,
                    )?,
                    pre_delay: quantity(
                        synth_engine_v2::quantities::Seconds::new(authored(
                            "ShimmerReverb",
                            "pre_delay",
                            diagnostics,
                        )?),
                        parameter("pre_delay"),
                        diagnostics,
                    )?,
                    pitch: quantity(
                        synth_engine_v2::quantities::Semitones::new(authored(
                            "ShimmerReverb",
                            "pitch",
                            diagnostics,
                        )?),
                        parameter("pitch"),
                        diagnostics,
                    )?,
                    shimmer: quantity(
                        NormalizedValue::new(authored("ShimmerReverb", "shimmer", diagnostics)?),
                        parameter("shimmer"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("ShimmerReverb", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::Convolver => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "ir_type",
                    "decay",
                    "mix",
                    "brightness",
                    "dynamic",
                    "pre_delay",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "ir_type",
                &parameter,
                diagnostics,
            )?;
            let Some(ir_type) = synth_engine_v2::inserts::ImpulseResponse::ALL
                .into_iter()
                .find(|ir| ir.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("ir_type"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let decay = quantity(
                synth_engine_v2::inserts::ConvolverDecay::new(authored(
                    "Convolver",
                    "decay",
                    diagnostics,
                )?),
                parameter("decay"),
                diagnostics,
            )?;
            let decay = if (decay.as_f32() - 1.0).abs() > 0.01 {
                decay
            } else {
                synth_engine_v2::inserts::ConvolverDecay::FULL
            };
            Some(IrNodeKind::Convolver {
                settings: synth_engine_v2::inserts::ConvolverSettings {
                    ir_type,
                    mix: quantity(
                        NormalizedValue::new(authored("Convolver", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                    pre_delay: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "Convolver",
                            "pre_delay",
                            diagnostics,
                        )?),
                        parameter("pre_delay"),
                        diagnostics,
                    )?,
                    decay,
                    brightness: quantity(
                        NormalizedValue::new(authored("Convolver", "brightness", diagnostics)?),
                        parameter("brightness"),
                        diagnostics,
                    )?,
                    dynamic: quantity(
                        NormalizedValue::new(authored("Convolver", "dynamic", diagnostics)?),
                        parameter("dynamic"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::PhaseVocoder => {
            if !audit_parameters(
                module,
                &declarations,
                &["fft_size", "mix", "freeze", "pitch_shift"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "fft_size",
                &parameter,
                diagnostics,
            )?;
            let Some(fft_size) = synth_engine_v2::inserts::FftSizeOption::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("fft_size"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            diagnostics.push(LoweringDiagnostic::unrepresented(
                subject(),
                LoweringReason::SpectralReconstruction,
            ));
            Some(IrNodeKind::PhaseVocoder {
                settings: synth_engine_v2::inserts::PhaseVocoderSettings {
                    fft_size,
                    mix: quantity(
                        NormalizedValue::new(authored("PhaseVocoder", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                    freeze: authored("PhaseVocoder", "freeze", diagnostics)? >= 0.5,
                    pitch_shift: quantity(
                        synth_engine_v2::quantities::Semitones::new(authored(
                            "PhaseVocoder",
                            "pitch_shift",
                            diagnostics,
                        )?),
                        parameter("pitch_shift"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::SpectralBlur => {
            if !audit_parameters(
                module,
                &declarations,
                &["fft_size", "mix", "freeze", "blur_time", "blur_freq"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "fft_size",
                &parameter,
                diagnostics,
            )?;
            let Some(fft_size) = synth_engine_v2::inserts::FftSizeOption::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("fft_size"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            diagnostics.push(LoweringDiagnostic::unrepresented(
                subject(),
                LoweringReason::SpectralReconstruction,
            ));
            Some(IrNodeKind::SpectralBlur {
                settings: synth_engine_v2::inserts::SpectralBlurSettings {
                    fft_size,
                    mix: quantity(
                        NormalizedValue::new(authored("SpectralBlur", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                    freeze: authored("SpectralBlur", "freeze", diagnostics)? >= 0.5,
                    blur_time: quantity(
                        NormalizedValue::new(authored("SpectralBlur", "blur_time", diagnostics)?),
                        parameter("blur_time"),
                        diagnostics,
                    )?,
                    blur_freq: quantity(
                        NormalizedValue::new(authored("SpectralBlur", "blur_freq", diagnostics)?),
                        parameter("blur_freq"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::Vocoder => {
            if !audit_parameters(
                module,
                &declarations,
                &["order", "window_size", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            Some(IrNodeKind::Vocoder {
                settings: synth_engine_v2::inserts::VocoderSettings {
                    order: quantity(
                        NormalizedValue::new(authored("Vocoder", "order", diagnostics)?),
                        parameter("order"),
                        diagnostics,
                    )?,
                    window_size: quantity(
                        synth_engine_v2::quantities::Milliseconds::new(authored(
                            "Vocoder",
                            "window_size",
                            diagnostics,
                        )?),
                        parameter("window_size"),
                        diagnostics,
                    )?,
                    mix: quantity(
                        NormalizedValue::new(authored("Vocoder", "mix", diagnostics)?),
                        parameter("mix"),
                        diagnostics,
                    )?,
                },
            })
        }
        ModuleType::MidSide => {
            if !audit_parameters(
                module,
                &declarations,
                &["width", "mid_gain", "side_gain", "rotation", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let gain = |key, diagnostics: &mut Vec<LoweringDiagnostic>| {
                let db = synth_core::Decibels::new(authored("Mid/Side", key, diagnostics)?);
                quantity(
                    synth_engine_v2::quantities::Gain::new(db.to_linear()),
                    parameter(key),
                    diagnostics,
                )
            };
            Some(IrNodeKind::MidSide {
                width: quantity(
                    NormalizedValue::new(authored("Mid/Side", "width", diagnostics)?),
                    parameter("width"),
                    diagnostics,
                )?,
                mid_gain: gain("mid_gain", diagnostics)?,
                side_gain: gain("side_gain", diagnostics)?,
                rotation: quantity(
                    synth_engine_v2::controller::BipolarValue::new(authored(
                        "Mid/Side",
                        "rotation",
                        diagnostics,
                    )?),
                    parameter("rotation"),
                    diagnostics,
                )?,
                mix: quantity(
                    NormalizedValue::new(authored("Mid/Side", "mix", diagnostics)?),
                    parameter("mix"),
                    diagnostics,
                )?,
            })
        }
        ModuleType::TiltEq => {
            if !audit_parameters(
                module,
                &declarations,
                &["tilt", "center_freq", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let tilt = authored("Tilt EQ", "tilt", diagnostics)?;
            let center = authored("Tilt EQ", "center_freq", diagnostics)?;
            Some(IrNodeKind::TiltEq {
                tilt: quantity(
                    synth_engine_v2::controller::BipolarValue::new(tilt),
                    parameter("tilt"),
                    diagnostics,
                )?,
                center: quantity(
                    CutoffFrequency::new(center),
                    parameter("center_freq"),
                    diagnostics,
                )?,
                mix: quantity(
                    NormalizedValue::new(authored("Tilt EQ", "mix", diagnostics)?),
                    parameter("mix"),
                    diagnostics,
                )?,
            })
        }
        ModuleType::Distortion => {
            // `bit_depth` is read by V1's bitcrush mode alone; consumed so a non-finite one
            // is still refused, and inert under the one mode carried.
            if !audit_parameters(
                module,
                &declarations,
                &["type", "drive", "tone", "mix", "bit_depth"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let mode =
                choice_or_declared_default(module, &declarations, "type", &parameter, diagnostics)?;
            if mode != synth_core::DistortionMode::SoftClip.id() {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("type"),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "a distortion mode other than soft clip, whose law V2 has \
                                     not carried",
                        owner: "P08-R002, before the first lowering consumer of this saved route",
                    },
                ));
                return None;
            }
            let drive = level("drive", diagnostics)?;
            let tone = level("tone", diagnostics)?;
            let mix = level("mix", diagnostics)?;
            Some(IrNodeKind::Distortion { drive, tone, mix })
        }
        ModuleType::Delay => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "mode",
                    "time",
                    "time_left",
                    "time_right",
                    "feedback",
                    "mix",
                    "tone",
                    "tempo_sync",
                    "sync_division",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let mode =
                choice_or_declared_default(module, &declarations, "mode", &parameter, diagnostics)?;
            let mode = match mode.as_str() {
                "mono" => synth_engine_v2::inserts::DelayMode::Mono,
                "stereo" => synth_engine_v2::inserts::DelayMode::Stereo,
                "ping_pong" => synth_engine_v2::inserts::DelayMode::PingPong,
                _ => {
                    diagnostics.push(LoweringDiagnostic::refused(
                        parameter("mode"),
                        LoweringReason::UnsupportedParameterValue {
                            value: mode.to_string(),
                        },
                    ));
                    return None;
                }
            };
            let synced = v1_value(module, &declarations, "tempo_sync", &parameter, diagnostics)?;
            let sync_division = if synced != 0.0 {
                let division = v1_value(
                    module,
                    &declarations,
                    "sync_division",
                    &parameter,
                    diagnostics,
                )?;
                Some(quantity(
                    synth_engine_v2::quantities::BeatDivision::new(division),
                    parameter("sync_division"),
                    diagnostics,
                )?)
            } else {
                None
            };
            let time_left =
                delay_time(module, &declarations, "time_left", &parameter, diagnostics)?;
            let time_right =
                delay_time(module, &declarations, "time_right", &parameter, diagnostics)?;
            let feedback = v1_value(module, &declarations, "feedback", &parameter, diagnostics)?;
            let feedback = quantity(
                synth_engine_v2::quantities::DelayFeedback::new(feedback),
                parameter("feedback"),
                diagnostics,
            )?;
            let mix = level("mix", diagnostics)?;
            let tone = level("tone", diagnostics)?;
            Some(IrNodeKind::Delay {
                sync_division,
                mode,
                time_left,
                time_right,
                feedback,
                mix,
                tone,
            })
        }
        other => {
            diagnostics.push(LoweringDiagnostic::refused(
                subject(),
                LoweringReason::UnsupportedModuleType { module_type: other },
            ));
            return None;
        }
    };
    if let Some(kind) = &result {
        record_native_dsp_differences(kind, false, false, false, subject, diagnostics);
    }
    result
}

/// Emit explicit `Unrepresented` diagnostics whenever a lowered V2 node intentionally diverges
/// from legacy V1 DSP behavior so V1 parity comparison never claims `Fidelity::Faithful`.
fn record_native_dsp_differences(
    kind: &IrNodeKind,
    vowel_cv_connected: bool,
    pitch_cv_connected: bool,
    clock_connected: bool,
    subject: &(impl Fn() -> ProjectSubject + ?Sized),
    diagnostics: &mut Vec<LoweringDiagnostic>,
) {
    let mut emit = |capability: &'static str| {
        diagnostics.push(LoweringDiagnostic::unrepresented(
            subject(),
            LoweringReason::NativeDspBehavior { capability },
        ));
    };
    match kind {
        IrNodeKind::Compressor { .. } => emit("v1_compressor_silence_envelope_init"),
        IrNodeKind::Waveshaper { settings } => match settings.curve {
            synth_engine_v2::inserts::WaveshaperCurve::Chebyshev => {
                emit("v1_waveshaper_chebyshev_zero_dc");
            }
            synth_engine_v2::inserts::WaveshaperCurve::Fold => {
                emit("v1_foldback_analytical_folding");
            }
            _ => {}
        },
        IrNodeKind::FoldbackDistortion { .. } => emit("v1_foldback_analytical_folding"),
        IrNodeKind::Flanger { .. } => emit("v1_flanger_delay_line_headroom"),
        IrNodeKind::FrequencyShifter { .. } => emit("v1_frequency_shifter_hilbert_order"),
        IrNodeKind::BbdDelay { .. } => emit("v1_bbd_delay_headroom_and_reset"),
        IrNodeKind::PhaseVocoder { .. } => emit("v1_phase_vocoder_phase_and_freeze"),
        IrNodeKind::ShimmerReverb { .. } => emit("v1_shimmer_reverb_pitch_shifter_and_sample_rate"),
        IrNodeKind::ReverseGateReverb { settings }
            if settings.trigger == synth_engine_v2::inserts::ReverseGateTrigger::Threshold =>
        {
            emit("v1_reverse_gate_stereo_rms_and_window");
        }
        IrNodeKind::GranularFx { settings } => {
            emit("v1_granular_fx_cursor_relative_position_and_reset");
            if settings.freeze {
                emit("v1_granular_fx_initial_freeze_capture");
            }
        }
        IrNodeKind::Convolver { .. } => emit("v1_convolver_stereo_rms_and_sample_rate"),
        IrNodeKind::Vocoder { settings }
            if ((settings.window_size.as_f32() * 0.001 * 192_000.0) as usize) > 2048 =>
        {
            emit("v1_vocoder_sample_rate_window");
        }
        IrNodeKind::BodyResonance { .. } => emit("v1_body_resonance_bandpass_zeros"),
        IrNodeKind::FormantFilter { .. } => emit("v1_formant_filter_bandwidth_and_cv"),
        IrNodeKind::AmFormant { .. } => {
            emit("v1_am_formant_nyquist_modulator_suppression");
            if vowel_cv_connected {
                emit("v1_am_formant_per_sample_vowel_cv");
            }
        }
        IrNodeKind::Wavetable { .. } => emit("v1_wavetable_nyquist_suppression"),
        IrNodeKind::RingMod { settings } => {
            emit("v1_ring_mod_nyquist_carrier_suppression");
            if settings.carrier_wave == synth_engine_v2::voice::Waveform::DsfSaw {
                emit("v1_ring_mod_bandlimited_dsf_saw");
            }
        }
        IrNodeKind::SubOscillator { .. } => emit("v1_sub_oscillator_nyquist_suppression"),
        IrNodeKind::Noise { settings }
            if settings.color == synth_engine_v2::voice::NoiseColor::Brown =>
        {
            emit("v1_brown_noise_sample_rate_scaling");
        }
        IrNodeKind::MechanicalNoise { .. } => emit("v1_mechanical_noise_cutoff_and_key_up"),
        IrNodeKind::KineticModulator { .. } => emit("v1_kinetic_modulator_velocity_and_idle"),
        IrNodeKind::Fooglers { .. } => emit("v1_fooglers_trigger_and_damping"),
        IrNodeKind::PadSynth { .. } => emit("v1_pad_synth_pitch_scaling"),
        IrNodeKind::MathOscillator { settings } => match settings.algorithm {
            synth_engine_v2::voice::MathAlgo::Logistic => {
                emit("v1_math_oscillator_logistic_init");
            }
            synth_engine_v2::voice::MathAlgo::SuperSaw => {
                emit("v1_math_oscillator_super_saw_detune");
            }
            _ => {}
        },
        IrNodeKind::BeatDetector { .. } => emit("v1_beat_detector_envelope_filter"),
        IrNodeKind::PitchTracker { .. } => emit("v1_pitch_tracker_confidence_and_gate"),
        IrNodeKind::Euclidean { .. } => emit("v1_euclidean_step_order_and_external_gate"),
        IrNodeKind::TuringMachine { settings }
            if settings.range.as_f32() > 0.5 || clock_connected =>
        {
            emit("v1_turing_machine_range_and_external_gate");
        }
        IrNodeKind::VocalTract { .. } => emit("v1_vocal_tract_sample_rate_and_pitch_snap"),
        IrNodeKind::SpatialPanner { .. } => emit("v1_spatial_panner_sample_rate_and_cv"),
        IrNodeKind::VoiceSynth { .. } => {
            emit("v1_voice_synth_formant_bandwidth");
            if vowel_cv_connected {
                emit("v1_voice_synth_mid_quantum_block_norm");
            }
        }
        IrNodeKind::SidOscillator { settings } => {
            let seq_len = usize::from(settings.seq_len.as_u8()).min(settings.waveform_steps.len());
            let pure_triangle = if seq_len > 0 {
                settings.waveform_steps[..seq_len]
                    .iter()
                    .any(|step| (step.as_u8() & 0xF) == 1)
            } else {
                settings.triangle && !settings.sawtooth && !settings.pulse && !settings.noise
            };
            if pure_triangle {
                emit("v1_sid_oscillator_triangle_blamp");
            }
        }
        IrNodeKind::GranularOsc { settings } => {
            emit("v1_granular_osc_mono_pan_normalization");
            if settings.source != synth_engine_v2::voice::GrainSource::Noise {
                emit("v1_granular_osc_nyquist_suppression");
            }
            if settings.freeze {
                emit("v1_granular_osc_freeze_playhead");
            }
        }
        _ => {}
    }
    if pitch_cv_connected
        && matches!(
            kind,
            IrNodeKind::SubOscillator { .. }
                | IrNodeKind::AdditiveOsc { .. }
                | IrNodeKind::AmFormant { .. }
                | IrNodeKind::RingMod { .. }
                | IrNodeKind::Wavetable { .. }
                | IrNodeKind::PadSynth { .. }
                | IrNodeKind::FractalOsc { .. }
                | IrNodeKind::GranularOsc { .. }
        )
    {
        emit("v1_pitch_cv_extended_octave_range");
    }
}

/// One side's delay time as V1 resolves it at load: the side's own key where the patch
/// saves one, else the `time` link macro where it saves that — V1 applies a module's saved
/// keys in their map's order, `time` before `time_left` and `time_right`, so the side's key
/// wins where both exist — else V1's declared default for the side. Each is clamped into
/// V1's own range by `v1_value`, which is the type's domain.
fn delay_time(
    module: &ModuleState,
    declarations: &ModuleDescriptor,
    side: &str,
    parameter: &impl Fn(&str) -> ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<synth_engine_v2::quantities::DelayTime> {
    let key = if module.parameters.contains_key(side) || !module.parameters.contains_key("time") {
        side
    } else {
        "time"
    };
    let seconds = v1_value(module, declarations, key, parameter, diagnostics)?;
    quantity(
        synth_engine_v2::quantities::DelayTime::new(seconds),
        parameter(side),
        diagnostics,
    )
}

/// The node kind and execution scope one saved module lowers to.
///
/// The scope is the module's, not the graph's. Every DSP stage of a voice patch is per-voice
/// — an oscillator's phase, a filter's state and an envelope's position all belong to one
/// note — and only the terminating output is global. Declaring them all `Global`, as an
/// earlier revision did, would make one set of state serve every note the moment scope is
/// used for instantiation.
fn lower_module(
    instrument: InstrumentId,
    id: ModuleId,
    node: NodeId,
    module: &ModuleState,
    patched: &HashMap<ModuleId, HashSet<String>>,
    rhythm_tempo: Option<synth_core::Bpm>,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<(IrNodeKind, ExecutionScope)> {
    let subject = || ProjectSubject::Module {
        instrument,
        module: id,
    };
    let parameter = |key: &str| ProjectSubject::Parameter {
        instrument,
        module: id,
        parameter: key.to_owned(),
    };

    // V1's own declaration of this module type: the source of every default and every clamp
    // below. A type with no voice module has no declarations and no V2 counterpart either.
    let Some((_, declarations)) = crate::module_factory::create_voice_module(module.module_type)
    else {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::UnsupportedModuleType {
                module_type: module.module_type,
            },
        ));
        return None;
    };

    let voice_value = |key: &str, diagnostics: &mut Vec<LoweringDiagnostic>| {
        // These setters keep the scalar even outside the advertised knob range.
        if matches!(
            (module.module_type, key),
            (ModuleType::MechanicalNoise, "duration" | "cutoff" | "level")
                | (ModuleType::PadSynth, "base_freq")
                | (ModuleType::GranularOsc, "grain_size" | "level")
                | (
                    ModuleType::SidOscillator | ModuleType::MathOscillator,
                    "level"
                )
                | (
                    ModuleType::Fof | ModuleType::VoiceSynth,
                    "vibrato_rate" | "vibrato_depth" | "unison_detune"
                )
                | (ModuleType::BodyResonance, "freq")
                | (ModuleType::LadderFilter, "drive")
        ) && let SavedFloat::Value(value) = float(module, key)
        {
            if value < 0.0
                && matches!(
                    key,
                    "duration" | "cutoff" | "freq" | "base_freq" | "grain_size" | "vibrato_rate"
                )
            {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter(key),
                    LoweringReason::UnsupportedParameterValue {
                        value: value.to_string(),
                    },
                ));
                return None;
            }
            return Some(value);
        }
        v1_value(module, &declarations, key, &parameter, diagnostics)
    };
    // Preserve integral register values before a descriptor's f32 clamp could round them.
    let integer = |key: &str, max: u32, diagnostics: &mut Vec<LoweringDiagnostic>| {
        let value = match module.parameters.get(key) {
            Some(ParamValue::Int(v)) => f64::from(*v),
            Some(ParamValue::Float(v)) => f64::from(*v),
            _ => f64::from(voice_value(key, diagnostics)?),
        };
        let min = if matches!(key, "seq_rate" | "noise_seed" | "steps") {
            1.0
        } else {
            0.0
        };
        if value.fract() != 0.0 || !(min..=f64::from(max)).contains(&value) {
            diagnostics.push(LoweringDiagnostic::refused(
                parameter(key),
                LoweringReason::UnsupportedParameterValue {
                    value: value.to_string(),
                },
            ));
            return None;
        }
        Some(value as u32)
    };
    let byte = |key: &str, max: u8, diagnostics: &mut Vec<LoweringDiagnostic>| {
        u8::try_from(integer(key, u32::from(max), diagnostics)?).ok()
    };

    let lowered = match module.module_type {
        ModuleType::Oscillator => {
            if !audit_parameters(
                module,
                &declarations,
                &["waveform", "level", "uni_phase"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }

            // An absent `waveform` is whatever V1's own descriptor declares as the default —
            // read from it rather than transcribed, so that if V1's default moves, this moves
            // with it instead of lowering the old waveform silently. A squash review found a
            // literal here.
            let waveform = choice_or_declared_default(
                module,
                &declarations,
                "waveform",
                &parameter,
                diagnostics,
            )?;
            // `P04-R003` is discharged for the sawtooth: V2 now has one. Every *other*
            // waveform is still a node kind that does not exist, rather than a parameter V2
            // chose not to read, so it is refused by name.
            let oscillator = match waveform.as_str() {
                "sine" => Waveform::Sine,
                "sawtooth" => Waveform::Saw,
                _ => {
                    diagnostics.push(LoweringDiagnostic::refused(
                        parameter("waveform"),
                        LoweringReason::UnsupportedParameterValue { value: waveform },
                    ));
                    return None;
                }
            };
            // V1's descriptor default is 1.0 — full phase randomisation on note-on — so an
            // omitted key is the *most* audible setting rather than the neutral one.
            if !require_neutral(
                module,
                &declarations,
                "uni_phase",
                0.0,
                &parameter,
                diagnostics,
            ) {
                return None;
            }

            // V1 clamps the level it renders into `[0, 2]`, so a saved `-1` is silence there
            // and would be an inverted full-scale sine here. The clamp is applied first, for
            // the same reason the filter's resonance clamp is.
            let amplitude = v1_value(module, &declarations, "level", &parameter, diagnostics)?;
            let amplitude = quantity(Amplitude::new(amplitude), parameter("level"), diagnostics)?;
            (
                match oscillator {
                    Waveform::Sine => IrNodeKind::Sine {
                        frequency: placeholder_frequency(),
                        amplitude,
                    },
                    Waveform::Saw => IrNodeKind::Saw {
                        frequency: placeholder_frequency(),
                        amplitude,
                    },
                },
                ExecutionScope::Voice,
            )
        }

        ModuleType::BodyResonance => {
            if !audit_parameters(
                module,
                &declarations,
                &["freq", "resonance", "size", "bright", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::BodyResonance {
                    settings: synth_engine_v2::voice::BodyResonanceSettings {
                        freq: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "freq",
                                diagnostics,
                            )?),
                            parameter("freq"),
                            diagnostics,
                        )?,
                        resonance: quantity(
                            NormalizedValue::new(voice_value("resonance", diagnostics)?),
                            parameter("resonance"),
                            diagnostics,
                        )?,
                        size: quantity(
                            NormalizedValue::new(voice_value("size", diagnostics)?),
                            parameter("size"),
                            diagnostics,
                        )?,
                        bright: quantity(
                            NormalizedValue::new(voice_value("bright", diagnostics)?),
                            parameter("bright"),
                            diagnostics,
                        )?,
                        mix: quantity(
                            NormalizedValue::new(voice_value("mix", diagnostics)?),
                            parameter("mix"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::VectorMixer => {
            if !audit_parameters(module, &declarations, &["x", "y"], &parameter, diagnostics) {
                return None;
            }
            (
                IrNodeKind::VectorMixer {
                    x: quantity(
                        synth_engine_v2::controller::BipolarValue::new(voice_value(
                            "x",
                            diagnostics,
                        )?),
                        parameter("x"),
                        diagnostics,
                    )?,
                    y: quantity(
                        synth_engine_v2::controller::BipolarValue::new(voice_value(
                            "y",
                            diagnostics,
                        )?),
                        parameter("y"),
                        diagnostics,
                    )?,
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::LadderFilter => {
            if !audit_parameters(
                module,
                &declarations,
                &["cutoff", "resonance", "drive"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::LadderFilter {
                    settings: synth_engine_v2::voice::LadderFilterSettings {
                        cutoff: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "cutoff",
                                diagnostics,
                            )?),
                            parameter("cutoff"),
                            diagnostics,
                        )?,
                        resonance: quantity(
                            NormalizedValue::new(voice_value("resonance", diagnostics)?),
                            parameter("resonance"),
                            diagnostics,
                        )?,
                        drive: quantity(
                            synth_engine_v2::quantities::Gain::new(voice_value(
                                "drive",
                                diagnostics,
                            )?),
                            parameter("drive"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::FormantFilter => {
            if !audit_parameters(
                module,
                &declarations,
                &["vowel", "cutoff", "resonance", "mix"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::FormantFilter {
                    settings: synth_engine_v2::voice::FormantFilterSettings {
                        vowel: quantity(
                            NormalizedValue::new(voice_value("vowel", diagnostics)?),
                            parameter("vowel"),
                            diagnostics,
                        )?,
                        cutoff: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "cutoff",
                                diagnostics,
                            )?),
                            parameter("cutoff"),
                            diagnostics,
                        )?,
                        resonance: quantity(
                            NormalizedValue::new(voice_value("resonance", diagnostics)?),
                            parameter("resonance"),
                            diagnostics,
                        )?,
                        mix: quantity(
                            NormalizedValue::new(voice_value("mix", diagnostics)?),
                            parameter("mix"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::DriftGenerator => {
            if !audit_parameters(
                module,
                &declarations,
                &["rate", "depth", "smoothness"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::DriftGenerator {
                    settings: synth_engine_v2::voice::DriftGeneratorSettings {
                        seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(u64::from(
                            node.as_raw(),
                        )),
                        rate: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "rate",
                                diagnostics,
                            )?),
                            parameter("rate"),
                            diagnostics,
                        )?,
                        depth: quantity(
                            NormalizedValue::new(voice_value("depth", diagnostics)?),
                            parameter("depth"),
                            diagnostics,
                        )?,
                        smoothness: quantity(
                            NormalizedValue::new(voice_value("smoothness", diagnostics)?),
                            parameter("smoothness"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::SubOscillator => {
            if !audit_parameters(
                module,
                &declarations,
                &["waveform", "octave", "level", "glide_time"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "waveform",
                &parameter,
                diagnostics,
            )?;
            let Some(waveform) = synth_engine_v2::voice::SubOscWaveform::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("waveform"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let key = choice_or_declared_default(
                module,
                &declarations,
                "octave",
                &parameter,
                diagnostics,
            )?;
            let Some(octave) = (match key.as_str() {
                "minus1" => Some(synth_engine_v2::voice::SubOscOctave::MinusOne),
                "minus2" => Some(synth_engine_v2::voice::SubOscOctave::MinusTwo),
                _ => None,
            }) else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("octave"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let glide = voice_value("glide_time", diagnostics)?;
            if glide != 0.0 {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("glide_time"),
                    LoweringReason::UnsupportedParameterValue {
                        value: glide.to_string(),
                    },
                ));
                return None;
            }
            (
                IrNodeKind::SubOscillator {
                    settings: synth_engine_v2::voice::SubOscillatorSettings {
                        waveform,
                        octave,
                        level: quantity(
                            synth_engine_v2::quantities::Gain::new(voice_value(
                                "level",
                                diagnostics,
                            )?),
                            parameter("level"),
                            diagnostics,
                        )?,
                        glide_time: quantity(
                            Seconds::new(glide),
                            parameter("glide_time"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::AdditiveOsc => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "tilt",
                    "odd_even",
                    "brightness",
                    "stretch",
                    "randomize",
                    "level",
                    "glide_time",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let glide = voice_value("glide_time", diagnostics)?;
            if glide != 0.0 {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("glide_time"),
                    LoweringReason::UnsupportedParameterValue {
                        value: glide.to_string(),
                    },
                ));
                return None;
            }
            (
                IrNodeKind::AdditiveOsc {
                    settings: synth_engine_v2::voice::AdditiveOscSettings {
                        tilt: quantity(
                            NormalizedValue::new(voice_value("tilt", diagnostics)?),
                            parameter("tilt"),
                            diagnostics,
                        )?,
                        odd_even: quantity(
                            NormalizedValue::new(voice_value("odd_even", diagnostics)?),
                            parameter("odd_even"),
                            diagnostics,
                        )?,
                        brightness: quantity(
                            NormalizedValue::new(voice_value("brightness", diagnostics)?),
                            parameter("brightness"),
                            diagnostics,
                        )?,
                        stretch: quantity(
                            NormalizedValue::new(voice_value("stretch", diagnostics)?),
                            parameter("stretch"),
                            diagnostics,
                        )?,
                        randomize: quantity(
                            NormalizedValue::new(voice_value("randomize", diagnostics)?),
                            parameter("randomize"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                        glide_time: quantity(
                            Seconds::new(glide),
                            parameter("glide_time"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::AmFormant => {
            if !audit_parameters(
                module,
                &declarations,
                &["vowel", "carrier_ratio", "depth", "level"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::AmFormant {
                    settings: synth_engine_v2::voice::AmFormantSettings {
                        vowel: quantity(
                            NormalizedValue::new(voice_value("vowel", diagnostics)?),
                            parameter("vowel"),
                            diagnostics,
                        )?,
                        carrier_ratio: quantity(
                            NormalizedValue::new(voice_value("carrier_ratio", diagnostics)?),
                            parameter("carrier_ratio"),
                            diagnostics,
                        )?,
                        depth: quantity(
                            NormalizedValue::new(voice_value("depth", diagnostics)?),
                            parameter("depth"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::RingMod => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "carrier_freq",
                    "carrier_wave",
                    "mix",
                    "freq_ratio",
                    "key_track",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "carrier_wave",
                &parameter,
                diagnostics,
            )?;
            let Some(carrier_wave) = synth_engine_v2::voice::Waveform::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("carrier_wave"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::RingMod {
                    settings: synth_engine_v2::voice::RingModSettings {
                        carrier_freq: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "carrier_freq",
                                diagnostics,
                            )?),
                            parameter("carrier_freq"),
                            diagnostics,
                        )?,
                        carrier_wave,
                        mix: quantity(
                            NormalizedValue::new(voice_value("mix", diagnostics)?),
                            parameter("mix"),
                            diagnostics,
                        )?,
                        freq_ratio: quantity(
                            NormalizedValue::new(voice_value("freq_ratio", diagnostics)?),
                            parameter("freq_ratio"),
                            diagnostics,
                        )?,
                        key_track: quantity(
                            NormalizedValue::new(voice_value("key_track", diagnostics)?),
                            parameter("key_track"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::MechanicalNoise => {
            if !audit_parameters(
                module,
                &declarations,
                &["type", "duration", "cutoff", "vel_sens", "level"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key =
                choice_or_declared_default(module, &declarations, "type", &parameter, diagnostics)?;
            let Some(noise_type) = synth_engine_v2::voice::MechanicalNoiseType::ALL
                .into_iter()
                .find(|choice| choice.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("type"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::MechanicalNoise {
                    settings: synth_engine_v2::voice::MechanicalNoiseSettings {
                        seed: synth_engine_v2::voice::VoiceNoiseSeed::from_identity(u64::from(
                            node.as_raw(),
                        )),
                        noise_type,
                        duration: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "duration",
                                diagnostics,
                            )?),
                            parameter("duration"),
                            diagnostics,
                        )?,
                        cutoff: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "cutoff",
                                diagnostics,
                            )?),
                            parameter("cutoff"),
                            diagnostics,
                        )?,
                        vel_sens: quantity(
                            NormalizedValue::new(voice_value("vel_sens", diagnostics)?),
                            parameter("vel_sens"),
                            diagnostics,
                        )?,
                        level: quantity(
                            synth_engine_v2::quantities::Gain::new(voice_value(
                                "level",
                                diagnostics,
                            )?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::KineticModulator => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "duration",
                    "curve",
                    "overshoot",
                    "loop_mode",
                    "bipolar",
                    "retrigger",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "curve",
                &parameter,
                diagnostics,
            )?;
            let Some(curve) = synth_engine_v2::voice::EasingCurve::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("curve"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let key = choice_or_declared_default(
                module,
                &declarations,
                "loop_mode",
                &parameter,
                diagnostics,
            )?;
            let Some(loop_mode) = synth_engine_v2::voice::KineticLoopMode::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("loop_mode"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::KineticModulator {
                    settings: synth_engine_v2::voice::KineticModulatorSettings {
                        duration: quantity(
                            synth_engine_v2::quantities::Seconds::new(voice_value(
                                "duration",
                                diagnostics,
                            )?),
                            parameter("duration"),
                            diagnostics,
                        )?,
                        curve,
                        overshoot: quantity(
                            NormalizedValue::new(voice_value("overshoot", diagnostics)?),
                            parameter("overshoot"),
                            diagnostics,
                        )?,
                        loop_mode,
                        bipolar: voice_value("bipolar", diagnostics)? > 0.5,
                        retrigger: voice_value("retrigger", diagnostics)? > 0.5,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::Fooglers => {
            if !audit_parameters(
                module,
                &declarations,
                &["tap1", "tap2", "feedback", "damping", "level"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::Fooglers {
                    settings: synth_engine_v2::voice::FooglersSettings {
                        tap1: quantity(
                            NormalizedValue::new(voice_value("tap1", diagnostics)?),
                            parameter("tap1"),
                            diagnostics,
                        )?,
                        tap2: quantity(
                            NormalizedValue::new(voice_value("tap2", diagnostics)?),
                            parameter("tap2"),
                            diagnostics,
                        )?,
                        feedback: quantity(
                            NormalizedValue::new(voice_value("feedback", diagnostics)?),
                            parameter("feedback"),
                            diagnostics,
                        )?,
                        damping: quantity(
                            NormalizedValue::new(voice_value("damping", diagnostics)?),
                            parameter("damping"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::LaSynth => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "attack_type",
                    "attack_time",
                    "attack_level",
                    "x_fade_time",
                    "brightness",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::LaSynth {
                    settings: synth_engine_v2::voice::LaSynthSettings {
                        attack_type: quantity(
                            NormalizedValue::new(voice_value("attack_type", diagnostics)?),
                            parameter("attack_type"),
                            diagnostics,
                        )?,
                        attack_time: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "attack_time",
                                diagnostics,
                            )?),
                            parameter("attack_time"),
                            diagnostics,
                        )?,
                        attack_level: quantity(
                            NormalizedValue::new(voice_value("attack_level", diagnostics)?),
                            parameter("attack_level"),
                            diagnostics,
                        )?,
                        x_fade_time: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "x_fade_time",
                                diagnostics,
                            )?),
                            parameter("x_fade_time"),
                            diagnostics,
                        )?,
                        brightness: quantity(
                            NormalizedValue::new(voice_value("brightness", diagnostics)?),
                            parameter("brightness"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::PadSynth => {
            if !audit_parameters(
                module,
                &declarations,
                &["bandwidth", "tilt", "detune", "base_freq", "level"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::PadSynth {
                    settings: synth_engine_v2::voice::PadSynthSettings {
                        bandwidth: quantity(
                            NormalizedValue::new(voice_value("bandwidth", diagnostics)?),
                            parameter("bandwidth"),
                            diagnostics,
                        )?,
                        tilt: quantity(
                            NormalizedValue::new(voice_value("tilt", diagnostics)?),
                            parameter("tilt"),
                            diagnostics,
                        )?,
                        detune: quantity(
                            NormalizedValue::new(voice_value("detune", diagnostics)?),
                            parameter("detune"),
                            diagnostics,
                        )?,
                        base_freq: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "base_freq",
                                diagnostics,
                            )?),
                            parameter("base_freq"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::ChaoticOsc => {
            if !audit_parameters(
                module,
                &declarations,
                &["system", "rate", "chaos", "depth"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "system",
                &parameter,
                diagnostics,
            )?;
            let Some(system) = synth_engine_v2::voice::ChaoticSystem::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("system"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::ChaoticOsc {
                    settings: synth_engine_v2::voice::ChaoticOscSettings {
                        system,
                        rate: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "rate",
                                diagnostics,
                            )?),
                            parameter("rate"),
                            diagnostics,
                        )?,
                        chaos: quantity(
                            NormalizedValue::new(voice_value("chaos", diagnostics)?),
                            parameter("chaos"),
                            diagnostics,
                        )?,
                        depth: quantity(
                            NormalizedValue::new(voice_value("depth", diagnostics)?),
                            parameter("depth"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::MathOscillator => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "algorithm",
                    "frequency",
                    "param_a",
                    "param_b",
                    "param_c",
                    "level",
                    "glide_time",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "algorithm",
                &parameter,
                diagnostics,
            )?;
            let Some(algorithm) = synth_engine_v2::voice::MathAlgo::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("algorithm"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::MathOscillator {
                    settings: synth_engine_v2::voice::MathOscillatorSettings {
                        algorithm,
                        frequency: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "frequency",
                                diagnostics,
                            )?),
                            parameter("frequency"),
                            diagnostics,
                        )?,
                        param_a: quantity(
                            NormalizedValue::new(voice_value("param_a", diagnostics)?),
                            parameter("param_a"),
                            diagnostics,
                        )?,
                        param_b: quantity(
                            NormalizedValue::new(voice_value("param_b", diagnostics)?),
                            parameter("param_b"),
                            diagnostics,
                        )?,
                        param_c: quantity(
                            NormalizedValue::new(voice_value("param_c", diagnostics)?),
                            parameter("param_c"),
                            diagnostics,
                        )?,
                        level: quantity(
                            synth_engine_v2::quantities::Gain::new(voice_value(
                                "level",
                                diagnostics,
                            )?),
                            parameter("level"),
                            diagnostics,
                        )?,
                        glide_time: {
                            let glide = voice_value("glide_time", diagnostics)?;
                            if glide != 0.0 {
                                diagnostics.push(LoweringDiagnostic::refused(
                                    parameter("glide_time"),
                                    LoweringReason::UnsupportedParameterValue {
                                        value: glide.to_string(),
                                    },
                                ));
                                return None;
                            }
                            quantity(
                                synth_engine_v2::quantities::Seconds::new(glide),
                                parameter("glide_time"),
                                diagnostics,
                            )?
                        },
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::BeatDetector => {
            if !audit_parameters(
                module,
                &declarations,
                &["sensitivity", "filter_freq", "hold_time"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::BeatDetector {
                    settings: synth_engine_v2::voice::BeatDetectorSettings {
                        sensitivity: quantity(
                            NormalizedValue::new(voice_value("sensitivity", diagnostics)?),
                            parameter("sensitivity"),
                            diagnostics,
                        )?,
                        filter_freq: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "filter_freq",
                                diagnostics,
                            )?),
                            parameter("filter_freq"),
                            diagnostics,
                        )?,
                        hold_time: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "hold_time",
                                diagnostics,
                            )?),
                            parameter("hold_time"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::PitchTracker => {
            if !audit_parameters(
                module,
                &declarations,
                &["sensitivity", "min_freq", "max_freq", "smoothing"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::PitchTracker {
                    settings: synth_engine_v2::voice::PitchTrackerSettings {
                        sensitivity: quantity(
                            NormalizedValue::new(voice_value("sensitivity", diagnostics)?),
                            parameter("sensitivity"),
                            diagnostics,
                        )?,
                        min_freq: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "min_freq",
                                diagnostics,
                            )?),
                            parameter("min_freq"),
                            diagnostics,
                        )?,
                        max_freq: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "max_freq",
                                diagnostics,
                            )?),
                            parameter("max_freq"),
                            diagnostics,
                        )?,
                        smoothing: quantity(
                            NormalizedValue::new(voice_value("smoothing", diagnostics)?),
                            parameter("smoothing"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::KeyboardPanner => {
            if !audit_parameters(
                module,
                &declarations,
                &["spread", "center", "curve", "invert"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            // The saved panner accepts the two exact polarity indices as well as named choices.
            let invert = match module.parameters.get("invert") {
                Some(ParamValue::Float(0.0) | ParamValue::Int(0)) => {
                    synth_engine_v2::voice::Polarity::Normal
                }
                Some(ParamValue::Float(1.0) | ParamValue::Int(1)) => {
                    synth_engine_v2::voice::Polarity::Inverted
                }
                _ => {
                    let key = choice_or_declared_default(
                        module,
                        &declarations,
                        "invert",
                        &parameter,
                        diagnostics,
                    )?;
                    match key.as_str() {
                        "normal" => synth_engine_v2::voice::Polarity::Normal,
                        "inverted" => synth_engine_v2::voice::Polarity::Inverted,
                        _ => {
                            diagnostics.push(LoweringDiagnostic::refused(
                                parameter("invert"),
                                LoweringReason::UnsupportedParameterValue { value: key },
                            ));
                            return None;
                        }
                    }
                }
            };
            (
                IrNodeKind::KeyboardPanner {
                    settings: synth_engine_v2::voice::KeyboardPannerSettings {
                        spread: quantity(
                            NormalizedValue::new(voice_value("spread", diagnostics)?),
                            parameter("spread"),
                            diagnostics,
                        )?,
                        center: quantity(
                            synth_engine_v2::quantities::MidiNote::new(byte(
                                "center",
                                127,
                                diagnostics,
                            )?),
                            parameter("center"),
                            diagnostics,
                        )?,
                        curve: quantity(
                            synth_engine_v2::controller::BipolarValue::new(voice_value(
                                "curve",
                                diagnostics,
                            )?),
                            parameter("curve"),
                            diagnostics,
                        )?,
                        invert,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::FractalOsc => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "roughness",
                    "spacing",
                    "dispersion",
                    "spread",
                    "level",
                    "glide_time",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::FractalOsc {
                    settings: synth_engine_v2::voice::FractalOscSettings {
                        roughness: quantity(
                            NormalizedValue::new(voice_value("roughness", diagnostics)?),
                            parameter("roughness"),
                            diagnostics,
                        )?,
                        spacing: quantity(
                            NormalizedValue::new(voice_value("spacing", diagnostics)?),
                            parameter("spacing"),
                            diagnostics,
                        )?,
                        dispersion: quantity(
                            NormalizedValue::new(voice_value("dispersion", diagnostics)?),
                            parameter("dispersion"),
                            diagnostics,
                        )?,
                        spread: quantity(
                            NormalizedValue::new(voice_value("spread", diagnostics)?),
                            parameter("spread"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                        glide_time: {
                            let glide = voice_value("glide_time", diagnostics)?;
                            if glide != 0.0 {
                                diagnostics.push(LoweringDiagnostic::refused(
                                    parameter("glide_time"),
                                    LoweringReason::UnsupportedParameterValue {
                                        value: glide.to_string(),
                                    },
                                ));
                                return None;
                            }
                            quantity(
                                synth_engine_v2::quantities::Seconds::new(glide),
                                parameter("glide_time"),
                                diagnostics,
                            )?
                        },
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::Euclidean => {
            let Some(tempo) = rhythm_tempo else {
                diagnostics.push(LoweringDiagnostic::refused(
                    subject(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "voice rhythm clocks require one known project tempo",
                        owner: "project transport tempo automation",
                    },
                ));
                return None;
            };
            if !audit_parameters(
                module,
                &declarations,
                &["steps", "pulses", "rotation", "swing"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let tempo = quantity(
                synth_engine_v2::tempo::Bpm::try_from(f64::from(tempo.as_f32())),
                subject(),
                diagnostics,
            )?;
            (
                IrNodeKind::Euclidean {
                    settings: synth_engine_v2::voice::EuclideanSettings {
                        tempo,
                        steps: synth_engine_v2::voice::StepCount::new(byte(
                            "steps",
                            32,
                            diagnostics,
                        )?),
                        pulses: synth_engine_v2::voice::StepCount::new(byte(
                            "pulses",
                            32,
                            diagnostics,
                        )?),
                        rotation: synth_engine_v2::voice::StepCount::new(byte(
                            "rotation",
                            31,
                            diagnostics,
                        )?),
                        swing: quantity(
                            NormalizedValue::new(voice_value("swing", diagnostics)?),
                            parameter("swing"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::RandomGates => {
            let Some(tempo) = rhythm_tempo else {
                diagnostics.push(LoweringDiagnostic::refused(
                    subject(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "voice rhythm clocks require one known project tempo",
                        owner: "project transport tempo automation",
                    },
                ));
                return None;
            };
            if !audit_parameters(
                module,
                &declarations,
                &["density", "seed", "burst", "gate_len"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            diagnostics.push(LoweringDiagnostic::unrepresented(
                subject(),
                LoweringReason::RandomGateSequence,
            ));
            let tempo = quantity(
                synth_engine_v2::tempo::Bpm::try_from(f64::from(tempo.as_f32())),
                subject(),
                diagnostics,
            )?;
            (
                IrNodeKind::RandomGates {
                    settings: synth_engine_v2::voice::RandomGatesSettings {
                        tempo,
                        density: quantity(
                            NormalizedValue::new(voice_value("density", diagnostics)?),
                            parameter("density"),
                            diagnostics,
                        )?,
                        seed: synth_engine_v2::voice::VoiceNoiseSeed::new(integer(
                            "seed",
                            u32::MAX,
                            diagnostics,
                        )?),
                        burst: quantity(
                            NormalizedValue::new(voice_value("burst", diagnostics)?),
                            parameter("burst"),
                            diagnostics,
                        )?,
                        gate_len: quantity(
                            NormalizedValue::new(voice_value("gate_len", diagnostics)?),
                            parameter("gate_len"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::TuringMachine => {
            let Some(tempo) = rhythm_tempo else {
                diagnostics.push(LoweringDiagnostic::refused(
                    subject(),
                    LoweringReason::OwnedByLaterPhase {
                        capability: "voice rhythm clocks require one known project tempo",
                        owner: "project transport tempo automation",
                    },
                ));
                return None;
            };
            let tempo = quantity(
                synth_engine_v2::tempo::Bpm::try_from(f64::from(tempo.as_f32())),
                subject(),
                diagnostics,
            )?;
            if !audit_parameters(
                module,
                &declarations,
                &["mutation", "range", "scale", "length"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "scale",
                &parameter,
                diagnostics,
            )?;
            let Some(scale) = synth_engine_v2::voice::TuringScale::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("scale"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::TuringMachine {
                    settings: synth_engine_v2::voice::TuringMachineSettings {
                        tempo,
                        mutation: quantity(
                            NormalizedValue::new(voice_value("mutation", diagnostics)?),
                            parameter("mutation"),
                            diagnostics,
                        )?,
                        range: quantity(
                            NormalizedValue::new(voice_value("range", diagnostics)?),
                            parameter("range"),
                            diagnostics,
                        )?,
                        scale,
                        length: synth_engine_v2::voice::StepCount::new(
                            if byte("length", 16, diagnostics)? > 12 {
                                16
                            } else {
                                8
                            },
                        ),
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::GranularOsc => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "grain_size",
                    "density",
                    "position",
                    "pos_spread",
                    "pitch_spread",
                    "pan_spread",
                    "freeze",
                    "window",
                    "source",
                    "level",
                    "glide_time",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "window",
                &parameter,
                diagnostics,
            )?;
            let Some(window) = synth_engine_v2::voice::GrainWindow::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("window"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let key = choice_or_declared_default(
                module,
                &declarations,
                "source",
                &parameter,
                diagnostics,
            )?;
            let Some(source) = synth_engine_v2::voice::GrainSource::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("source"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::GranularOsc {
                    settings: synth_engine_v2::voice::GranularOscSettings {
                        grain_size: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "grain_size",
                                diagnostics,
                            )?),
                            parameter("grain_size"),
                            diagnostics,
                        )?,
                        density: quantity(
                            NormalizedValue::new(voice_value("density", diagnostics)?),
                            parameter("density"),
                            diagnostics,
                        )?,
                        position: quantity(
                            NormalizedValue::new(voice_value("position", diagnostics)?),
                            parameter("position"),
                            diagnostics,
                        )?,
                        pos_spread: quantity(
                            NormalizedValue::new(voice_value("pos_spread", diagnostics)?),
                            parameter("pos_spread"),
                            diagnostics,
                        )?,
                        pitch_spread: quantity(
                            NormalizedValue::new(voice_value("pitch_spread", diagnostics)?),
                            parameter("pitch_spread"),
                            diagnostics,
                        )?,
                        pan_spread: quantity(
                            NormalizedValue::new(voice_value("pan_spread", diagnostics)?),
                            parameter("pan_spread"),
                            diagnostics,
                        )?,
                        freeze: voice_value("freeze", diagnostics)? > 0.5,
                        window,
                        source,
                        level: quantity(
                            synth_engine_v2::quantities::Gain::new(voice_value(
                                "level",
                                diagnostics,
                            )?),
                            parameter("level"),
                            diagnostics,
                        )?,
                        glide_time: {
                            let glide = voice_value("glide_time", diagnostics)?;
                            if glide != 0.0 {
                                diagnostics.push(LoweringDiagnostic::refused(
                                    parameter("glide_time"),
                                    LoweringReason::UnsupportedParameterValue {
                                        value: glide.to_string(),
                                    },
                                ));
                                return None;
                            }
                            quantity(
                                synth_engine_v2::quantities::Seconds::new(glide),
                                parameter("glide_time"),
                                diagnostics,
                            )?
                        },
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::VocalTract => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "tongue",
                    "constriction",
                    "lips",
                    "length",
                    "nasality",
                    "breathiness",
                    "level",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::VocalTract {
                    settings: synth_engine_v2::voice::VocalTractSettings {
                        tongue: quantity(
                            NormalizedValue::new(voice_value("tongue", diagnostics)?),
                            parameter("tongue"),
                            diagnostics,
                        )?,
                        constriction: quantity(
                            NormalizedValue::new(voice_value("constriction", diagnostics)?),
                            parameter("constriction"),
                            diagnostics,
                        )?,
                        lips: quantity(
                            NormalizedValue::new(voice_value("lips", diagnostics)?),
                            parameter("lips"),
                            diagnostics,
                        )?,
                        length: quantity(
                            NormalizedValue::new(voice_value("length", diagnostics)?),
                            parameter("length"),
                            diagnostics,
                        )?,
                        nasality: quantity(
                            NormalizedValue::new(voice_value("nasality", diagnostics)?),
                            parameter("nasality"),
                            diagnostics,
                        )?,
                        breathiness: quantity(
                            NormalizedValue::new(voice_value("breathiness", diagnostics)?),
                            parameter("breathiness"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::SpatialPanner => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "x",
                    "y",
                    "z",
                    "diffusion",
                    "er_level",
                    "direct_level",
                    "absorption",
                    "air_absorption",
                    "distance",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::SpatialPanner {
                    settings: synth_engine_v2::voice::SpatialPannerSettings {
                        x: quantity(
                            synth_engine_v2::controller::BipolarValue::new(voice_value(
                                "x",
                                diagnostics,
                            )?),
                            parameter("x"),
                            diagnostics,
                        )?,
                        y: quantity(
                            synth_engine_v2::controller::BipolarValue::new(voice_value(
                                "y",
                                diagnostics,
                            )?),
                            parameter("y"),
                            diagnostics,
                        )?,
                        z: quantity(
                            synth_engine_v2::controller::BipolarValue::new(voice_value(
                                "z",
                                diagnostics,
                            )?),
                            parameter("z"),
                            diagnostics,
                        )?,
                        diffusion: quantity(
                            NormalizedValue::new(voice_value("diffusion", diagnostics)?),
                            parameter("diffusion"),
                            diagnostics,
                        )?,
                        er_level: quantity(
                            NormalizedValue::new(voice_value("er_level", diagnostics)?),
                            parameter("er_level"),
                            diagnostics,
                        )?,
                        direct_level: quantity(
                            NormalizedValue::new(voice_value("direct_level", diagnostics)?),
                            parameter("direct_level"),
                            diagnostics,
                        )?,
                        absorption: quantity(
                            NormalizedValue::new(voice_value("absorption", diagnostics)?),
                            parameter("absorption"),
                            diagnostics,
                        )?,
                        air_absorption: quantity(
                            NormalizedValue::new(voice_value("air_absorption", diagnostics)?),
                            parameter("air_absorption"),
                            diagnostics,
                        )?,
                        distance: quantity(
                            NormalizedValue::new(voice_value("distance", diagnostics)?),
                            parameter("distance"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::Fof => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "vowel",
                    "formant_shift",
                    "skirt",
                    "bandwidth",
                    "breathiness",
                    "vibrato_rate",
                    "vibrato_depth",
                    "unison_voices",
                    "unison_detune",
                    "unison_spread",
                    "level",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::Fof {
                    settings: synth_engine_v2::voice::FofSettings {
                        vowel: quantity(
                            NormalizedValue::new(voice_value("vowel", diagnostics)?),
                            parameter("vowel"),
                            diagnostics,
                        )?,
                        formant_shift: quantity(
                            NormalizedValue::new(voice_value("formant_shift", diagnostics)?),
                            parameter("formant_shift"),
                            diagnostics,
                        )?,
                        skirt: quantity(
                            NormalizedValue::new(voice_value("skirt", diagnostics)?),
                            parameter("skirt"),
                            diagnostics,
                        )?,
                        bandwidth: quantity(
                            NormalizedValue::new(voice_value("bandwidth", diagnostics)?),
                            parameter("bandwidth"),
                            diagnostics,
                        )?,
                        breathiness: quantity(
                            NormalizedValue::new(voice_value("breathiness", diagnostics)?),
                            parameter("breathiness"),
                            diagnostics,
                        )?,
                        vibrato_rate: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "vibrato_rate",
                                diagnostics,
                            )?),
                            parameter("vibrato_rate"),
                            diagnostics,
                        )?,
                        vibrato_depth: quantity(
                            synth_engine_v2::quantities::PitchCents::new(voice_value(
                                "vibrato_depth",
                                diagnostics,
                            )?),
                            parameter("vibrato_depth"),
                            diagnostics,
                        )?,
                        unison_voices: quantity(
                            NormalizedValue::new(voice_value("unison_voices", diagnostics)?),
                            parameter("unison_voices"),
                            diagnostics,
                        )?,
                        unison_detune: quantity(
                            synth_engine_v2::quantities::PitchCents::new(voice_value(
                                "unison_detune",
                                diagnostics,
                            )?),
                            parameter("unison_detune"),
                            diagnostics,
                        )?,
                        unison_spread: quantity(
                            NormalizedValue::new(voice_value("unison_spread", diagnostics)?),
                            parameter("unison_spread"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::VoiceSynth => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "vowel",
                    "formant_shift",
                    "breathiness",
                    "open_quotient",
                    "tilt",
                    "vibrato_rate",
                    "vibrato_depth",
                    "unison_voices",
                    "unison_detune",
                    "unison_spread",
                    "level",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::VoiceSynth {
                    settings: synth_engine_v2::voice::VoiceSynthSettings {
                        vowel: quantity(
                            NormalizedValue::new(voice_value("vowel", diagnostics)?),
                            parameter("vowel"),
                            diagnostics,
                        )?,
                        formant_shift: quantity(
                            NormalizedValue::new(voice_value("formant_shift", diagnostics)?),
                            parameter("formant_shift"),
                            diagnostics,
                        )?,
                        breathiness: quantity(
                            NormalizedValue::new(voice_value("breathiness", diagnostics)?),
                            parameter("breathiness"),
                            diagnostics,
                        )?,
                        open_quotient: quantity(
                            NormalizedValue::new(voice_value("open_quotient", diagnostics)?),
                            parameter("open_quotient"),
                            diagnostics,
                        )?,
                        tilt: quantity(
                            NormalizedValue::new(voice_value("tilt", diagnostics)?),
                            parameter("tilt"),
                            diagnostics,
                        )?,
                        vibrato_rate: quantity(
                            synth_engine_v2::quantities::Hertz::new(voice_value(
                                "vibrato_rate",
                                diagnostics,
                            )?),
                            parameter("vibrato_rate"),
                            diagnostics,
                        )?,
                        vibrato_depth: quantity(
                            synth_engine_v2::quantities::PitchCents::new(voice_value(
                                "vibrato_depth",
                                diagnostics,
                            )?),
                            parameter("vibrato_depth"),
                            diagnostics,
                        )?,
                        unison_voices: quantity(
                            NormalizedValue::new(voice_value("unison_voices", diagnostics)?),
                            parameter("unison_voices"),
                            diagnostics,
                        )?,
                        unison_detune: quantity(
                            synth_engine_v2::quantities::PitchCents::new(voice_value(
                                "unison_detune",
                                diagnostics,
                            )?),
                            parameter("unison_detune"),
                            diagnostics,
                        )?,
                        unison_spread: quantity(
                            NormalizedValue::new(voice_value("unison_spread", diagnostics)?),
                            parameter("unison_spread"),
                            diagnostics,
                        )?,
                        level: quantity(
                            NormalizedValue::new(voice_value("level", diagnostics)?),
                            parameter("level"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::SidOscillator => {
            if !audit_parameters(
                module,
                &declarations,
                &[
                    "noise_seed",
                    "freq_reg",
                    "pw_reg",
                    "seq_len",
                    "seq_rate",
                    "seq_step_0",
                    "seq_step_1",
                    "seq_step_2",
                    "seq_step_3",
                    "seq_step_4",
                    "seq_step_5",
                    "seq_step_6",
                    "seq_step_7",
                    "seq_step_8",
                    "seq_step_9",
                    "seq_step_10",
                    "seq_step_11",
                    "seq_step_12",
                    "seq_step_13",
                    "seq_step_14",
                    "seq_step_15",
                    "seq_freq_mask",
                    "seq_step_freq_0",
                    "seq_step_freq_1",
                    "seq_step_freq_2",
                    "seq_step_freq_3",
                    "seq_step_freq_4",
                    "seq_step_freq_5",
                    "seq_step_freq_6",
                    "seq_step_freq_7",
                    "seq_step_freq_8",
                    "seq_step_freq_9",
                    "seq_step_freq_10",
                    "seq_step_freq_11",
                    "seq_step_freq_12",
                    "seq_step_freq_13",
                    "seq_step_freq_14",
                    "seq_step_freq_15",
                    "triangle",
                    "sawtooth",
                    "pulse",
                    "noise",
                    "track_pitch",
                    "test",
                    "ring_mod",
                    "hard_sync",
                    "model",
                    "clock",
                    "quality",
                    "dc_block",
                    "level",
                    "glide_time",
                    "seq_loop",
                ],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let key = choice_or_declared_default(
                module,
                &declarations,
                "model",
                &parameter,
                diagnostics,
            )?;
            let Some(model) = synth_engine_v2::voice::SidModel::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("model"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let key = choice_or_declared_default(
                module,
                &declarations,
                "clock",
                &parameter,
                diagnostics,
            )?;
            let Some(clock) = synth_engine_v2::voice::SidClock::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("clock"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            let key = choice_or_declared_default(
                module,
                &declarations,
                "quality",
                &parameter,
                diagnostics,
            )?;
            let Some(quality) = synth_engine_v2::voice::SidQuality::ALL
                .into_iter()
                .find(|x| x.id() == key)
            else {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("quality"),
                    LoweringReason::UnsupportedParameterValue { value: key },
                ));
                return None;
            };
            (
                IrNodeKind::SidOscillator {
                    settings: synth_engine_v2::voice::SidOscillatorSettings {
                        noise_seed: quantity(
                            synth_engine_v2::voice::SidNoiseSeed::new(integer(
                                "noise_seed",
                                8388607,
                                diagnostics,
                            )?),
                            parameter("noise_seed"),
                            diagnostics,
                        )?,
                        freq_reg: synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                            "freq_reg",
                            65535,
                            diagnostics,
                        )?)
                        .ok()?,
                        pw_reg: synth_engine_v2::voice::SidPulseWidthRegister::try_from(integer(
                            "pw_reg",
                            4095,
                            diagnostics,
                        )?)
                        .ok()?,
                        seq_len: synth_engine_v2::voice::SidSequenceLength::try_from(byte(
                            "seq_len",
                            16,
                            diagnostics,
                        )?)
                        .ok()?,
                        seq_rate: synth_engine_v2::voice::SidSequenceRate::try_from(byte(
                            "seq_rate",
                            16,
                            diagnostics,
                        )?)
                        .ok()?,
                        waveform_steps: [
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_0",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_1",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_2",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_3",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_4",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_5",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_6",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_7",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_8",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_9",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_10",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_11",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_12",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_13",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_14",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidWaveformMask::try_from(byte(
                                "seq_step_15",
                                15,
                                diagnostics,
                            )?)
                            .ok()?,
                        ],
                        seq_freq_mask: synth_engine_v2::voice::SidFrequencyMask::try_from(integer(
                            "seq_freq_mask",
                            65535,
                            diagnostics,
                        )?)
                        .ok()?,
                        frequency_steps: [
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_0",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_1",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_2",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_3",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_4",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_5",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_6",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_7",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_8",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_9",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_10",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_11",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_12",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_13",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_14",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                            synth_engine_v2::voice::SidFrequencyRegister::try_from(integer(
                                "seq_step_freq_15",
                                65535,
                                diagnostics,
                            )?)
                            .ok()?,
                        ],
                        triangle: voice_value("triangle", diagnostics)? > 0.5,
                        sawtooth: voice_value("sawtooth", diagnostics)? > 0.5,
                        pulse: voice_value("pulse", diagnostics)? > 0.5,
                        noise: voice_value("noise", diagnostics)? > 0.5,
                        track_pitch: voice_value("track_pitch", diagnostics)? > 0.5,
                        test: voice_value("test", diagnostics)? > 0.5,
                        ring_mod: voice_value("ring_mod", diagnostics)? > 0.5,
                        hard_sync: voice_value("hard_sync", diagnostics)? > 0.5,
                        model,
                        clock,
                        quality,
                        dc_block: voice_value("dc_block", diagnostics)? > 0.5,
                        level: quantity(
                            synth_engine_v2::quantities::Gain::new(voice_value(
                                "level",
                                diagnostics,
                            )?),
                            parameter("level"),
                            diagnostics,
                        )?,
                        glide_time: {
                            let glide = voice_value("glide_time", diagnostics)?;
                            if glide != 0.0 {
                                diagnostics.push(LoweringDiagnostic::refused(
                                    parameter("glide_time"),
                                    LoweringReason::UnsupportedParameterValue {
                                        value: glide.to_string(),
                                    },
                                ));
                                return None;
                            }
                            quantity(
                                synth_engine_v2::quantities::Seconds::new(glide),
                                parameter("glide_time"),
                                diagnostics,
                            )?
                        },
                        seq_loop: voice_value("seq_loop", diagnostics)? > 0.5,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::EnvelopeFollower => {
            if !audit_parameters(
                module,
                &declarations,
                &["attack", "release", "sensitivity"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            (
                IrNodeKind::EnvelopeFollower {
                    settings: synth_engine_v2::voice::EnvelopeFollowerSettings {
                        attack: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "attack",
                                diagnostics,
                            )?),
                            parameter("attack"),
                            diagnostics,
                        )?,
                        release: quantity(
                            synth_engine_v2::quantities::Milliseconds::new(voice_value(
                                "release",
                                diagnostics,
                            )?),
                            parameter("release"),
                            diagnostics,
                        )?,
                        sensitivity: quantity(
                            NormalizedValue::new(voice_value("sensitivity", diagnostics)?),
                            parameter("sensitivity"),
                            diagnostics,
                        )?,
                    },
                },
                ExecutionScope::Voice,
            )
        }
        ModuleType::Filter => {
            if !audit_parameters(
                module,
                &declarations,
                &["type", "cutoff", "resonance", "env_amt"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }

            let kind =
                choice_or_declared_default(module, &declarations, "type", &parameter, diagnostics)?;
            if kind != "lowpass" {
                diagnostics.push(LoweringDiagnostic::refused(
                    parameter("type"),
                    LoweringReason::UnsupportedParameterValue { value: kind },
                ));
                return None;
            }
            // `env_amt` is read and deliberately not judged. V1 only ever multiplies it by
            // the `cutoff_cv` input, which reads zero when nothing is cabled there, so the
            // parameter is dormant in an unpatched filter whatever its value — and when a
            // project *does* cable `cutoff_cv`, V2's filter declares no such port, so the
            // cable is refused by the connection mapping. The difference lives at the cable,
            // which is what the user drew, rather than at a parameter that does nothing
            // without one.
            let _ = &patched;

            // V1 puts every cutoff it is given through `Hertz::clamp_filter`, whose range is
            // 20 Hz to 20 kHz. Passing the raw value would render a saved 30 kHz cutoff at
            // 30 kHz here and at 20 kHz there — or fail admission below Nyquist.
            let cutoff = v1_value(module, &declarations, "cutoff", &parameter, diagnostics)?;
            // V1 clamps the resonance it renders into `[0, 0.99]`, so the conversion is fed
            // the value V1 uses rather than the value the file stores. A saved `1.0` is valid
            // input that V1 plays at `0.99`; refusing it would refuse a filter V1 sounds.
            let normalised = v1_value(module, &declarations, "resonance", &parameter, diagnostics)?;
            (
                IrNodeKind::Filter {
                    cutoff: quantity(
                        CutoffFrequency::new(cutoff),
                        parameter("cutoff"),
                        diagnostics,
                    )?,
                    resonance: quantity(
                        Resonance::new(v1_quality(normalised)),
                        parameter("resonance"),
                        diagnostics,
                    )?,
                },
                ExecutionScope::Voice,
            )
        }

        ModuleType::Envelope => {
            if !audit_parameters(
                module,
                &declarations,
                &["attack", "decay", "sustain", "release", "vel_sens"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            // V1's own defaults, so an omitted key means what V1 means by omitting it.
            (
                IrNodeKind::Envelope {
                    attack: quantity(
                        Seconds::new(v1_value(
                            module,
                            &declarations,
                            "attack",
                            &parameter,
                            diagnostics,
                        )?),
                        parameter("attack"),
                        diagnostics,
                    )?,
                    decay: quantity(
                        Seconds::new(v1_value(
                            module,
                            &declarations,
                            "decay",
                            &parameter,
                            diagnostics,
                        )?),
                        parameter("decay"),
                        diagnostics,
                    )?,
                    sustain: quantity(
                        NormalizedValue::new(v1_value(
                            module,
                            &declarations,
                            "sustain",
                            &parameter,
                            diagnostics,
                        )?),
                        parameter("sustain"),
                        diagnostics,
                    )?,
                    release: quantity(
                        Seconds::new(v1_value(
                            module,
                            &declarations,
                            "release",
                            &parameter,
                            diagnostics,
                        )?),
                        parameter("release"),
                        diagnostics,
                    )?,
                    // ADR-0059: V1's `vel_sens`, the envelope's own velocity sensitivity, read
                    // with V1's default where the key is omitted.
                    velocity_sensitivity: quantity(
                        NormalizedValue::new(v1_value(
                            module,
                            &declarations,
                            "vel_sens",
                            &parameter,
                            diagnostics,
                        )?),
                        parameter("vel_sens"),
                        diagnostics,
                    )?,
                    shaping: synth_engine_v2::voice::EnvelopeShaping::LINEAR,
                },
                ExecutionScope::Voice,
            )
        }

        ModuleType::Amplifier => {
            if !audit_parameters(
                module,
                &declarations,
                &["level", "pan"],
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            // V2's amplifier multiplies its input by its control and has no level of its
            // own, so a level other than unity is a stage V2 does not have.
            if !require_neutral(module, &declarations, "level", 1.0, &parameter, diagnostics) {
                return None;
            }

            let pan = v1_value(module, &declarations, "pan", &parameter, diagnostics)?;
            let pan = quantity(
                synth_engine_v2::controller::BipolarValue::new(pan),
                parameter("pan"),
                diagnostics,
            )?;
            (
                IrNodeKind::VoiceAmplifier {
                    level: Amplitude::UNITY,
                    pan,
                    cv_bipolar: false,
                },
                ExecutionScope::Voice,
            )
        }

        ModuleType::StereoOutput => {
            if !audit_parameters(
                module,
                &declarations,
                &["master", "pan", "limit", "mute", "dither"],
                &parameter,
                diagnostics,
            ) || !require_neutral(
                module,
                &declarations,
                "dither",
                0.0,
                &parameter,
                diagnostics,
            ) {
                return None;
            }
            let master = v1_value(module, &declarations, "master", &parameter, diagnostics)?;
            let master = quantity(
                NormalizedValue::new(master),
                parameter("master"),
                diagnostics,
            )?;
            let pan = v1_value(module, &declarations, "pan", &parameter, diagnostics)?;
            let pan = quantity(
                synth_engine_v2::controller::BipolarValue::new(pan),
                parameter("pan"),
                diagnostics,
            )?;
            let muted = v1_value(module, &declarations, "mute", &parameter, diagnostics)? > 0.5;
            let limiting =
                if v1_value(module, &declarations, "limit", &parameter, diagnostics)? > 0.5 {
                    synth_engine_v2::output::OutputLimiting::SoftKnee
                } else {
                    synth_engine_v2::output::OutputLimiting::HardClamp
                };
            (
                IrNodeKind::VoiceOutput {
                    master,
                    pan,
                    muted,
                    limiting,
                    dither: false,
                },
                ExecutionScope::Voice,
            )
        }

        // `P07-S003`: V1's LFO is V2's `Lfo` kind, per voice as every voice module is. Its
        // output reaches a parameter only through a Mod Matrix slot; a cable out of it is
        // refused in `lower_connection`.
        ModuleType::Lfo => (
            super::modulation::lower_lfo_module(
                module,
                &declarations,
                &subject,
                &parameter,
                diagnostics,
            )?,
            ExecutionScope::Voice,
        ),

        other => {
            diagnostics.push(LoweringDiagnostic::refused(
                subject(),
                LoweringReason::UnsupportedModuleType { module_type: other },
            ));
            return None;
        }
    };
    let has_port = |port_name: &str| {
        patched
            .get(&id)
            .is_some_and(|ports| ports.contains(port_name))
    };
    let vowel_cv_connected = matches!(
        &lowered.0,
        IrNodeKind::VoiceSynth { .. } | IrNodeKind::AmFormant { .. }
    ) && has_port("vowel_cv");
    let pitch_cv_connected = match &lowered.0 {
        IrNodeKind::SubOscillator { .. }
        | IrNodeKind::AmFormant { .. }
        | IrNodeKind::PadSynth { .. }
        | IrNodeKind::GranularOsc { .. } => has_port("pitch_cv"),
        IrNodeKind::AdditiveOsc { .. }
        | IrNodeKind::RingMod { .. }
        | IrNodeKind::FractalOsc { .. } => has_port("freq_cv"),
        IrNodeKind::Wavetable { .. } => has_port("fm"),
        _ => false,
    };
    let clock_connected =
        matches!(&lowered.0, IrNodeKind::TuringMachine { .. }) && has_port("clock");
    record_native_dsp_differences(
        &lowered.0,
        vowel_cv_connected,
        pitch_cv_connected,
        clock_connected,
        &subject,
        diagnostics,
    );
    Some(lowered)
}

/// The edge one saved connection becomes, reporting either endpoint that does not resolve.
///
/// Returns the edge rather than adding it, because the builder is consuming: handing it out
/// and taking it back would need a `Default` it deliberately does not have.
type LoweredEdge = (
    (synth_engine_v2::ir::NodeId, PortId),
    (synth_engine_v2::ir::NodeId, PortId),
    SignalDomain,
);

fn lower_connection(
    instrument: InstrumentId,
    connection: &ConnectionState,
    identities: &ResolvedIdentities,
    modules: &[ModuleState],
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<LoweredEdge> {
    let subject = || ProjectSubject::Connection {
        instrument,
        from: connection.from.clone(),
        to: connection.to.clone(),
    };

    let Some((from_id, from_node)) = endpoint(&connection.from.0, identities) else {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::UnresolvedEndpoint {
                spelling: connection.from.0.clone(),
            },
        ));
        return None;
    };
    let Some((to_id, to_node)) = endpoint(&connection.to.0, identities) else {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::UnresolvedEndpoint {
                spelling: connection.to.0.clone(),
            },
        ));
        return None;
    };
    let _ = modules;

    // An LFO's bipolar signal is rectified by V1's amplifier control unless the amplifier is
    // set bipolar, and scaled by every other V1 control input under that input's own law,
    // none of which V2's control edge applies. The Mod Matrix path carries an LFO to a
    // parameter under a declared law (`P07-S003`); a cable does not, yet.
    if from_id.module_type == ModuleType::Lfo {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::OwnedByLaterPhase {
                capability: "a cable out of an LFO, whose signal each V1 control input scales \
                             or rectifies by its own law",
                owner: "Phase 7",
            },
        ));
        return None;
    }

    let Some(from_port) = source_port(from_id.module_type, &connection.from.1) else {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::UnknownPort {
                port: connection.from.1.clone(),
            },
        ));
        return None;
    };
    let Some((to_port, to_domain)) = destination_port(to_id.module_type, &connection.to.1) else {
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::UnknownPort {
                port: connection.to.1.clone(),
            },
        ));
        return None;
    };

    // Every outlet of these modulation sources carries a control signal.
    let from_domain = if matches!(
        from_id.module_type,
        ModuleType::BeatDetector
            | ModuleType::PitchTracker
            | ModuleType::ChaoticOsc
            | ModuleType::Euclidean
            | ModuleType::RandomGates
            | ModuleType::TuringMachine
            | ModuleType::Envelope
            | ModuleType::KineticModulator
            | ModuleType::EnvelopeFollower
            | ModuleType::DriftGenerator
    ) {
        SignalDomain::Control
    } else {
        SignalDomain::Audio
    };

    // `GraphIr::build` does not compare domains, so a cable from an oscillator into a control
    // input would build cleanly here and be refused much later by `compile`, with the
    // lowering already reporting success. Comparing them here is what keeps the refusal
    // attached to the connection the user authored.
    if from_domain != to_domain {
        let name = |domain: SignalDomain| match domain {
            SignalDomain::Audio => "audio",
            SignalDomain::Control => "control",
            SignalDomain::Gate => "gate",
            _ => "another domain",
        };
        diagnostics.push(LoweringDiagnostic::refused(
            subject(),
            LoweringReason::DomainMismatch {
                port: connection.to.1.clone(),
                expected: name(to_domain),
                found: name(from_domain),
            },
        ));
        return None;
    }

    Some(((from_node, from_port), (to_node, to_port), from_domain))
}

/// The connection that closes a cycle, if the lowered edges contain one.
///
/// A depth-first walk marking nodes grey while they are on the stack: an edge into a grey
/// node is a back edge, and that edge is the one the user can act on. Iterative rather than
/// recursive, because a patch's depth is the user's to choose and a stack overflow is not a
/// diagnostic.
fn cycle_closing_connection<T>(edges: &[(NodeId, NodeId, T)]) -> Option<&T> {
    #[derive(Clone, Copy, PartialEq)]
    enum Mark {
        Unseen,
        OnStack,
        Done,
    }

    let mut nodes: Vec<NodeId> = Vec::new();
    for (from, to, _) in edges {
        for node in [from, to] {
            if !nodes.contains(node) {
                nodes.push(*node);
            }
        }
    }
    let mut marks = vec![Mark::Unseen; nodes.len()];
    let index_of = |node: NodeId, nodes: &[NodeId]| nodes.iter().position(|n| *n == node);

    for start in 0..nodes.len() {
        if marks[start] != Mark::Unseen {
            continue;
        }
        // Each stack entry is a node plus how many of its outgoing edges have been taken.
        let mut stack: Vec<(usize, usize)> = vec![(start, 0)];
        marks[start] = Mark::OnStack;
        while let Some((node, taken)) = stack.pop() {
            let outgoing: Vec<&(NodeId, NodeId, T)> = edges
                .iter()
                .filter(|(from, _, _)| *from == nodes[node])
                .collect();
            if taken >= outgoing.len() {
                marks[node] = Mark::Done;
                continue;
            }
            stack.push((node, taken + 1));
            let (_, to, connection) = outgoing[taken];
            let Some(next) = index_of(*to, &nodes) else {
                continue;
            };
            match marks[next] {
                Mark::OnStack => return Some(connection),
                Mark::Done => {}
                Mark::Unseen => {
                    marks[next] = Mark::OnStack;
                    stack.push((next, 0));
                }
            }
        }
    }
    None
}

/// Resolve one endpoint's module spelling.
fn endpoint(
    spelling: &str,
    identities: &ResolvedIdentities,
) -> Option<(ModuleId, synth_engine_v2::ir::NodeId)> {
    let id: ModuleId = spelling.parse().ok()?;
    identities.node_for(id).map(|node| (id, node))
}

/// Which port a saved source-port name is, on the kind that carries it.
///
/// The kind matters: V2's `Output` node declares no output at all, so a cable leaving a
/// `StereoOutput` names a port that does not exist. Accepting it here let `GraphIr::build`
/// raise `NotASource` instead, which this module could only report against the *instrument* —
/// naming neither the cable the user drew nor the reason.
fn source_port(module_type: ModuleType, name: &str) -> Option<PortId> {
    match (module_type, name) {
        (ModuleType::StereoOutput, _) => None,
        (ModuleType::BeatDetector | ModuleType::PitchTracker, "gate") => Some(PortId::new(1)),
        (ModuleType::Fof, "out_l") => Some(PortId::new(1)),
        (ModuleType::Fof, "out_r") => Some(PortId::new(2)),
        (ModuleType::VoiceSynth, "out_l") => Some(PortId::new(1)),
        (ModuleType::VoiceSynth, "out_r") => Some(PortId::new(2)),
        (ModuleType::SidOscillator, "msb") => Some(PortId::new(1)),
        (ModuleType::PitchTracker, "pitch_cv") => Some(PortId::FIRST),
        (
            ModuleType::SpatialPanner | ModuleType::KeyboardPanner | ModuleType::FractalOsc,
            "out_l",
        ) => Some(PortId::FIRST),
        (
            ModuleType::SpatialPanner | ModuleType::KeyboardPanner | ModuleType::FractalOsc,
            "out_r",
        ) => Some(PortId::new(1)),
        (ModuleType::SpatialPanner | ModuleType::KeyboardPanner | ModuleType::FractalOsc, _) => {
            None
        }
        (ModuleType::Euclidean | ModuleType::RandomGates, "gate")
        | (ModuleType::TuringMachine, "pitch") => Some(PortId::FIRST),
        (ModuleType::Euclidean, "accent")
        | (ModuleType::RandomGates, "cv")
        | (ModuleType::TuringMachine, "gate") => Some(PortId::new(1)),
        (ModuleType::ChaoticOsc, "out_y") => Some(PortId::new(1)),
        (
            ModuleType::Euclidean
            | ModuleType::TuringMachine
            | ModuleType::RandomGates
            | ModuleType::PitchTracker,
            _,
        ) => None,
        (_, "out") => Some(PortId::FIRST),
        _ => None,
    }
}

/// Which port a saved destination-port name is, and what domain that port carries.
fn destination_port(module_type: ModuleType, name: &str) -> Option<(PortId, SignalDomain)> {
    match (module_type, name) {
        (ModuleType::Amplifier, "cv") => Some((
            synth_engine_v2::node::AMPLIFIER_CONTROL,
            SignalDomain::Control,
        )),
        (ModuleType::PadSynth | ModuleType::SubOscillator | ModuleType::AmFormant, "pitch_cv") => {
            Some((PortId::new(0), SignalDomain::Control))
        }
        (ModuleType::SubOscillator | ModuleType::MechanicalNoise, "level_cv") => {
            Some((PortId::new(1), SignalDomain::Control))
        }
        (ModuleType::AdditiveOsc, "freq_cv") => Some((PortId::new(0), SignalDomain::Control)),
        (ModuleType::AmFormant | ModuleType::FormantFilter, "vowel_cv") => {
            Some((PortId::new(1), SignalDomain::Control))
        }
        (ModuleType::MechanicalNoise, "trigger") => Some((PortId::new(0), SignalDomain::Control)),
        (
            ModuleType::RingMod
            | ModuleType::LadderFilter
            | ModuleType::FormantFilter
            | ModuleType::BodyResonance
            | ModuleType::EnvelopeFollower
            | ModuleType::Filter
            | ModuleType::Amplifier
            | ModuleType::StereoOutput,
            "in",
        ) => Some((PortId::new(0), SignalDomain::Audio)),
        (ModuleType::StereoOutput, "in_l") => Some((PortId::new(1), SignalDomain::Audio)),
        (ModuleType::StereoOutput, "in_r") => Some((PortId::new(2), SignalDomain::Audio)),
        (ModuleType::RingMod, "freq_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::VectorMixer, "in_a") => Some((PortId::new(0), SignalDomain::Audio)),
        (ModuleType::VectorMixer, "in_b") => Some((PortId::new(1), SignalDomain::Audio)),
        (ModuleType::VectorMixer, "in_c") => Some((PortId::new(2), SignalDomain::Audio)),
        (ModuleType::VectorMixer, "in_d") => Some((PortId::new(3), SignalDomain::Audio)),
        (ModuleType::VectorMixer, "x_cv") => Some((PortId::new(4), SignalDomain::Control)),
        (ModuleType::VectorMixer, "y_cv") => Some((PortId::new(5), SignalDomain::Control)),
        (ModuleType::LadderFilter, "cutoff_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::Fooglers | ModuleType::LaSynth, "in") => {
            Some((PortId::FIRST, SignalDomain::Audio))
        }
        (ModuleType::KineticModulator, "trigger") => Some((PortId::FIRST, SignalDomain::Control)),
        (ModuleType::KineticModulator, "duration_cv") => {
            Some((PortId::new(1), SignalDomain::Control))
        }
        (ModuleType::ChaoticOsc, "reset") => Some((PortId::FIRST, SignalDomain::Control)),
        (ModuleType::ChaoticOsc, "rate_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::MathOscillator, "fm") => Some((PortId::FIRST, SignalDomain::Control)),
        (ModuleType::MathOscillator, "param_a") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::MathOscillator, "param_b") => Some((PortId::new(2), SignalDomain::Control)),
        (ModuleType::BeatDetector | ModuleType::PitchTracker, "in") => {
            Some((PortId::FIRST, SignalDomain::Audio))
        }
        (ModuleType::KeyboardPanner, "in") => Some((PortId::FIRST, SignalDomain::Audio)),
        (ModuleType::FractalOsc, "freq_cv") => Some((PortId::FIRST, SignalDomain::Control)),
        (ModuleType::Euclidean | ModuleType::RandomGates | ModuleType::TuringMachine, "clock") => {
            Some((PortId::FIRST, SignalDomain::Control))
        }
        (ModuleType::GranularOsc, "pitch_cv") => Some((PortId::FIRST, SignalDomain::Control)),
        (ModuleType::GranularOsc, "pos_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::GranularOsc, "density_cv") => Some((PortId::new(2), SignalDomain::Control)),
        (ModuleType::VocalTract, "tongue_cv") => Some((PortId::new(0), SignalDomain::Control)),
        (ModuleType::VocalTract, "lips_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::VocalTract, "nasality_cv") => Some((PortId::new(2), SignalDomain::Control)),
        (ModuleType::SpatialPanner, "in") => Some((PortId::new(0), SignalDomain::Audio)),
        (ModuleType::SpatialPanner, "x_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::SpatialPanner, "y_cv") => Some((PortId::new(2), SignalDomain::Control)),
        (ModuleType::SpatialPanner, "z_cv") => Some((PortId::new(3), SignalDomain::Control)),
        (ModuleType::SpatialPanner, "distance_cv") => Some((PortId::new(4), SignalDomain::Control)),
        (ModuleType::Fof, "pitch_cv") => Some((PortId::new(0), SignalDomain::Control)),
        (ModuleType::Fof, "vowel_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::Fof, "breath_cv") => Some((PortId::new(2), SignalDomain::Control)),
        (ModuleType::VoiceSynth, "pitch_cv") => Some((PortId::new(0), SignalDomain::Control)),
        (ModuleType::VoiceSynth, "vowel_cv") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::VoiceSynth, "breath_cv") => Some((PortId::new(2), SignalDomain::Control)),
        (ModuleType::SidOscillator, "fm") => Some((PortId::new(0), SignalDomain::Control)),
        (ModuleType::SidOscillator, "pwm") => Some((PortId::new(1), SignalDomain::Control)),
        (ModuleType::SidOscillator, "sync") => Some((PortId::new(2), SignalDomain::Audio)),
        (ModuleType::SidOscillator, "ring") => Some((PortId::new(3), SignalDomain::Audio)),
        (ModuleType::SidOscillator, "test") => Some((PortId::new(4), SignalDomain::Control)),
        (ModuleType::DriftGenerator, "rate_cv") => Some((PortId::new(0), SignalDomain::Control)),
        _ => None,
    }
}

/// What a saved numeric parameter turned out to be.
///
/// Three states rather than two. An earlier revision mapped both "the project does not carry
/// this key" and "the project carries something this cannot read" to `None`, so a `cutoff`
/// stored as a boolean, a choice or an out-of-range integer silently became the default — the
/// reinterpretation of persisted input `AGENTS.md` forbids. Only [`SavedFloat::Absent`] may
/// take a default.
enum SavedFloat {
    /// The project does not carry the key. V1's own default applies.
    Absent,
    /// The project carries a number.
    Value(f32),
    /// The project carries something else, described for the diagnostic.
    Unsupported(String),
}

/// The quality factor V2's filter is given for a resonance V1 renders.
///
/// V1 clamps the resonance it renders into `[0, 0.99]`, so the conversion is fed the value V1
/// uses rather than the value the file stores or a lane writes: a saved `1.0` is valid input
/// that V1 plays at `0.99`, and refusing it would refuse a filter V1 sounds. `k = 2 - 2·res`
/// is V1's damping; V2 spells the same coefficient `1/Q`. The clamp keeps the damping strictly
/// positive, so the division is safe by construction rather than by check. One function for
/// the authored value and for an automation lane's write (`P07-S002b`), so the two cannot
/// come to disagree about what a resonance is.
pub(super) fn v1_quality(resonance: f32) -> f32 {
    let damping = 2.0 - 2.0 * resonance.min(0.99);
    1.0 / damping
}

/// A saved numeric parameter.
fn float(module: &ModuleState, key: &str) -> SavedFloat {
    match module.parameters.get(key) {
        None => SavedFloat::Absent,
        // A non-finite parameter must not reach a quantity: `NaN` compares unequal to every
        // neutral value and equal to none, so it would slip through the neutrality test as
        // "not different", and an infinity would reach an amplitude or a cutoff.
        Some(ParamValue::Float(value)) if value.is_finite() => SavedFloat::Value(*value),
        Some(ParamValue::Float(value)) => {
            SavedFloat::Unsupported(format!("{value} is not a finite value"))
        }
        // Exact for every integer a `f32` represents without rounding. Beyond that the value
        // is refused rather than rounded, because a rounded cutoff is a different filter.
        // `unsigned_abs` rather than `abs`: `i32::MIN` has no positive counterpart, so
        // `abs` overflows on it — a panic with overflow checks on, and a wrapped negative
        // that passes the bound with them off.
        Some(ParamValue::Int(value)) => match value.unsigned_abs() <= (1 << 24) {
            true => SavedFloat::Value(*value as f32),
            false => SavedFloat::Unsupported(format!("integer {value} is not exact in f32")),
        },
        Some(other) => SavedFloat::Unsupported(format!("{other:?}")),
    }
}

/// The value V1 would render for one saved parameter.
///
/// Resolved against V1's own `ParameterDescriptor`: an absent key becomes the declared
/// default, and a present one is clamped into the declared range exactly as V1 clamps it
/// before use. `None` means the value was refused and a diagnostic was recorded; it never
/// means "absent".
pub(super) fn v1_value(
    module: &ModuleState,
    declarations: &ModuleDescriptor,
    key: &str,
    parameter: &impl Fn(&str) -> ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<f32> {
    let Some(declared) = declarations.find_parameter(key) else {
        // A key V1 does not declare for this kind is not something V1 renders either, so
        // there is no value to resolve and no default to fall back to.
        diagnostics.push(LoweringDiagnostic::refused(
            parameter(key),
            LoweringReason::UnsupportedParameterValue {
                value: format!("{key} is not a parameter this module type declares"),
            },
        ));
        return None;
    };

    if declared.kind == synth_core::ParamKind::Bool
        && let Some(ParamValue::Bool(value)) = module.parameters.get(key)
    {
        return Some(f32::from(*value));
    }
    let declared = declared.range;
    match float(module, key) {
        SavedFloat::Absent => Some(declared.default),
        SavedFloat::Value(value) => Some(value.clamp(declared.min, declared.max)),
        SavedFloat::Unsupported(description) => {
            diagnostics.push(LoweringDiagnostic::refused(
                parameter(key),
                LoweringReason::UnsupportedParameterValue { value: description },
            ));
            None
        }
    }
}

/// A saved choice parameter, or `None` when the project does not carry one.
///
/// Returns the outer `None` when the key is present but is **not** a choice. A legacy project
/// may store a choice as its numeric index, and V1's own descriptor path decodes that — so
/// treating it as absent and applying a default would silently reinterpret it as a different
/// waveform or filter type. Refusing keeps the reinterpretation from happening at all.
pub(super) fn choice(
    module: &ModuleState,
    key: &str,
    parameter: &impl Fn(&str) -> ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<Option<String>> {
    match module.parameters.get(key) {
        None => Some(None),
        Some(ParamValue::Choice(value)) => Some(Some(value.clone())),
        Some(other) => {
            diagnostics.push(LoweringDiagnostic::refused(
                parameter(key),
                LoweringReason::UnsupportedParameterValue {
                    value: format!("{other:?}"),
                },
            ));
            None
        }
    }
}

/// A saved choice, or the one V1's descriptor declares when the project saves none.
///
/// V1 creates a module from its descriptor and applies the saved parameters over it, so an
/// absent choice *is* the descriptor's default there. The default is read the way
/// `gen_schemas` reads it — `range.default` is the index into `choices` — rather than
/// transcribed as a literal that would go on lowering the old default after V1's moved. A
/// descriptor that declares no such choice is refused by name: nothing says what V1 would do.
pub(super) fn choice_or_declared_default(
    module: &ModuleState,
    declarations: &ModuleDescriptor,
    key: &str,
    parameter: &impl Fn(&str) -> ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<String> {
    if let Some(saved) = choice(module, key, parameter, diagnostics)? {
        return Some(saved);
    }
    let declared = declarations
        .parameters
        .iter()
        .find(|p| p.type_id == key)
        .and_then(|p| {
            let index = usize::try_from(p.range.default.round().max(0.0) as i64).ok()?;
            p.choices.as_ref()?.get(index).map(|c| c.id.clone())
        });
    match declared {
        Some(id) => Some(id),
        None => {
            diagnostics.push(LoweringDiagnostic::refused(
                parameter(key),
                LoweringReason::UnsupportedParameterValue {
                    value: format!(
                        "absent, and V1's descriptor declares no default choice for `{key}`"
                    ),
                },
            ));
            None
        }
    }
}

/// A cable endpoint as V1 resolves it: the parsed module identity and the port's spelling.
///
/// `None` when the module spelling does not parse; the caller decides whether that is refused
/// here or left to `lower_connection`, which names it.
fn cable_end(end: &(String, String)) -> Option<(ModuleId, String)> {
    end.0.parse::<ModuleId>().ok().map(|id| (id, end.1.clone()))
}

/// Report every saved parameter the mapping does not read.
///
/// Unconditional, because a key the mapping never looks at is a stage V2 does not have
/// whatever its value is, and there is no neutral value to compare it against without
/// knowing what it means.
pub(super) fn audit_parameters(
    module: &ModuleState,
    declarations: &ModuleDescriptor,
    consumed: &[&str],
    parameter: &impl Fn(&str) -> ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> bool {
    // Every consumed key is resolved even when its value is not otherwise used, so a
    // non-finite one cannot hide behind being dormant. `env_amt` is the case that motivated
    // this: it is read and deliberately not judged, and a `NaN` there poisons V1's cutoff
    // through a multiplication this lowerer would otherwise never look at.
    let mut ok = true;
    for key in consumed {
        if !module.parameters.contains_key(*key) {
            continue;
        }
        // A key V1 declares with choices is a choice, and `choice` is what validates it.
        // Resolving it as a number here would refuse every waveform and filter type.
        let is_choice = declarations
            .find_parameter(key)
            .is_some_and(|p| p.choices.is_some());
        if is_choice {
            continue;
        }
        if v1_value(module, declarations, key, parameter, diagnostics).is_none() {
            ok = false;
        }
    }

    for key in module.parameters.keys() {
        if !consumed.contains(&key.as_str()) {
            diagnostics.push(LoweringDiagnostic::unrepresented(
                parameter(key),
                LoweringReason::OwnedByLaterPhase {
                    capability: "a saved parameter no V2 node kind reads",
                    owner: "Phase 5, with the declarative node and parameter API",
                },
            ));
        }
    }
    // A saved script is authored state as much as a parameter is, and V2 compiles none.
    if !module.scripts.is_empty() {
        diagnostics.push(LoweringDiagnostic::unrepresented(
            parameter("scripts"),
            LoweringReason::OwnedByLaterPhase {
                capability: "a YAMS control script",
                owner: "Phase 7",
            },
        ));
    }
    ok
}

/// Report a parameter V2 has no home for, unless the project leaves it doing nothing.
///
/// `v1_default` is what V1 uses when the key is absent, and it is resolved **before** the
/// comparison. That matters more than it looks: an omitted `uni_phase` means `1.0` in V1 —
/// full phase randomisation on every note-on — and an omitted `master` means `0.8`. Treating
/// absence as neutral, as an earlier revision did, reported neither.
/// Returns `false` when the value itself was refused, so the caller can stop. Reporting a
/// `Refused` diagnostic and then returning an IR would contradict what that severity means.
pub(super) fn require_neutral(
    module: &ModuleState,
    declarations: &ModuleDescriptor,
    key: &str,
    neutral: f32,
    parameter: &impl Fn(&str) -> ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> bool {
    let Some(value) = v1_value(module, declarations, key, parameter, diagnostics) else {
        return false;
    };
    // Exact, not within an epsilon. A `master` of 0.99999994 or a `uni_phase` of 1e-8 is a
    // value V1 renders and V2 does not, and an epsilon window would report neither. Finiteness
    // is already established by `v1_value`, so this comparison is total.
    if value != neutral {
        diagnostics.push(LoweringDiagnostic::unrepresented(
            parameter(key),
            LoweringReason::UnsupportedParameterValue {
                value: value.to_string(),
            },
        ));
    }
    true
}

/// Turn a refused quantity into a diagnostic that names the parameter it came from.
pub(super) fn quantity<T, E: std::fmt::Display>(
    built: Result<T, E>,
    subject: ProjectSubject,
    diagnostics: &mut Vec<LoweringDiagnostic>,
) -> Option<T> {
    match built {
        Ok(value) => Some(value),
        Err(error) => {
            diagnostics.push(LoweringDiagnostic::refused(
                subject,
                LoweringReason::UnsupportedParameterValue {
                    value: error.to_string(),
                },
            ));
            None
        }
    }
}
