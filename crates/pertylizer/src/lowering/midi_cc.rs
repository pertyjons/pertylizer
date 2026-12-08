//! Live MIDI control changes into the controllers a Mod Grid's MIDI CC sources lower to
//! (Phase 9).
//!
//! # What V1 does
//!
//! V1's engine keeps one live value per controller per channel and one per controller for
//! *omni*, the last value received on any channel (`synth_engine::mod_grid::MidiCcState`).
//! Its MIDI parser turns a control change's seven-bit value into `byte / 127`; CC 1 arrives
//! as the mod wheel and is mirrored into the same state, and CC 123 is All Notes Off, which
//! never reaches it. A Mod Grid MIDI CC source names one cell — a controller and a channel,
//! or omni — and reads it once per host block, zero until a value arrives. Nothing clears
//! the state: not a DSP reset, All Notes Off, Panic, Stop, a seek, nor a new Mod Grid.
//!
//! # What this module does
//!
//! `modulation::lower_mod_grid` lowers each cell a source reads to one global
//! [`ControllerKind::MidiCc`] node at an address that names the cell. A [`MidiCcRouter`]
//! binds to a compiled plan by finding those nodes, takes validated control changes and
//! returns the [`ControllerChange`] each bound cell receives, for the caller to offer through
//! the stream's live ingress (`StreamControl::offer_controller`). A change on channel 3 thus
//! reaches the channel-3 cell and the omni cell of that controller and nothing else, at V1's
//! `byte / 127`.
//! Software CC64 feeds only its controller cells; sustain uses the separate note-input lane.
//!
//! The router keeps V1's state across bindings, because V1 never resets it. A new stream
//! starts every controller at its declared resting value, V1's zero, so a caller that opens
//! one — after a reset, a Stop that prepares a fresh session, or a plan replacement — offers
//! [`MidiCcRouter::restoration`] into it before the controller is heard; a cell the router has
//! not seen restores nothing, which is V1's zero as well.
//!
//! Every method runs on the control thread. `accept` and `restoration` walk the prepared
//! routes without allocating, so a control loop may call them per message; the audio thread
//! sees only the ingress entries the caller offers.
//!
//! # The mixed application host
//!
//! `SongSwitch::mixed_control_change` is the application's entry: it stages the change into
//! the mixed owner beside its source's notes, never into raw capture, and retains it here
//! for the switch's life. The owner's lowering binds every lowered cell as a controller
//! route seeded with the value retained for it (`MidiCcRouter::mixed_routes`), so a freshly
//! prepared owner, and every reset's successor, starts at the retained logical input value.
//! CC 123 selects the owner's host Panic, whose pedal-preserving policy differs from
//! V1's pedal-clearing All Notes Off.
//!
//! The retained state follows the order the owner applies changes in, not the order the
//! calls arrive in. The owner's bridge merges its two software sources by nominal stamp,
//! the first source winning a tie, and keeps each source's own order, so two sources
//! dispatching at one stamp are applied first source first whatever order the calls
//! came in. Each cell therefore keeps the `MidiCcOrder` of the change that wrote it,
//! and a change the owner stamped replaces it only when it comes no earlier in that
//! merge: the same owner, then the stamp, then the source's rank, with the later of a
//! source's own changes winning at one stamp. A change an older owner stamped never holds
//! a cell against a newer owner's, and a change no owner's bridge consumed — no owner
//! exists, or the owner refused it before its bridge took it — is newer than every
//! earlier one. The channel and omni cells
//! are kept apart, so a change whose omni write the merge places earlier than the cell's
//! writer still sets its own channel's cell. A change the bridge consumed but refused for
//! sound is retained at its stamp, as V1 retains every change; every refusal is reported,
//! and none is reported as applied.

use synth_engine_v2::controller::{
    BipolarValue, ControllerChange, ControllerKind, ControllerSlot, MidiCcNumber,
};
use synth_engine_v2::ir::{NodeId, parameters};
use synth_engine_v2::plan::{CompiledPlan, PlanId};
use synth_engine_v2::quantities::{MidiChannel, NormalizedValue, QuantityError, UnitError};
use thiserror::Error;

/// MIDI 1's control-change status nibble.
const CONTROL_CHANGE: u8 = 0xB0;
/// All Notes Off, which V1's parser turns into a command rather than controller state.
const ALL_NOTES_OFF: u8 = 123;
/// The channels MIDI 1 addresses.
const CHANNELS: usize = 16;
/// The controllers MIDI 1 addresses.
const CONTROLLERS: usize = 128;

/// One cell of V1's live CC state: a controller on one channel, or on any (omni).
///
/// A protocol address rather than a project entity (`IDN-0038`): two Mod Grid sources naming
/// one cell read one value in V1, so they read one controller node in V2.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct MidiCcSelector {
    controller: MidiCcNumber,
    /// `None` is omni.
    channel: Option<MidiChannel>,
}

