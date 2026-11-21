//! Phase 9: a saved Mod Grid MIDI CC source, from the saved song through its lowered
//! controller node and V2's live ingress to the rendered audio.
//!
//! The mixed application host carries no control change yet (`lowering::midi_cc`), so the
//! live stream here is the one V2 adopts an ingress store for: the saved patch and Mod Grid
//! lowered exactly as `lower_voice_patch_with` lowers them, declared for one live producer
//! instead of the compiled one. Notes and control changes both enter through
//! `StreamControl`'s offers and are drained by the scheduler's actual render pass.
use super::*;
use crate::lowering::graph::{
    GraphAccumulator, InstrumentStages, Sink, lower_instrument_into, voice_tuning,
};
use crate::lowering::midi_cc::{
    MidiCcBindError, MidiCcError, MidiCcInput, MidiCcRouter, MidiCcSelector,
};
use crate::lowering::modulation::{
    grid_controller_address, grid_controller_selector, grid_node_address, lower_mod_grid,
};
use synth_engine_v2::compile::{RenderConfig, compile};
use synth_engine_v2::controller::{BipolarLevel, ControllerKind, MidiController};
use synth_engine_v2::identity::ProducerId;
use synth_engine_v2::ingress::PerformanceIngress;
use synth_engine_v2::ir::{
    ExecutionScope, IrNodeKind, ModulationUnit, NoteProducerDeclaration, PlanDeclarations,
    parameters,
};
use synth_engine_v2::plan::CompiledPlan;
use synth_engine_v2::publish::PublicationArbiter;
use synth_engine_v2::quantities::{
    ChannelLayout, EventCount, HeldNoteCount, KeyIdentity, NoteVelocity,
};
use synth_engine_v2::render::{AudioBlockMut, PreparedRenderer};
use synth_engine_v2::schedule::{AdmittedCompiledStream, CompiledEventScheduler};
use synth_engine_v2::stream::StreamControl;
use synth_engine_v2::time::{PlanPosition, SampleTime, StreamAnchor};
use synth_sequencer::{
    AutoInstrumentParam, AutomationTarget, MidiCcNode, ModConnection, ModGraphId, ModNodeConfig,
    ModNodeId, ModTarget, ModulationAmount, ModuleNode, TrackParam,
};

const BLOCK: usize = 512;
const BLOCKS: usize = 24;

fn cutoff(instrument: synth_core::InstrumentId) -> AutomationTarget {
    AutomationTarget::Module {
        instrument,
        module_type: ModuleType::Filter,
        instance: 1,
        param_id: "cutoff".into(),
    }
}

fn target(target: AutomationTarget, amount: f32) -> ModNodeConfig {
    ModNodeConfig::Target(ModTarget {
        target,
        amount: ModulationAmount::new(amount),
        combine: Default::default(),
    })
}

fn cc(cc: u8, channel: Option<u8>) -> ModNodeConfig {
    ModNodeConfig::MidiCc(MidiCcNode {
        cc: synth_core::MidiCcNumber::new(cc).expect("a CC"),
        channel,
    })
}

/// A song whose one global graph holds `nodes`, cabled `(from, to)` from `out` into `in`.
fn song_with(nodes: Vec<(u32, ModNodeConfig)>, cables: &[(u32, u32)]) -> synth_sequencer::Song {
    let cables: Vec<_> = cables.iter().map(|(from, to)| (*from, *to, "in")).collect();
    song_with_ports(nodes, &cables)
}

/// [`song_with`], each cable naming the port it enters.
fn song_with_ports(
    nodes: Vec<(u32, ModNodeConfig)>,
    cables: &[(u32, u32, &str)],
) -> synth_sequencer::Song {
    let mut song = four_note_song();
    let graph = song.create_mod_graph("cc");
    let graph = song.mod_graph_mut(graph).expect("the graph resolves");
    for (id, config) in nodes {
        graph
            .try_insert_node(ModNodeId::new(id), config)
            .expect("the node inserts");
    }
    for (from, to, port) in cables {
        graph
            .try_connect(ModConnection::new(
                ModNodeId::new(*from),
                "out",
                ModNodeId::new(*to),
                *port,
            ))
            .expect("the cable connects");
    }
    song
}

/// CC 74 on `channel` (zero-indexed, `None` omni) darkening the filter by `amount`.
fn cutoff_song(channel: Option<u8>, amount: f32) -> synth_sequencer::Song {
    song_with(
        vec![
            (0, cc(74, channel)),
            (1, target(cutoff(instrument()), amount)),
        ],
        &[(0, 1)],
    )
}

fn bytes(channel: u8, controller: u8, value: u8) -> MidiCcInput {
    MidiCcInput::from_bytes([0xB0 | channel, controller, value]).expect("a control change")
}

fn selector(controller: u8, channel: Option<u8>) -> MidiCcSelector {
    MidiCcSelector::from_saved(controller, channel).expect("a cell")
}

/// The saved patch and song's Mod Grid, lowered by the saved lowering's own steps, declared
/// for one live producer; with the envelope a live note plays.
fn live_plan(song: &synth_sequencer::Song) -> (CompiledPlan, NodeId) {
    let (modules, connections) = corpus_patch("sawtooth");
    let modulators = lower_mod_grid(song, instrument(), &modules);
    assert!(!modulators.refused, "{:?}", modulators.diagnostics);
    let mut graph = GraphAccumulator::default();
    let lowered = lower_instrument_into(
        &mut graph,
        instrument(),
        &modules,
        &connections,
        &[],
        InstrumentStages {
            rhythm_tempo: Some(synth_core::Bpm::DEFAULT),
            velocity: None,
            track: None,
            channel: None,
            soft_clip: false,
            headroom: false,
            sends: Vec::new(),
        },
        &modulators,
        Sink::OwnOutput,
    );
    assert!(!lowered.refused, "{:?}", lowered.diagnostics);
    let envelope = lowered
        .identities
        .node_for(ModuleId::new(ModuleType::Envelope, 1))
        .expect("the envelope resolves");
    let ir = graph
        .build(
            voice_tuning().expect("12-TET"),
            PlanDeclarations {
                note_producers: vec![NoteProducerDeclaration {
                    compiled: false,
                    simultaneous_notes: HeldNoteCount::measured(1),
                    simultaneous_holds: EventCount::measured(1),
                }],
                held_notes: HeldNoteCount::measured(1),
                ..PlanDeclarations::default()
            },
        )
        .expect("the graph builds");
    let plan = compile(&ir, &RenderConfig::new(harness_profile()))
        .into_plan()
        .expect("the plan admits");
    (plan, envelope)
}

/// One live stream: both halves, its ingress store, an empty compiled schedule and the
/// publication store the render pass drains through.
struct Live {
    control: StreamControl,
    renderer: PreparedRenderer,
    store: PerformanceIngress,
    scheduler: CompiledEventScheduler,
    arbiter: PublicationArbiter,
}

impl Live {
    fn open(plan: &CompiledPlan) -> Self {
        let (mut control, renderer) = StreamControl::open(
            plan.clone(),
            StreamAnchor::new(SampleTime::ZERO, PlanPosition::ZERO),
        )
        .expect("the stream opens");
        let empty = AdmittedCompiledStream::admit(plan, &[]).expect("an empty stream fits");
        let scheduler =
            CompiledEventScheduler::prepare(&mut control, &empty).expect("the schedule prepares");
        let store =
            PerformanceIngress::prepare(&harness_profile(), plan, ProducerId::new(0), &renderer)
                .expect("the live producer has a store");
        let arbiter = PublicationArbiter::prepare(&harness_profile()).expect("publication");
        Self {
            control,
            renderer,
            store,
            scheduler,
            arbiter,
        }
    }

    fn note(&mut self, envelope: NodeId) {
        let slot = self
            .control
            .plan()
            .resolve_note(envelope)
            .expect("the envelope plays");
        // Held for the whole render; nothing releases it.
        let _held = self
            .control
            .offer_note_on(
                &mut self.store,
                self.renderer.clock(),
                slot,
                KeyIdentity::new(48).expect("a key"),
                NoteVelocity::FULL,
            )
            .expect("the note-on is admitted");
    }

    /// Offer what the router returns for `input`, now; how many changes it offered.
    fn control_change(&mut self, router: &mut MidiCcRouter, input: MidiCcInput) -> usize {
        let at = self.renderer.clock();
        let mut offered = 0;
        for change in router.accept(input) {
            self.control
                .offer_controller(&mut self.store, at, change.expect("a unipolar value"))
                .expect("the change is admitted");
            offered += 1;
        }
        offered
    }

    fn restore(&mut self, router: &MidiCcRouter) -> usize {
        let at = self.renderer.clock();
        let mut offered = 0;
        for change in router.restoration() {
            self.control
                .offer_controller(&mut self.store, at, change.expect("a unipolar value"))
                .expect("the restoration is admitted");
            offered += 1;
        }
        offered
    }