impl MidiCcSelector {
    /// A cell by its controller and channel; `None` is omni.
    pub const fn new(controller: MidiCcNumber, channel: Option<MidiChannel>) -> Self {
        Self {
            controller,
            channel,
        }
    }

    /// The cell a saved `MidiCcNode` names, whose channel V1 stores zero-indexed.
    ///
    /// `None` for a controller above 127 or a channel index above 15: V1 clamps either into
    /// range, which reads a cell the project never named.
    pub fn from_saved(controller: u8, channel: Option<u8>) -> Option<Self> {
        let controller = MidiCcNumber::new(controller).ok()?;
        let channel = match channel {
            None => None,
            Some(index) => Some(MidiChannel::from_zero_based(index).ok()?),
        };
        Some(Self::new(controller, channel))
    }

    /// The controller number.
    pub const fn controller(self) -> MidiCcNumber {
        self.controller
    }

    /// The channel, or `None` for omni.
    pub const fn channel(self) -> Option<MidiChannel> {
        self.channel
    }

    /// Whether `input` writes this cell: the same controller, on this channel or on any
    /// channel for omni.
    #[must_use]
    pub fn hears(self, input: MidiCcInput) -> bool {
        self.controller == input.controller
            && self.channel.is_none_or(|channel| channel == input.channel)
    }
}

/// A validated MIDI 1 control change, with V1's value: the data byte over 127.
#[derive(Debug, Clone, Copy, PartialEq)]
#[must_use]
pub struct MidiCcInput {
    channel: MidiChannel,
    controller: MidiCcNumber,
    value: NormalizedValue,
}

impl MidiCcInput {
    /// Parse three MIDI 1 bytes. Nothing is clamped: a byte outside its domain is refused.
    ///
    /// # Errors
    ///
    /// A status that is not a control change, a data byte above 127, or All Notes Off, which
    /// V1 executes as a command and never stores as controller state.
    pub fn from_bytes(bytes: [u8; 3]) -> Result<Self, MidiCcError> {
        let [status, controller, value] = bytes;
        if status & 0xF0 != CONTROL_CHANGE {
            return Err(MidiCcError::NotControlChange { status });
        }
        for byte in [controller, value] {
            if byte > 0x7F {
                return Err(MidiCcError::DataByte { byte });
            }
        }
        if controller == ALL_NOTES_OFF {
            return Err(MidiCcError::AllNotesOff);
        }
        Ok(Self {
            // The status nibble is 0..=15, mapping to MIDI channels 1..=16.
            channel: MidiChannel::from_zero_based(status & 0x0F)?,
            controller: MidiCcNumber::new(controller)?,
            value: NormalizedValue::new(f32::from(value) / 127.0)?,
        })
    }

    /// The channel it arrived on.
    pub const fn channel(self) -> MidiChannel {
        self.channel
    }

    /// The controller number.
    pub const fn controller(self) -> MidiCcNumber {
        self.controller
    }

    /// The value V1 reads, `byte / 127`.
    pub const fn value(self) -> NormalizedValue {
        self.value
    }
}

/// Why three bytes are not a control change this router accepts.
#[derive(Debug, Clone, Copy, PartialEq, Error)]
pub enum MidiCcError {
    /// Another kind of message; notes, bend and pressure route elsewhere.
    #[error("status {status:#04x} is not a MIDI 1 control change")]
    NotControlChange { status: u8 },
    /// A data byte with its high bit set.
    #[error("MIDI data byte {byte:#04x} is outside 0..=127")]
    DataByte { byte: u8 },
    /// CC 123, which V1 executes as All Notes Off rather than storing.
    #[error("CC 123 is All Notes Off, which V1 never stores as controller state")]
    AllNotesOff,
    /// A value the V2 quantity refused.
    #[error(transparent)]
    Quantity(#[from] QuantityError),
    /// A value the V2 unit layer refused.
    #[error(transparent)]
    Unit(#[from] UnitError),
}

/// Why a plan's Mod Grid controllers cannot be routed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum MidiCcBindError {
    /// A node at a live CC address that the plan does not declare as a controller.
    #[error("{node} sits at a live CC address but is not a controller source")]
    NotAController { node: NodeId },
    /// A controller at a live CC address that reads another controller than the address names.
    #[error("{node} is addressed for CC {addressed} but is a {declared:?} controller")]
    Mismatch {
        node: NodeId,
        addressed: u8,
        declared: ControllerKind,
    },
}

/// One bound cell and the controller it writes in the bound plan.
#[derive(Debug, Clone, Copy)]
struct Route {
    selector: MidiCcSelector,
    slot: ControllerSlot,
}

/// Where one control change stands in the order a mixed owner applies changes: the
/// owner's installation, the nominal stamp its bridge gave the change, then the source's
/// rank in the bridge's tie law, the first source before the second. Installations are
/// issued in increasing order, so every key of a later owner follows every key of an
/// earlier one and an earlier session's late stamp never outranks a new owner's change.
#[cfg(feature = "v2-mixed-app")]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct MidiCcOrder {
    owner: super::app::InstallSequence,
    at: synth_engine_v2::time::SampleTime,
    source: super::app::SoftwareSource,
}