    /// Render `blocks` host blocks, each through the actual pass, asserting the callback
    /// neither allocates nor frees.
    fn render(&mut self, blocks: usize) -> Vec<f32> {
        let mut rendered = Vec::with_capacity(blocks * BLOCK * 2);
        let mut block = vec![0.0_f32; BLOCK * 2];
        for _ in 0..blocks {
            let mut result = None;
            let measured = allocation_counter::measure(|| {
                let output = AudioBlockMut::new(&mut block, BLOCK, ChannelLayout::Stereo)
                    .expect("a stereo block");
                result = Some(self.scheduler.render_with_ingress(
                    &mut self.renderer,
                    &mut self.arbiter,
                    Some(&mut self.store),
                    output,
                ));
            });
            result.expect("rendered").expect("the pass publishes");
            assert_eq!(
                (measured.count_total, measured.count_current),
                (0, 0),
                "the callback allocated or freed"
            );
            rendered.extend_from_slice(&block);
        }
        assert_eq!(self.store.counters().dropped(), 0, "nothing was dropped");
        rendered
    }
}

fn rms_difference(a: &[f32], b: &[f32]) -> f32 {
    assert_eq!(a.len(), b.len());
    let sum: f32 = a.iter().zip(b).map(|(x, y)| (x - y) * (x - y)).sum();
    (sum / a.len() as f32).sqrt()
}

fn bits(samples: &[f32]) -> Vec<u32> {
    samples.iter().map(|sample| sample.to_bits()).collect()
}

/// Every cell a source reads lowers to one global controller of its number at the cell's
/// address, however many sources and graphs name it; each route is an edge at V1's scale;
/// and the address space is exactly invertible and clear of every grid node.
#[test]
fn a_saved_midi_cc_source_lowers_to_one_global_controller_per_cell_at_v1s_scale() {
    let mut song = song_with(
        vec![
            (0, cc(74, Some(0))),
            (1, cc(74, None)),
            // A second source naming the first's cell.
            (2, cc(74, Some(0))),
            (3, target(cutoff(instrument()), 0.5)),
            (
                4,
                target(
                    AutomationTarget::Instrument {
                        instrument: instrument(),
                        param: AutoInstrumentParam::FilterCutoff,
                    },
                    -0.25,
                ),
            ),
            (
                5,
                target(
                    AutomationTarget::Module {
                        instrument: instrument(),
                        module_type: ModuleType::Oscillator,
                        instance: 1,
                        param_id: "pitch".into(),
                    },
                    0.125,
                ),
            ),
        ],
        &[(0, 3), (1, 4), (2, 5)],
    );
    // A second graph whose source names the first cell again.
    let other = song.create_mod_graph("again");
    {
        let graph = song.mod_graph_mut(other).expect("the graph resolves");
        graph
            .try_insert_node(ModNodeId::new(0), cc(74, Some(0)))
            .expect("inserts");
        graph
            .try_insert_node(ModNodeId::new(1), target(cutoff(instrument()), 0.75))
            .expect("inserts");
        graph
            .try_connect(ModConnection::new(
                ModNodeId::new(0),
                "out",
                ModNodeId::new(1),
                "in",
            ))
            .expect("connects");
    }

    let (modules, connections) = corpus_patch("sawtooth");
    let modulators = lower_mod_grid(&song, instrument(), &modules);
    assert!(!modulators.refused, "{:?}", modulators.diagnostics);
    assert!(modulators.diagnostics.is_empty());
    let lowered = crate::lowering::graph::lower_voice_patch_with(
        instrument(),
        &modules,
        &connections,
        &[],
        EventCount::NONE,
        None,
        None,
        &modulators,
    );
    let ir = lowered
        .ir
        .as_ref()
        .unwrap_or_else(|| panic!("{:?}", lowered.diagnostics));
    let channel_one = grid_controller_address(selector(74, Some(0)));
    let omni = grid_controller_address(selector(74, None));
    let controllers: Vec<_> = ir
        .nodes()
        .iter()
        .filter(|node| matches!(node.kind(), IrNodeKind::Controller { .. }))
        .map(|node| (node.id(), node.kind(), node.scope()))
        .collect();
    let kind = IrNodeKind::Controller {
        kind: ControllerKind::MidiCc(MidiController::new(74).expect("CC")),
    };
    assert_eq!(
        controllers,
        // In address order: omni's channel field is zero.
        vec![
            (omni, kind, ExecutionScope::Global),
            (channel_one, kind, ExecutionScope::Global),
        ]
    );

    let filter = lowered
        .identities
        .node_for(ModuleId::new(ModuleType::Filter, 1))
        .expect("the filter");
    let oscillator = lowered
        .identities
        .node_for(ModuleId::new(ModuleType::Oscillator, 1))
        .expect("the oscillator");
    let filter_scale = synth_modules::filter::CUTOFF_MOD_SEMITONES;
    let pitch_scale = synth_modules::oscillator::PITCH_MOD_SEMITONES;
    let mut expected = vec![
        (
            channel_one,
            filter,
            parameters::FILTER_CUTOFF,
            ModulationUnit::Semitones,
            0.5 * filter_scale,
        ),
        (
            omni,
            filter,
            parameters::FILTER_CUTOFF,
            ModulationUnit::Semitones,
            -0.25 * filter_scale,
        ),
        (
            channel_one,
            oscillator,
            parameters::SAW_FREQUENCY,
            ModulationUnit::Semitones,
            0.125 * pitch_scale,
        ),
        (
            channel_one,
            filter,
            parameters::FILTER_CUTOFF,
            ModulationUnit::Semitones,
            0.75 * filter_scale,
        ),
    ];
    let mut actual = edges(ir);
    let order = |edge: &(NodeId, NodeId, _, _, f32)| (edge.0, edge.1, edge.4.to_bits());
    expected.sort_by_key(order);
    actual.sort_by_key(order);
    assert_eq!(actual, expected);
    // The source's timing is marked, as a macro's is.
    assert!(
        lowered
            .diagnostics
            .iter()
            .any(|d| d.severity() == Severity::Unrepresented
                && format!("{d:?}").contains("Mod Grid MIDI CC source's timing")),
        "{:?}",
        lowered.diagnostics
    );

    // Every cell has its own address, the address names the cell back, and no grid node
    // or other address decodes as one.
    let mut seen = std::collections::HashSet::new();
    for controller in 0..=127 {
        for channel in std::iter::once(None).chain((0..16).map(Some)) {
            let cell = selector(controller, channel);
            let address = grid_controller_address(cell);
            assert!(seen.insert(address), "{address} issued twice");
            assert_eq!(grid_controller_selector(address), Some(cell));
            assert!(
                ResolvedIdentities::resolve(instrument(), &corpus_modules())
                    .expect("resolves")
                    .pairs()
                    .all(|(_, node)| node != address)
            );
        }
    }
    for (graph, node) in [(0, 0), (0x7FFE, 0xFFFF), (1, 2175), (0x7FFE, 2175)] {
        let grid = grid_node_address(ModGraphId::new(graph), ModNodeId::new(node))
            .expect("a grid node address");
        assert!(!seen.contains(&grid) && grid_controller_selector(grid).is_none());
    }
    assert!(grid_controller_selector(NodeId::new(0x7FFF_0000 | 2176 | 0x8000_0000)).is_none());
    assert!(grid_controller_selector(NodeId::new(0)).is_none());
}