#[cfg(feature = "v2-mixed-app")]
impl MidiCcOrder {
    /// The key of a change `owner`'s bridge stamped `at` for `source`.
    pub(crate) const fn new(
        owner: super::app::InstallSequence,
        at: synth_engine_v2::time::SampleTime,
        source: super::app::SoftwareSource,
    ) -> Self {
        Self { owner, at, source }
    }
}

#[cfg(feature = "v2-mixed-app")]
impl PartialOrd for MidiCcOrder {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

#[cfg(feature = "v2-mixed-app")]
impl Ord for MidiCcOrder {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        (self.owner, self.at, self.source.index()).cmp(&(
            other.owner,
            other.at,
            other.source.index(),
        ))
    }
}

/// One retained cell: its value and, in the mixed host, where its writer stands.
#[derive(Debug, Clone, Copy)]
struct Cell {
    value: NormalizedValue,
    /// `None` for a change no mixed owner stamped, which every later change follows.
    #[cfg(feature = "v2-mixed-app")]
    order: Option<MidiCcOrder>,
}

/// V1's live CC state, mirrored on the control thread: sixteen channel rows and then the
/// omni row, each one cell per controller. `None` is a cell no value has reached, which
/// V1 reads as zero.
#[derive(Debug)]
struct Retained {
    cells: Box<[Option<Cell>]>,
}

impl Retained {
    fn new() -> Self {
        Self {
            cells: vec![None; (CHANNELS + 1) * CONTROLLERS].into_boxed_slice(),
        }
    }

    /// The index of the cell `(controller, channel)`; `None` is omni.
    fn index(controller: MidiCcNumber, channel: Option<MidiChannel>) -> usize {
        let row = channel.map_or(CHANNELS, |channel| channel.as_index());
        row * CONTROLLERS + usize::from(controller.as_u8())
    }

    fn value(&self, selector: MidiCcSelector) -> Option<NormalizedValue> {
        self.cells
            .get(Self::index(selector.controller(), selector.channel()))
            .copied()
            .flatten()
            .map(|cell| cell.value)
    }

    /// Write `cell` into `(controller, channel)` unless the cell's writer comes later in
    /// its owner's merge.
    fn write(&mut self, controller: MidiCcNumber, channel: Option<MidiChannel>, cell: Cell) {
        if let Some(held) = self.cells.get_mut(Self::index(controller, channel))
            && cell.supersedes(*held)
        {
            *held = Some(cell);
        }
    }
}

impl Cell {
    /// Whether this write replaces `held`: always, unless both were stamped and `held`'s
    /// writer comes later in the merge.
    #[cfg(feature = "v2-mixed-app")]
    fn supersedes(self, held: Option<Self>) -> bool {
        match (self.order, held.and_then(|held| held.order)) {
            (Some(order), Some(writer)) => order >= writer,
            _ => true,
        }
    }

    /// Whether this write replaces `held`: without a mixed host, always.
    #[cfg(not(feature = "v2-mixed-app"))]
    fn supersedes(self, _held: Option<Self>) -> bool {
        true
    }
}

/// Routes live control changes into one bound plan's Mod Grid controllers, keeping V1's CC
/// state across plans.
#[derive(Debug)]
#[must_use]
pub struct MidiCcRouter {
    retained: Retained,
    routes: Vec<Route>,
    plan: Option<PlanId>,
}

impl Default for MidiCcRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl MidiCcRouter {
    /// A router bound to no plan, every cell unseen.
    pub fn new() -> Self {
        Self {
            retained: Retained::new(),
            routes: Vec::new(),
            plan: None,
        }
    }

    /// Bind to `plan`'s Mod Grid controllers, keeping every value already received.
    ///
    /// The plan is the whole truth: a lowered cell is a controller node at the address that
    /// names it, so nothing of the project is re-read. On a refusal the previous binding
    /// stays in force.
    ///
    /// # Errors
    ///
    /// A node at a live CC address that is not a controller of that address's number — a
    /// plan this lowering did not produce.
    pub fn bind(&mut self, plan: &CompiledPlan) -> Result<(), MidiCcBindError> {
        self.routes = routes_of(plan)?;
        self.plan = Some(plan.id());
        Ok(())
    }