/// What the lowering cannot state is refused by name, and what V1 does not act on for this
/// instrument lowers to nothing.
#[test]
fn unsupported_midi_cc_configurations_refuse_by_name_and_other_instruments_are_inert() {
    let (modules, _) = corpus_patch("sawtooth");
    // A channel outside MIDI's sixteen, which V1 would clamp into the sixteenth.
    let modulators = lower_mod_grid(&cutoff_song(Some(16), 0.5), instrument(), &modules);
    assert!(modulators.refused);
    assert!(
        modulators
            .diagnostics
            .iter()
            .any(|d| d.severity() == Severity::Refused
                && matches!(d.reason(), LoweringReason::UnsupportedParameterValue { value }
                if value.contains("outside MIDI's sixteen"))),
        "{:?}",
        modulators.diagnostics
    );
    assert!(modulators.nodes.is_empty() && modulators.routes.is_empty());
    // A target law V2 does not declare: refused as an LFO into it is.
    let resonance = AutomationTarget::Module {
        instrument: instrument(),
        module_type: ModuleType::Filter,
        instance: 1,
        param_id: "resonance".into(),
    };
    let modulators = lower_mod_grid(
        &song_with(
            vec![(0, cc(1, None)), (1, target(resonance, 0.5))],
            &[(0, 1)],
        ),
        instrument(),
        &modules,
    );
    assert!(modulators.refused, "{:?}", modulators.diagnostics);
    // A track control: the mixer's.
    let track = song_with(
        vec![
            (0, cc(1, None)),
            (
                1,
                target(
                    AutomationTarget::Track {
                        track: Some(placed_track(&four_note_song())),
                        param: TrackParam::Volume,
                    },
                    0.5,
                ),
            ),
        ],
        &[(0, 1)],
    );
    assert!(lower_mod_grid(&track, instrument(), &modules).refused);
    // A CC driving a hosted LFO's input: an injection, refused.
    let injected = song_with_ports(
        vec![
            (0, cc(1, None)),
            (
                1,
                ModNodeConfig::Module(ModuleNode {
                    module_type: ModuleType::Lfo,
                    params: BTreeMap::new(),
                    seed: None,
                }),
            ),
            (2, target(cutoff(instrument()), 0.5)),
        ],
        &[(0, 1, "rate_cv"), (1, 2, "in")],
    );
    let modulators = lower_mod_grid(&injected, instrument(), &modules);
    assert!(modulators.refused, "{:?}", modulators.diagnostics);
    // Another instrument's target is that instrument's: nothing lowers here, and its own
    // lowering carries it.
    let other = synth_core::InstrumentId::new(1);
    let song = song_with(
        vec![(0, cc(74, Some(0))), (1, target(cutoff(other), 0.5))],
        &[(0, 1)],
    );
    let here = lower_mod_grid(&song, instrument(), &modules);
    assert!(!here.refused && here.nodes.is_empty() && here.routes.is_empty());
    let there = lower_mod_grid(&song, other, &modules);
    assert!(!there.refused && there.nodes.len() == 1 && there.routes.len() == 1);
    // A module the patch lacks: V1's no-op.
    let missing = AutomationTarget::Module {
        instrument: instrument(),
        module_type: ModuleType::Filter,
        instance: 2,
        param_id: "cutoff".into(),
    };
    let none = lower_mod_grid(
        &song_with(
            vec![(0, cc(74, None)), (1, target(missing, 0.5))],
            &[(0, 1)],
        ),
        instrument(),
        &modules,
    );
    assert!(!none.refused && none.nodes.is_empty() && none.diagnostics.is_empty());
}

/// The input parser and the retained state are V1's: the value is the data byte over 127,
/// CC 123 is All Notes Off rather than state, and every cell reads what V1's own
/// `MidiCcState` reads after the same messages — per channel, omni the last on any.
#[test]
fn the_router_reads_every_cell_as_v1s_cc_state_does() {
    for value in 0..=127_u8 {
        let input = bytes(0, 42, value);
        // V1's parser: `NormalizedValue::new(cc_value as f32 / 127.0)`.
        assert_eq!(
            input.value().as_f32().to_bits(),
            synth_core::NormalizedValue::new(f32::from(value) / 127.0)
                .as_f32()
                .to_bits()
        );
    }
    assert_eq!(
        MidiCcInput::from_bytes([0xB3, 123, 0]),
        Err(MidiCcError::AllNotesOff)
    );
    assert_eq!(
        MidiCcInput::from_bytes([0x93, 60, 100]),
        Err(MidiCcError::NotControlChange { status: 0x93 })
    );
    // V1's parser masks a high bit away; V2 never clamps.
    assert_eq!(
        MidiCcInput::from_bytes([0xB0, 200, 0]),
        Err(MidiCcError::DataByte { byte: 200 })
    );
    assert_eq!(
        MidiCcInput::from_bytes([0xB0, 7, 128]),
        Err(MidiCcError::DataByte { byte: 128 })
    );
    let input = bytes(0x0F, 7, 1);
    assert_eq!(input.channel().as_u8(), 16);

    let mut router = MidiCcRouter::new();
    let mut v1 = synth_engine::mod_grid::MidiCcState::default();
    let mut state = 0x2545_F491_u32;
    for _ in 0..4_000 {
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        let [a, b, c, _] = state.to_le_bytes();
        let (channel, controller, value) = (a & 0x0F, b % 8, c & 0x7F);
        let input = bytes(channel, controller, value);
        assert_eq!(router.accept(input).count(), 0, "nothing is bound");
        v1.set(channel, controller, input.value().as_f32());
        for probe in 0..8 {
            for cell in std::iter::once(None).chain((0..16).map(Some)) {
                assert_eq!(
                    router
                        .value(selector(probe, cell))
                        .map_or(0.0, |level| level.as_f32())
                        .to_bits(),
                    v1.get(probe, cell).to_bits(),
                    "CC {probe} on {cell:?}"
                );
            }
        }
    }
}

/// A control change reaches exactly the bound cells that hear it, each through its own
/// controller's slot, whatever channel the instrument itself listens on.
#[test]
fn a_control_change_reaches_only_the_controllers_of_its_cells() {
    let song = song_with(
        vec![
            (0, cc(74, Some(0))),
            (1, cc(74, None)),
            (2, cc(75, Some(2))),
            (3, target(cutoff(instrument()), 0.5)),
            (4, target(cutoff(instrument()), 0.25)),
            (5, target(cutoff(instrument()), -0.25)),
        ],
        &[(0, 3), (1, 4), (2, 5)],
    );
    let (plan, _) = live_plan(&song);
    let mut router = MidiCcRouter::new();
    router.bind(&plan).expect("binds");
    assert_eq!(router.plan(), Some(plan.id()));
    let mut cells: Vec<_> = router.selectors().collect();
    cells.sort_by_key(|cell| grid_controller_address(*cell));
    let mut expected = vec![
        selector(74, Some(0)),
        selector(74, None),
        selector(75, Some(2)),
    ];
    expected.sort_by_key(|cell| grid_controller_address(*cell));
    assert_eq!(cells, expected);
    let slot = |cell: MidiCcSelector| {
        plan.resolve_controller(grid_controller_address(cell))
            .expect("a controller")
    };
    let changes = |router: &mut MidiCcRouter, input| -> Vec<_> {
        router
            .accept(input)
            .map(|change| change.expect("unipolar"))
            .collect()
    };
    let level = |value: u8| BipolarLevel::new(f32::from(value) / 127.0).expect("level");

    // Channel 1, CC 74: its own cell and omni, at byte / 127.
    let reached = changes(&mut router, bytes(0, 74, 64));
    let mut slots: Vec<_> = reached.iter().map(|change| change.slot()).collect();
    slots.sort_by_key(|slot| slot.parameter().index());
    let mut wanted = vec![slot(selector(74, Some(0))), slot(selector(74, None))];
    wanted.sort_by_key(|slot| slot.parameter().index());
    assert_eq!(slots, wanted);
    for change in &reached {
        assert_eq!(
            *change,
            change.slot().change(Some(level(64))).expect("unipolar")
        );
    }
    // Another channel: omni only. The instrument's own channel (1) plays no part, as in V1.
    let reached = changes(&mut router, bytes(5, 74, 127));
    assert_eq!(reached.len(), 1);
    assert_eq!(
        reached[0],
        slot(selector(74, None))
            .change(Some(level(127)))
            .expect("ok")
    );
    // Another controller on channel 1: nothing.
    assert!(changes(&mut router, bytes(0, 73, 127)).is_empty());
    // CC 75 only on channel 3.
    assert!(changes(&mut router, bytes(0, 75, 127)).is_empty());
    let reached = changes(&mut router, bytes(2, 75, 10));
    assert_eq!(
        reached,
        vec![
            slot(selector(75, Some(2)))
                .change(Some(level(10)))
                .expect("ok")
        ]
    );

    // A plan with a node at a live CC address that is not that controller is refused, and
    // the previous binding stays.
    let foreign = {
        let ir = synth_engine_v2::ir::GraphIr::builder()
            .node(
                grid_controller_address(selector(74, None)),
                IrNodeKind::Controller {
                    kind: ControllerKind::MidiCc(MidiController::new(75).expect("CC")),
                },
                ExecutionScope::Global,
            )
            .node(NodeId::new(1), IrNodeKind::Output, ExecutionScope::Global)
            .build()
            .expect("builds");
        compile(&ir, &RenderConfig::new(harness_profile()))
            .into_plan()
            .expect("admits")
    };
    assert!(matches!(
        router.bind(&foreign),
        Err(MidiCcBindError::Mismatch { addressed: 74, .. })
    ));
    assert_eq!(router.plan(), Some(plan.id()));
}