    /// The bound cells of `plan` as the mixed host's controller routes, each seeded with
    /// the value retained for its cell, so a freshly prepared owner starts where V1's state
    /// stands. A cell no value has reached keeps its source's resting zero.
    ///
    /// # Errors
    ///
    /// As [`Self::bind`].
    #[cfg(feature = "v2-mixed-app")]
    pub fn mixed_routes(
        &self,
        plan: &CompiledPlan,
    ) -> Result<Vec<synth_engine_v2::host::mixed_targets::MixedControllerRoute>, MidiCcBindError>
    {
        Ok(routes_of(plan)?
            .into_iter()
            .map(|route| {
                let mixed = synth_engine_v2::host::mixed_targets::MixedControllerRoute::new(
                    route.selector.controller(),
                    route.selector.channel(),
                    route.slot,
                );
                match self.value(route.selector) {
                    Some(value) => mixed.seeded(value),
                    None => mixed,
                }
            })
            .collect())
    }

    /// Record `input` as V1 records it — on its channel and in omni — without routing it.
    /// It is the newest change either cell has received.
    pub fn retain(&mut self, input: MidiCcInput) {
        self.record(
            input,
            Cell {
                value: input.value(),
                #[cfg(feature = "v2-mixed-app")]
                order: None,
            },
        );
    }

    /// Record `input`, which a mixed owner stamped at `order` or, for `None`, did not
    /// stamp: each of its two cells takes it unless that cell's writer comes later in the
    /// owner's merge (module documentation).
    #[cfg(feature = "v2-mixed-app")]
    pub(crate) fn retain_ordered(&mut self, input: MidiCcInput, order: Option<MidiCcOrder>) {
        self.record(
            input,
            Cell {
                value: input.value(),
                order,
            },
        );
    }

    fn record(&mut self, input: MidiCcInput, cell: Cell) {
        self.retained
            .write(input.controller(), Some(input.channel()), cell);
        self.retained.write(input.controller(), None, cell);
    }

    /// The plan bound last, if any.
    #[must_use]
    pub const fn plan(&self) -> Option<PlanId> {
        self.plan
    }

    /// The cells the bound plan's Mod Grid reads.
    pub fn selectors(&self) -> impl Iterator<Item = MidiCcSelector> + '_ {
        self.routes.iter().map(|route| route.selector)
    }

    /// The value V1 would read from `selector` now; `None` until one arrives, which V1 reads
    /// as zero.
    #[must_use]
    pub fn value(&self, selector: MidiCcSelector) -> Option<NormalizedValue> {
        self.retained.value(selector)
    }

    /// Record `input` as V1 records it — on its channel and in omni — and return the change
    /// each bound cell that hears it receives, for the caller to offer to the stream.
    ///
    /// The value is retained whether or not any cell is bound, as V1's state is.
    pub fn accept(
        &mut self,
        input: MidiCcInput,
    ) -> impl Iterator<Item = Result<ControllerChange, QuantityError>> + '_ {
        self.retain(input);
        self.routes
            .iter()
            .filter(move |route| route.selector.hears(input))
            .map(move |route| change(route.slot, input.value()))
    }

    /// The retained value of every bound cell a value has reached, as changes for a stream
    /// that has not received them — a fresh one after a reset, a Stop or a replacement.
    pub fn restoration(
        &self,
    ) -> impl Iterator<Item = Result<ControllerChange, QuantityError>> + '_ {
        self.routes.iter().filter_map(|route| {
            self.value(route.selector)
                .map(|value| change(route.slot, value))
        })
    }
}

/// Every Mod Grid controller `plan` holds, one per cell, as the routes a router binds.
fn routes_of(plan: &CompiledPlan) -> Result<Vec<Route>, MidiCcBindError> {
    let mut routes: Vec<Route> = Vec::new();
    for address in plan.parameter_addresses() {
        let Some(selector) = super::modulation::grid_controller_selector(address.node) else {
            continue;
        };
        if address.parameter != parameters::SOURCE_VALUE
            || routes.iter().any(|route| route.selector == selector)
        {
            continue;
        }
        let slot = plan
            .resolve_controller(address.node)
            .ok_or(MidiCcBindError::NotAController { node: address.node })?;
        if slot.kind() != ControllerKind::MidiCc(selector.controller()) {
            return Err(MidiCcBindError::Mismatch {
                node: address.node,
                addressed: selector.controller().as_u8(),
                declared: slot.kind(),
            });
        }
        routes.push(Route { selector, slot });
    }
    Ok(routes)
}

/// The replacement-layer write of `value` into a unipolar controller.
fn change(slot: ControllerSlot, value: NormalizedValue) -> Result<ControllerChange, QuantityError> {
    slot.change(Some(BipolarValue::new(value.as_f32())?))
}