/// The falsifier the slice exists for: the saved source lowers, live CC on its cell is
/// heard through the actual ingress and render pass, and CC on any other channel or number
/// leaves the audio bit-identical to no CC at all — without the callback allocating.
#[test]
fn live_cc_on_the_saved_sources_cell_is_audible_and_no_other_cc_is() {
    let song = cutoff_song(Some(0), -0.5);
    let (plan, envelope) = live_plan(&song);
    let render = |inputs: &[MidiCcInput]| {
        let mut router = MidiCcRouter::new();
        router.bind(&plan).expect("binds");
        let mut live = Live::open(&plan);
        live.note(envelope);
        let offered: usize = inputs
            .iter()
            .map(|input| live.control_change(&mut router, *input))
            .sum();
        (offered, live.render(BLOCKS))
    };
    let (_, baseline) = render(&[]);
    assert!(
        baseline.iter().any(|sample| sample.abs() > 0.01),
        "the note sounds"
    );

    let (offered, modulated) = render(&[bytes(0, 74, 127)]);
    assert_eq!(offered, 1);
    let difference = rms_difference(&baseline, &modulated);
    assert!(
        difference > 0.01,
        "CC 74 at full darkens the filter by 24 semitones: {difference}"
    );
    // Half the controller is a different, smaller darkening: the value is scaled, not gated.
    let (_, half) = render(&[bytes(0, 74, 64)]);
    assert!(rms_difference(&baseline, &half) > 0.001);
    assert!(rms_difference(&modulated, &half) > 0.001);
    // Zero is V1's unseen value: the same audio as no CC.
    let (offered, zero) = render(&[bytes(0, 74, 0)]);
    assert_eq!(offered, 1);
    assert_eq!(bits(&zero), bits(&baseline));

    for (input, why) in [
        (bytes(1, 74, 127), "another channel"),
        (bytes(0x0F, 74, 127), "channel 16"),
        (bytes(0, 75, 127), "another controller"),
        (bytes(0, 1, 127), "the mod wheel"),
    ] {
        let (offered, rendered) = render(&[input]);
        assert_eq!(offered, 0, "{why} reaches no controller");
        assert_eq!(bits(&rendered), bits(&baseline), "{why} changed the audio");
    }

    // An omni source hears every channel, at the last value.
    let (omni_plan, omni_envelope) = live_plan(&cutoff_song(None, -0.5));
    let mut router = MidiCcRouter::new();
    router.bind(&omni_plan).expect("binds");
    let mut live = Live::open(&omni_plan);
    live.note(omni_envelope);
    assert_eq!(live.control_change(&mut router, bytes(9, 74, 127)), 1);
    let omni = live.render(BLOCKS);
    assert_eq!(
        bits(&omni),
        bits(&modulated),
        "omni hears channel 10 as channel 1 hears 1"
    );
}

/// V1 never resets its CC state, so neither does the router: a fresh stream after a reset
/// restores the retained value and sounds as the stream that received it did, while a
/// stream that is not restored starts at V1's zero. A changed plan rebinds to its own cells
/// and restores only what those cells have seen.
#[test]
fn retained_cc_restores_into_a_fresh_stream_and_follows_a_changed_plan() {
    let (plan, envelope) = live_plan(&cutoff_song(Some(0), -0.5));
    let mut router = MidiCcRouter::new();
    router.bind(&plan).expect("binds");

    let mut original = Live::open(&plan);
    original.note(envelope);
    assert_eq!(original.control_change(&mut router, bytes(0, 74, 127)), 1);
    let heard = original.render(BLOCKS);

    // The reset: a fresh stream of the same plan. Unrestored it is V1-wrong (zero), and
    // restored it is the stream that received the change.
    let mut unrestored = Live::open(&plan);
    unrestored.note(envelope);
    let unrestored = unrestored.render(BLOCKS);
    let mut baseline = Live::open(&plan);
    baseline.note(envelope);
    let baseline = baseline.render(BLOCKS);
    assert_eq!(bits(&unrestored), bits(&baseline));
    assert!(rms_difference(&heard, &unrestored) > 0.01);
    let mut restored = Live::open(&plan);
    restored.note(envelope);
    assert_eq!(restored.restore(&router), 1);
    assert_eq!(bits(&restored.render(BLOCKS)), bits(&heard));

    // A retained change after the note: the restoration is the latest value, not the first.
    let mut later = Live::open(&plan);
    later.note(envelope);
    let before = later.render(4);
    assert_eq!(later.control_change(&mut router, bytes(0, 74, 32)), 1);
    let after = later.render(BLOCKS - 4);
    assert!(rms_difference(&before, &baseline[..before.len()]) == 0.0);
    assert!(rms_difference(&after, &baseline[before.len()..]) > 0.001);
    assert_eq!(
        router
            .value(selector(74, Some(0)))
            .map(|level| level.as_f32()),
        Some(32.0 / 127.0)
    );

    // A changed plan: the source now listens on channel 2. Rebinding keeps the state; its
    // cell has seen nothing, so nothing is restored and it renders as no CC, until a change
    // on channel 2 arrives.
    let (changed, changed_envelope) = live_plan(&cutoff_song(Some(1), -0.5));
    assert_ne!(changed.id(), plan.id());
    router.bind(&changed).expect("rebinds");
    assert_eq!(
        router.selectors().collect::<Vec<_>>(),
        vec![selector(74, Some(1))]
    );
    let mut fresh = Live::open(&changed);
    fresh.note(changed_envelope);
    assert_eq!(fresh.restore(&router), 0);
    assert_eq!(fresh.control_change(&mut router, bytes(0, 74, 127)), 0);
    assert_eq!(bits(&fresh.render(BLOCKS)), bits(&baseline));
    // An omni source in the changed plan restores the last value on any channel.
    let (omni, omni_envelope) = live_plan(&cutoff_song(None, -0.5));
    router.bind(&omni).expect("rebinds");
    assert_eq!(
        router.value(selector(74, None)).map(|level| level.as_f32()),
        Some(1.0)
    );
    let mut fresh = Live::open(&omni);
    fresh.note(omni_envelope);
    assert_eq!(fresh.restore(&router), 1);
    assert_eq!(bits(&fresh.render(BLOCKS)), bits(&heard));
}

/// The mixed host's retained order: each cell keeps its writer's place in the owner's
/// merge — owner, nominal stamp, then source rank — and an unstamped change is newer than
/// every earlier one.
#[cfg(feature = "v2-mixed-app")]
#[test]
fn retained_cells_follow_each_owners_merge_order() {
    use crate::lowering::app::{InstallSequence, SoftwareSource};
    use crate::lowering::midi_cc::MidiCcOrder;
    use synth_engine_v2::time::SampleTime;
    let first = InstallSequence::NONE.next().expect("an owner");
    let second = first.next().expect("a later owner");
    let order = |owner, at, source| Some(MidiCcOrder::new(owner, SampleTime::new(at), source));
    let level = |router: &MidiCcRouter, channel| {
        router
            .value(selector(74, channel))
            .map(|level| (level.as_f32() * 127.0).round() as u8)
    };
    let (keyboard, screen) = (
        SoftwareSource::ComputerKeyboard,
        SoftwareSource::OnScreenKeyboard,
    );
    let mut router = MidiCcRouter::new();

    // One stamp: the second source's change arrives first, the first source's after it on
    // another channel. Omni keeps the second source's; each channel keeps its own.
    router.retain_ordered(bytes(0, 74, 70), order(first, 384, screen));
    router.retain_ordered(bytes(1, 74, 127), order(first, 384, keyboard));
    assert_eq!(level(&router, None), Some(70));
    assert_eq!(level(&router, Some(0)), Some(70));
    assert_eq!(level(&router, Some(1)), Some(127));
    // A source's own later change at the same stamp wins; a later stamp wins.
    router.retain_ordered(bytes(0, 74, 71), order(first, 384, screen));
    assert_eq!(level(&router, None), Some(71));
    router.retain_ordered(bytes(1, 74, 5), order(first, 512, keyboard));
    assert_eq!(level(&router, None), Some(5));
    // An earlier stamp, from either source, loses omni and its channel's later writer.
    router.retain_ordered(bytes(1, 74, 9), order(first, 448, screen));
    assert_eq!(
        (level(&router, None), level(&router, Some(1))),
        (Some(5), Some(5))
    );

    // A later owner's early stamp follows the earlier owner's late one.
    router.retain_ordered(bytes(1, 74, 33), order(second, 0, screen));
    assert_eq!(
        (level(&router, None), level(&router, Some(1))),
        (Some(33), Some(33))
    );
    // An unstamped change is newest; the same owner's next stamped change follows it even
    // at an earlier stamp than the cell held before.
    router.retain_ordered(bytes(1, 74, 44), None);
    assert_eq!(level(&router, None), Some(44));
    router.retain_ordered(bytes(2, 74, 55), order(second, 0, keyboard));
    assert_eq!(level(&router, None), Some(55));
    assert_eq!(level(&router, Some(1)), Some(44));
    // The plain retain is unstamped as well.
    router.retain(bytes(3, 74, 66));
    assert_eq!(level(&router, None), Some(66));
}

#[cfg(feature = "v2-mixed-app")]
#[path = "mixed_midi_cc.rs"]
mod mixed;
