//! Document-owned audition. Each accepted gesture has a unique shared allocation.
//! Release and cancellation never need another slot in the command queue.
mod cutoff;
mod device;
mod output;
mod sequence;
mod worker;
use synth_project_v2::{automation::SongTick, identity::PatternId, notes::ClipTick};

#[cfg(test)]
pub(super) static DEVICE_TEST: std::sync::Mutex<()> = std::sync::Mutex::new(());

use pert_ui::{Capacity, Mailbox, prelude::*};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc::{self, SyncSender},
    },
};
use synth_core_v2::MidiNote;
use synth_engine_v2::{quantities::VoiceCount, time::FrameCount};
use synth_project_v2::{
    authoring::revision::{ProjectRevision, ProjectSnapshot},
    identity::{InstrumentId, NodeId},
};

enum Source {
    Key(InstrumentId, MidiNote),
    Pattern(InstrumentId, MidiNote, sequence::Sequence),
    Arrangement {
        repeat: AtomicBool,
        seek: std::sync::Mutex<Option<SongTick>>,
    },
}

impl Source {
    fn patch(&self) -> Option<(InstrumentId, MidiNote)> {
        match self {
            Self::Key(id, note) | Self::Pattern(id, note, _) => Some((*id, *note)),
            Self::Arrangement { .. } => None,
        }
    }

    fn label(&self) -> String {
        match self {
            Self::Key(_, note) => super::keyboard::note_name(*note),
            Self::Pattern(_, _, sequence) => format!("Pattern {}", sequence.id().as_u64()),
            Self::Arrangement { .. } => "arrangement".into(),
        }
    }
}

struct Press {
    output: Option<Arc<output::Gate>>,
    missing_at_press: FrameCount,
    source: Source,
    revision: ProjectRevision,
    controls: cutoff::Lane,
    latch: bool,
    release: AtomicBool,
    stop: AtomicBool,
}

impl Press {
    fn same_output(&self, next: &Self) -> bool {
        match (&self.output, &next.output) {
            (None, None) => true,
            (Some(old), Some(new)) => Arc::ptr_eq(old, new),
            _ => false,
        }
    }

    fn missed(&self) -> FrameCount {
        self.output.as_ref().map_or(FrameCount::ZERO, |gate| {
            FrameCount::new(
                gate.missing()
                    .as_u64()
                    .saturating_sub(self.missing_at_press.as_u64()),
            )
        })
    }

    fn diagnostic(&self, text: String) -> String {
        if self.output.is_some()
            && let Some(reason) = device::shutdown_warning()
        {
            return reason.to_owned();
        }
        let missed = self.missed().as_u64();
        if missed == 0 {
            text
        } else {
            format!("{text} · Audio underrun: {missed} missing frames")
        }
    }

    fn stopped(&self) -> bool {
        self.stop.load(Ordering::Acquire)
    }
    fn released(&self) -> bool {
        self.release.load(Ordering::Acquire)
    }
}

struct Request {
    press: Arc<Press>,
    snapshot: ProjectSnapshot,
}
struct Report {
    press: Arc<Press>,
    event: Event,
}
enum Event {
    Position(SongTick),
    PatternPosition(PatternId, ClipTick),
    Playing(synth_core_v2::DeviceSampleRate),
    Bar(ProjectRevision),
    Applied,
    Prepared(synth_core_v2::DeviceSampleRate, Vec<NodeId>, Option<String>),
    Rendering(VoiceCount, Option<synth_core_v2::DeviceSampleRate>),
    Silent,
    Finished,
    TailLimit,
    Released(bool),
    Failed(String),
}

struct Draft {
    token: pert_ui::parameter::EditToken,
    edit: cutoff::Edit,
}

struct State {
    current: RefCell<Option<Arc<Press>>>,
    cancelled: RefCell<Option<(Arc<Press>, String)>>,
    rejected:
        RefCell<std::collections::BTreeMap<NodeId, (pert_ui::parameter::EditToken, &'static str)>>,
    rejection: Signal<String>,
    physical: Cell<Option<(InstrumentId, MidiNote)>>,
    hold: Signal<bool>,
    audio: Signal<bool>,
    repeat: Signal<bool>,
    position: Signal<Option<SongTick>>,
    loop_at: Signal<Option<(PatternId, ClipTick)>>,
    status: Signal<String>,
    live: Signal<String>,
    warning: Signal<String>,
    previous: Signal<String>,
    waiting: Cell<Option<cutoff::PublicationId>>,
    drafts: RefCell<std::collections::BTreeMap<NodeId, Draft>>,
    rate: Cell<synth_core_v2::DeviceSampleRate>,
    available: RefCell<Option<Vec<NodeId>>>,
    settled: Cell<bool>,
}

impl State {
    fn show_rejections(&self) -> Result<(), RuntimeError> {
        self.rejection.set(
            self.rejected
                .borrow()
                .iter()
                .map(|(node, (_, reason))| {
                    format!(
                        "Filter {} · Cutoff preview skipped · {reason}",
                        node.as_u64()
                    )
                })
                .collect::<Vec<_>>()
                .join(" · "),
        )
    }

    fn end_controls(&self) -> Result<(), RuntimeError> {
        self.position.set(None)?;
        self.loop_at.set(None)?;
        self.rejected.borrow_mut().clear();
        self.rejection.set(String::new())?;
        self.drafts.borrow_mut().clear();
        self.previous.set(String::new())?;
        self.warning.set(String::new())?;
        self.live.set(if self.waiting.take().is_some() {
            "Cutoff preview cancelled".into()
        } else {
            String::new()
        })
    }

    // The mailbox is just a wake-up. Consume the cancelled gesture before
    // accepting any newer UI action, even if delivery is delayed.
    fn finish_cancel(&self, preserve_toggle: bool) -> Result<(), RuntimeError> {
        if let Some((press, message)) = self.cancelled.take() {
            self.end_controls()?;
            if !preserve_toggle && press.latch && !press.released() {
                self.hold.set(false)?;
            }
            self.status.set(press.diagnostic(message))?;
        }
        Ok(())
    }

    fn receive(&self, report: Report) -> Result<(), RuntimeError> {
        let press = &report.press;
        if !self
            .current
            .borrow()
            .as_ref()
            .is_some_and(|active| Arc::ptr_eq(active, press))
            || press.stopped()
        {
            return Ok(());
        }
        if let Event::PatternPosition(id, at) = report.event {
            return self.loop_at.set(Some((id, at)));
        }
        if let Event::Position(at) = report.event {
            return self.position.set(Some(at));
        }
        let route = if press.output.is_some() {
            "Audio output"
        } else {
            "No audio output"
        };
        let Some((instrument, _)) = press.source.patch() else {
            let message = match report.event {
                Event::Playing(rate) => {
                    return self.status.set(format!(
                        "Playing arrangement · {route} · {} Hz",
                        rate.as_u32()
                    ));
                }
                Event::Finished => "Arrangement finished".to_owned(),
                Event::Failed(reason) => format!("Cannot play arrangement · {reason}"),
                _ => return Ok(()),
            };
            self.current.take();
            self.end_controls()?;
            return self.status.set(press.diagnostic(message));
        };
        let note = press.source.label();
        let id = instrument.as_u64();
        let text = match report.event {
            Event::Playing(_) | Event::Position(_) | Event::PatternPosition(..) => return Ok(()),
            Event::Bar(revision) => {
                let Source::Pattern(_, _, sequence) = &press.source else {
                    return Ok(());
                };
                if sequence
                    .pending(revision)
                    .map_err(pert_ui::ApplicationError::new)?
                {
                    return Ok(());
                }
                return self.live.set(format!(
                    "Loop · {note} · revision {}",
                    revision.ordinal().as_u64()
                ));
            }
            Event::Applied => {
                if let Some(publication) = press
                    .controls
                    .take_receipt()
                    .map_err(pert_ui::ApplicationError::new)?
                    && self.waiting.get() == Some(publication.id)
                {
                    let edit = publication.edit;
                    self.waiting.set(None);
                    self.live.set(format!(
                        "Cutoff {} Hz {} · Filter {}",
                        edit.frequency.as_hertz().as_f32(),
                        match edit.phase {
                            cutoff::Phase::Committed => "applied",
                            cutoff::Phase::Preview => "preview",
                            cutoff::Phase::Restored => "restored",
                        },
                        edit.node.as_u64()
                    ))?;
                }
                return Ok(());
            }
            Event::Prepared(rate, nodes, warning) => {
                self.rate.set(rate);
                // A gesture can begin while device negotiation is still running.
                let mut drafts = self.drafts.borrow_mut();
                drafts.retain(|node, draft| {
                    if !nodes.contains(node) {
                        return false;
                    }
                    if draft.edit.frequency.as_hertz().as_f32() >= rate.as_f32() / 2.0 {
                        self.rejected
                            .borrow_mut()
                            .insert(*node, (draft.token.clone(), "At or above Nyquist"));
                        return false;
                    }
                    true
                });
                self.rejected
                    .borrow_mut()
                    .retain(|node, _| nodes.contains(node));
                self.show_rejections()?;
                for draft in drafts.values() {
                    let publication = press
                        .controls
                        .publish(draft.edit)
                        .map_err(pert_ui::ApplicationError::new)?;
                    self.waiting.set(Some(publication.id));
                }
                self.available.replace(Some(nodes));
                return self.warning.set(warning.unwrap_or_default());
            }
            Event::Rendering(voices, rate) if !press.released() => {
                let route = rate.map_or_else(
                    || route.to_owned(),
                    |rate| format!("Audio · {} Hz", rate.as_u32()),
                );
                format!(
                    "Rendering {note} · Instrument {id} · {} voices · {route}",
                    voices.get()
                )
            }
            Event::Silent if !press.released() => {
                format!("No signal yet · {note} · Instrument {id}")
            }
            Event::Rendering(..) | Event::Silent => return Ok(()),
            Event::Finished => {
                self.current.take();
                self.end_controls()?;
                return self.status.set(press.diagnostic(self.status.get()?));
            }
            Event::TailLimit => {
                self.current.take();
                self.end_controls()?;
                press.diagnostic(format!(
                    "Released {note} · Preview tail stopped after 30 seconds"
                ))
            }
            Event::Released(signal) => {
                self.settled.set(true);
                if signal {
                    format!("Released {note} · Instrument {id} · {route}")
                } else {
                    format!("Released {note} · No signal before release")
                }
            }
            Event::Failed(reason) => {
                self.current.take();
                self.waiting.set(None);
                self.end_controls()?;
                if press.latch && !press.released() {
                    self.hold.set(false)?;
                }
                press.diagnostic(format!(
                    "Cannot preview {note} · Instrument {id} · {reason}"
                ))
            }
        };
        self.status.set(text)
    }
}

fn arrangement_refusal(
    data: &synth_project_v2::document::ProjectCandidate,
) -> Option<&'static str> {
    if data
        .transport
        .loop_region
        .is_some_and(|region| region.enabled)
    {
        return Some("Arrangement playback does not support project loop regions");
    }
    if data
        .placements
        .iter()
        .any(|entry| matches!(entry, synth_project_v2::timeline::Placement::Automation(_)))
    {
        return Some("Arrangement playback does not support automation placements");
    }
    data.placements
        .is_empty()
        .then_some("Place a pattern in Arrangement before playing")
}

pub(super) struct Controller {
    snapshot: RefCell<ProjectSnapshot>,
    state: Rc<State>,
    summary: ReadSignal<String>,
    requests: SyncSender<Request>,
    _reports: Mailbox<Report>,
    resets: Mailbox<()>,
}

impl Controller {
    pub(super) fn new(ui: &Runtime, snapshot: ProjectSnapshot) -> Result<Rc<Self>, RuntimeError> {
        let state = Rc::new(State {
            current: RefCell::default(),
            cancelled: RefCell::default(),
            rejection: ui.signal(String::new()),
            rejected: RefCell::default(),
            physical: Cell::default(),
            hold: ui.signal(false),
            repeat: ui.signal(false),
            position: ui.signal(None),
            loop_at: ui.signal(None),
            audio: ui.signal(cfg!(all(target_os = "linux", not(test)))),
            status: ui.signal(String::new()),
            live: ui.signal(String::new()),
            warning: ui.signal(String::new()),
            previous: ui.signal(String::new()),
            waiting: Cell::new(None),
            drafts: RefCell::default(),
            rate: Cell::new(synth_core_v2::DeviceSampleRate::DVD_QUALITY),
            available: RefCell::default(),
            settled: Cell::new(false),
        });
        let summary = ReadSignal::combine(
            (
                &state.status,
                &state.live,
                &state.warning,
                &state.rejection,
                &state.previous,
            ),
            |(status, live, warning, rejection, previous)| {
                [
                    status.as_str(),
                    live.as_str(),
                    warning.as_str(),
                    rejection.as_str(),
                    previous.as_str(),
                ]
                .into_iter()
                .filter(|part| !part.is_empty())
                .collect::<Vec<_>>()
                .join(" · ")
            },
        )?;
        let receiver = state.clone();
        // Per press: preparation, one cutoff wake, silence, signal, release and end.
        // Wait for the UI's release receipt before retriggering. A previous tail
        // may still have queued its last cutoff wake and terminal report.
        let reports = ui.mailbox(Capacity::new(8)?, move |_, report| receiver.receive(report))?;
        let reset = state.clone();
        let resets = ui.mailbox(Capacity::new(1)?, move |_, ()| {
            reset.finish_cancel(false)?;
            reset.show_rejections()
        })?;
        let sender = reports.sender();
        let (requests, incoming) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("studio-audition".into())
            .spawn(move || worker::run(incoming, sender))
            .map_err(pert_ui::ApplicationError::new)?;
        Ok(Rc::new(Self {
            snapshot: RefCell::new(snapshot),
            state,
            summary,
            requests,
            _reports: reports,
            resets,
        }))
    }
    pub(super) fn dial_preview(self: &Rc<Self>) -> crate::song::DialPreview {
        let controller = Rc::downgrade(self);
        Rc::new(move |node, token, value| {
            if let Some(owner) = controller.upgrade() {
                owner.preview_cutoff(node, token, value);
            }
        })
    }

    // Parameter delivery can run during teardown. Only touch local state and
    // the cold queue here. Mailbox handlers write UI signals after delivery.
    fn preview_cutoff(
        &self,
        node: NodeId,
        token: &pert_ui::parameter::EditToken,
        value: crate::song::CutoffGesture,
    ) {
        use crate::song::CutoffGesture;
        use synth_project_v2::graph::NodeDefinition;
        let state = &self.state;
        let Some(press) = state.current.borrow().clone() else {
            return;
        };
        let Source::Key(instrument, _) = press.source else {
            return;
        };
        let available = state.available.borrow();
        if available
            .as_ref()
            .is_some_and(|nodes| !nodes.contains(&node))
        {
            return;
        }
        let snapshot = self.snapshot.borrow();
        let mut drafts = state.drafts.borrow_mut();
        let rejection = match value {
            CutoffGesture::Invalid => Some("Invalid frequency"),
            CutoffGesture::Preview(frequency)
                if available.is_some()
                    && frequency.as_hertz().as_f32() >= state.rate.get().as_f32() / 2.0 =>
            {
                Some("At or above Nyquist")
            }
            _ => None,
        };
        if let Some(reason) = rejection {
            state
                .rejected
                .borrow_mut()
                .insert(node, (token.clone(), reason));
            self.wake_ui();
            return;
        }
        if state
            .rejected
            .borrow()
            .get(&node)
            .is_some_and(|(owner, _)| owner == token)
        {
            state.rejected.borrow_mut().remove(&node);
            self.wake_ui();
        }
        let (phase, frequency) = if let CutoffGesture::Preview(frequency) = value {
            (cutoff::Phase::Preview, frequency)
        } else {
            // A successful write or an external update already superseded the draft.
            if drafts.get(&node).map(|d| &d.token) != Some(token) {
                return;
            }
            drafts.remove(&node);
            let Some(NodeDefinition::Filter(filter)) = snapshot
                .document()
                .data()
                .instruments
                .iter()
                .find(|i| i.id == instrument)
                .and_then(|i| i.patch.graph.nodes.iter().find(|n| n.id == node))
                .map(|n| &n.definition)
            else {
                return;
            };
            (cutoff::Phase::Restored, filter.cutoff)
        };
        let edit = cutoff::Edit {
            revision: snapshot.revision(),
            node,
            frequency,
            phase,
        };
        if phase == cutoff::Phase::Preview {
            drafts.insert(
                node,
                Draft {
                    token: token.clone(),
                    edit,
                },
            );
        }
        if available.is_none() {
            return;
        }
        match press.controls.publish(edit) {
            Ok(publication) => state.waiting.set(Some(publication.id)),
            Err(error) => {
                self.cancel_with_reason(format!("Cutoff preview failed: {error}"));
            }
        }
    }

    #[cfg(test)]
    pub(super) fn simulate_preview_rate(&self, rate: synth_core_v2::DeviceSampleRate) {
        self.state.rate.set(rate);
    }

    #[cfg(test)]
    pub(super) fn awaiting_cutoff(&self) -> bool {
        self.state.waiting.get().is_some()
    }

    pub(super) fn audio(&self) -> Signal<bool> {
        self.state.audio.clone()
    }
    pub(super) fn hold(&self) -> Signal<bool> {
        self.state.hold.clone()
    }
    pub(super) fn status(&self) -> ReadSignal<String> {
        self.summary.clone()
    }
    pub(super) fn held(&self) -> Option<(InstrumentId, MidiNote)> {
        self.state.physical.get().or_else(|| {
            self.state
                .current
                .borrow()
                .as_ref()
                .filter(|p| matches!(p.source, Source::Key(..)) && !p.released() && !p.stopped())
                .and_then(|p| p.source.patch())
        })
    }
    pub(super) fn press(
        &self,
        instrument: InstrumentId,
        note: MidiNote,
    ) -> Result<bool, RuntimeError> {
        self.start(Source::Key(instrument, note))
    }

    pub(super) fn play_bar(
        &self,
        instrument: InstrumentId,
        bar: super::phrase::Bar,
    ) -> Result<bool, RuntimeError> {
        let Some((_, first)) = bar.notes.first() else {
            self.state
                .status
                .set("Add a note before starting the loop".into())?;
            return Ok(false);
        };
        let note = first.pitch;
        let revision = self.snapshot.borrow().revision();
        self.start(Source::Pattern(
            instrument,
            note,
            sequence::Sequence::new(bar, revision),
        ))
    }

    pub(super) fn loop_position(&self) -> ReadSignal<Option<(PatternId, ClipTick)>> {
        self.state.loop_at.read_only()
    }
    pub(super) fn seek_song(&self, at: SongTick) -> Result<bool, RuntimeError> {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Arrangement { seek, .. } = &press.source
        {
            *seek.lock().map_err(|_| {
                pert_ui::ApplicationError::new(std::io::Error::other("Playback seek unavailable"))
            })? = Some(at);
            return Ok(true);
        }
        Ok(false)
    }
    pub(super) fn seek_loop(&self, id: PatternId, at: ClipTick) -> Result<bool, RuntimeError> {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Pattern(_, _, sequence) = &press.source
            && sequence.id() == id
        {
            sequence.seek(at).map_err(pert_ui::ApplicationError::new)?;
            return Ok(true);
        }
        Ok(false)
    }
    pub(super) fn position(&self) -> ReadSignal<Option<SongTick>> {
        self.state.position.read_only()
    }
    pub(super) fn repeat(&self) -> Signal<bool> {
        self.state.repeat.clone()
    }
    pub(super) fn repeat_changed(&self, on: bool) {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Arrangement { repeat, .. } = &press.source
        {
            repeat.store(on, Ordering::Release);
        }
    }
    pub(super) fn play(&self) -> Result<(), RuntimeError> {
        self.state.finish_cancel(false)?;
        let snapshot = self.snapshot.borrow();
        if let Some(message) = arrangement_refusal(snapshot.document().data()) {
            return self.state.status.set(message.into());
        }
        if !super::arrangement::regular_meter(&snapshot) {
            return self
                .state
                .status
                .set("Arrangement playback requires constant 4/4".into());
        }
        drop(snapshot);
        self.start(Source::Arrangement {
            repeat: AtomicBool::new(self.state.repeat.get()?),
            seek: Default::default(),
        })
        .map(|_| ())
    }

    fn start(&self, source: Source) -> Result<bool, RuntimeError> {
        let looping = !matches!(source, Source::Key(..));
        self.state.finish_cancel(false)?;
        if self.held().is_some() {
            if looping {
                self.state
                    .status
                    .set("Release the keyboard before looping or playing".into())?;
            }
            return Ok(false);
        }
        let state = &self.state;
        match state.current.borrow().as_ref().map(|p| &p.source) {
            Some(Source::Arrangement { .. }) => {
                if !matches!(source, Source::Arrangement { .. }) {
                    state
                        .status
                        .set("Stop the arrangement before starting another preview".into())?;
                }
                return Ok(false);
            }
            Some(Source::Pattern(..)) => {
                state
                    .status
                    .set("Stop the current loop before starting another preview".into())?;
                return Ok(false);
            }
            _ => {}
        }
        if state.current.borrow().is_some() && !state.settled.get() {
            state
                .status
                .set("Waiting for the previous release".into())?;
            return Ok(false);
        }
        // Preserve the terminal report (including the backend reason) if a
        // device failed after release and its report is still in the mailbox.
        if state
            .current
            .borrow()
            .as_ref()
            .and_then(|old| old.output.as_ref())
            .is_some_and(|gate| gate.failed())
        {
            state.status.set(
                device::shutdown_warning()
                    .unwrap_or("Audio output failed · Waiting for device shutdown")
                    .to_owned(),
            )?;
            return Ok(false);
        }
        let snapshot = self.snapshot.borrow().clone();
        let output = state.audio.get()?.then(|| {
            state
                .current
                .borrow()
                .as_ref()
                .and_then(|old| old.output.clone())
                .unwrap_or_default()
        });
        let label = source.label();
        let preparing = match source.patch() {
            Some((instrument, _)) => {
                format!("Preparing {} · Instrument {}", label, instrument.as_u64())
            }
            None => "Preparing arrangement".into(),
        };
        let press = Arc::new(Press {
            missing_at_press: output
                .as_ref()
                .map_or(FrameCount::ZERO, |gate| gate.missing()),
            output,
            source,
            revision: snapshot.revision(),
            controls: cutoff::Lane::default(),
            latch: !looping && state.hold.get()?,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        let mut accepted = false;
        let message = match self.requests.try_send(Request {
            press: press.clone(),
            snapshot,
        }) {
            Ok(()) => {
                accepted = true;
                if !looping {
                    state.physical.set(press.source.patch());
                }
                let previous = state.current.replace(Some(press));
                state.previous.set(
                    previous
                        .filter(|old| old.missed() != FrameCount::ZERO)
                        .map(|old| old.diagnostic("Previous note".into()))
                        .unwrap_or_default(),
                )?;
                state.rejected.borrow_mut().clear();
                state.rejection.set(String::new())?;
                state.drafts.borrow_mut().clear();
                state.available.take();
                state.settled.set(false);
                // The new snapshot already includes any edit to the old tail.
                state.waiting.set(None);
                state.live.set(String::new())?;
                state.warning.set(String::new())?;
                preparing
            }
            Err(mpsc::TrySendError::Full(_)) => "Preview busy. Try again.".to_owned(),
            Err(mpsc::TrySendError::Disconnected(_)) => "Preview worker unavailable".to_owned(),
        };
        state.status.set(message)?;
        Ok(accepted)
    }
    pub(super) fn pointer_up(&self) -> Result<(), RuntimeError> {
        self.state.physical.set(None);
        if !self
            .state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|p| p.latch)
        {
            self.release()?;
        }
        Ok(())
    }
    pub(super) fn hold_changed(&self, on: bool) -> Result<(), RuntimeError> {
        self.state.finish_cancel(true)?;
        if !on
            && self
                .state
                .current
                .borrow()
                .as_ref()
                .is_some_and(|p| p.latch)
        {
            self.release()?;
        }
        Ok(())
    }
    fn release(&self) -> Result<(), RuntimeError> {
        if let Some(press) = self.state.current.borrow().as_ref()
            && let Source::Key(instrument, note) = press.source
            && !press.release.swap(true, Ordering::AcqRel)
        {
            self.state.physical.set(None);
            self.state.status.set(format!(
                "Releasing {} · Instrument {}",
                super::keyboard::note_name(note),
                instrument.as_u64()
            ))?;
        }
        Ok(())
    }
    pub(super) fn playing_arrangement(&self) -> bool {
        self.state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|p| matches!(p.source, Source::Arrangement { .. }))
    }

    pub(super) fn cancel_keyboard(&self) {
        if !self.playing_arrangement() {
            self.cancel_input();
        }
    }

    pub(super) fn cancel_input(&self) {
        self.cancel_with_reason("Preview stopped".into());
    }
    fn cancel_with_reason(&self, message: String) {
        if let Some(press) = self.invalidate() {
            self.state.cancelled.replace(Some((press, message)));
            self.wake_ui();
        }
    }
    fn wake_ui(&self) {
        // Signal writes are forbidden in some teardown phases. The mailbox
        // outlives the widget. Full coalesces resets, closed means no UI.
        match self.resets.sender().send(()) {
            Ok(()) | Err(pert_ui::SendError::Full(()) | pert_ui::SendError::Closed(())) => {}
        }
    }
    pub(super) fn output_changed(&self) -> Result<(), RuntimeError> {
        self.state.finish_cancel(false)?;
        if let Some(press) = self.invalidate() {
            // Hold may already be armed for the next key during this tail.
            self.state
                .cancelled
                .replace(Some((press, "Preview stopped".into())));
            self.state.finish_cancel(false)?;
        }
        Ok(())
    }

    pub(super) fn stop(&self) -> Result<(), RuntimeError> {
        self.output_changed()?;
        self.state.hold.set(false)
    }
    // Safe even in phases where the runtime forbids signal writes.
    fn invalidate(&self) -> Option<Arc<Press>> {
        self.state.physical.set(None);
        let press = self.state.current.take()?;
        press.stop.store(true, Ordering::Release);
        if let Some(output) = &press.output {
            output.cancel();
        }
        Some(press)
    }
    pub(super) fn changed(&self, snapshot: &ProjectSnapshot) -> Result<(), RuntimeError> {
        let before = self.snapshot.replace(snapshot.clone());
        self.state.finish_cancel(false)?;
        let current = self.state.current.borrow().clone();
        let Some(press) = current else {
            self.state.end_controls()?;
            return self.state.status.set(String::new());
        };
        // Moving a module or renaming an instrument leaves the sound playing.
        if sounds_the_same(&before, snapshot) {
            return Ok(());
        }
        let mut reason = "Project changed".to_owned();
        if let Source::Pattern(_, _, sequence) = &press.source {
            match sequence.update(&before, snapshot) {
                Ok(()) => {
                    return self.state.live.set(format!(
                        "Loop · Pattern {} · edit queued for next bar",
                        sequence.id().as_u64()
                    ));
                }
                Err(message) => reason = message.to_owned(),
            }
        } else if let Source::Key(instrument, _) = press.source
            && let Some(edit) = cutoff::classify(&before, snapshot, instrument)
        {
            if self
                .state
                .rejected
                .borrow_mut()
                .remove(&edit.node)
                .is_some()
            {
                self.state.show_rejections()?;
            }
            self.state.drafts.borrow_mut().remove(&edit.node);
            match self.state.available.borrow().as_ref() {
                Some(nodes) if nodes.contains(&edit.node) => match press.controls.publish(edit) {
                    Ok(publication) => {
                        self.state.waiting.set(Some(publication.id));
                        return self.state.live.set("Applying cutoff".into());
                    }
                    Err(error) => reason = error.to_string(),
                },
                Some(_) => {
                    reason = format!(
                        "Live cutoff unavailable for filter {} · Press again to rebuild",
                        edit.node.as_u64()
                    )
                }
                None => reason = "Patch changed during preparation · Press again to rebuild".into(),
            }
        }
        let _retired = self.invalidate();
        self.state.end_controls()?;
        if press.released() {
            return self
                .state
                .status
                .set(press.diagnostic(format!("Preview tail stopped · {reason}")));
        }
        if press.latch {
            self.state.hold.set(false)?;
        }
        self.state
            .status
            .set(press.diagnostic(format!("Preview stopped · {reason}")))
    }
}

/// Whether two revisions differ only in names, notes, colors and editor layout.
/// Comparing the rest whole also covers project fields added later.
fn sounds_the_same(before: &ProjectSnapshot, after: &ProjectSnapshot) -> bool {
    let assets = |snapshot: &ProjectSnapshot| -> Vec<_> {
        let assets = snapshot.assets().iter();
        assets.map(|asset| (asset.id(), asset.encoding())).collect()
    };
    if before.revision().instance() != after.revision().instance()
        || assets(before) != assets(after)
    {
        return false;
    }
    let mut prior = before.document().candidate();
    let data = after.document().data();
    if prior.instruments.len() != data.instruments.len() {
        return false;
    }
    prior.allocation.clone_from(&data.allocation);
    prior.editor.clone_from(&data.editor);
    for (old, new) in prior.instruments.iter_mut().zip(&data.instruments) {
        old.name.clone_from(&new.name);
        old.description.clone_from(&new.description);
        old.category = new.category;
        old.color = new.color;
        old.patch.metadata.clone_from(&new.patch.metadata);
        let nodes = old.patch.graph.nodes.iter_mut();
        for (old, new) in nodes.zip(&new.patch.graph.nodes) {
            old.description.clone_from(&new.description);
        }
        let inserts = old.channel.inserts.nodes.iter_mut();
        for (old, new) in inserts.zip(&new.channel.inserts.nodes) {
            old.description.clone_from(&new.description);
        }
    }
    &prior == data
}
impl Drop for Controller {
    fn drop(&mut self) {
        let _retired = self.invalidate();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn arrangement_refusals_precede_output_setup() -> Result<(), Box<dyn std::error::Error>> {
        use synth_project_v2::{
            identity::{ClipId, PlacementId, TrackId},
            timeline::{AutomationPlacement, LoopMode, Placement},
            transport::TransportLoop,
        };
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let mut data = song.core.snapshot().document().data().clone();
        data.placements = vec![Placement::Automation(AutomationPlacement {
            id: PlacementId::try_from(1)?,
            clip: ClipId::try_from(1)?,
            track: TrackId::try_from(1)?,
            start: SongTick::new(0),
            length_override: None,
            loop_mode: LoopMode::Clip,
            node_bindings: vec![],
        })];
        let region = TransportLoop {
            start: SongTick::new(0),
            end: SongTick::new(960),
            enabled: true,
        };
        data.transport.loop_region = Some(region);
        assert!(arrangement_refusal(&data).is_some_and(|s| s.contains("loop regions")));
        data.transport.loop_region = Some(TransportLoop {
            enabled: false,
            ..region
        });
        assert!(arrangement_refusal(&data).is_some_and(|s| s.contains("automation placements")));
        Ok(())
    }

    #[test]
    fn retriggers_check_output_identity_and_count_only_new_underruns()
    -> Result<(), Box<dyn std::error::Error>> {
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let instrument = InstrumentId::try_from(23)?;
        let note = MidiNote::new(69)?;
        let gate = Arc::new(output::Gate::default());
        let make = |output: Option<Arc<output::Gate>>| Press {
            missing_at_press: output
                .as_ref()
                .map_or(FrameCount::ZERO, |gate| gate.missing()),
            output,
            source: Source::Key(instrument, note),
            revision: song.core.snapshot().revision(),
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        };
        let first = make(Some(gate.clone()));
        gate.start(output::Generation::FIRST);
        gate.fill(&mut [0.; 16], || None);
        let next = make(Some(gate.clone()));
        assert!(first.same_output(&next));
        assert!(!first.same_output(&make(None)));
        assert!(!first.same_output(&make(Some(Arc::default()))));
        assert!(make(None).same_output(&make(None)));
        assert!(first.diagnostic(String::new()).contains("8 missing"));
        assert_eq!(next.diagnostic("Ok".into()), "Ok");
        gate.fill(&mut [0.; 4], || None);
        assert!(next.diagnostic(String::new()).contains("2 missing"));

        let ui = Runtime::new();
        let controller = Controller::new(&ui, song.core.snapshot())?;
        let active = Arc::new(next);
        active.release.store(true, Ordering::Release);
        controller.state.current.replace(Some(active.clone()));
        controller.state.settled.set(true);
        gate.fault();
        assert!(!controller.press(instrument, note)?);
        controller.state.receive(Report {
            press: active,
            event: Event::Failed("device removed".into()),
        })?;
        let status = controller.status().get()?;
        assert!(status.contains("device removed") && status.contains("2 missing"));
        Ok(())
    }

    #[test]
    fn repeated_cutoff_values_require_a_fresh_receipt() -> Result<(), Box<dyn std::error::Error>> {
        let ui = Runtime::new();
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let controller = Controller::new(&ui, song.core.snapshot())?;
        let state = &controller.state;
        let revision = song.core.snapshot().revision();
        let press = Arc::new(Press {
            missing_at_press: FrameCount::ZERO,
            output: None,
            source: Source::Key(InstrumentId::try_from(23)?, MidiNote::new(69)?),
            revision,
            controls: cutoff::Lane::default(),
            latch: false,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
        });
        state.current.replace(Some(press.clone()));
        for phase in [cutoff::Phase::Preview, cutoff::Phase::Restored] {
            let edit = cutoff::Edit {
                phase,
                revision,
                node: synth_project_v2::identity::NodeId::try_from(43)?,
                frequency: synth_project_v2::values::Frequency::try_from(
                    synth_core_v2::Hertz::new(700.)?,
                )?,
            };
            let first = press.controls.publish(edit)?;
            assert!(press.controls.acknowledge(first)?);
            press.controls.publish(cutoff::Edit {
                phase: cutoff::Phase::Preview,
                frequency: synth_project_v2::values::Frequency::try_from(
                    synth_core_v2::Hertz::new(900.)?,
                )?,
                ..edit
            })?;
            let last = press.controls.publish(edit)?;
            state.waiting.set(Some(last.id));
            let applied = || {
                state.receive(Report {
                    press: press.clone(),
                    event: Event::Applied,
                })
            };
            applied()?;
            assert_eq!(state.waiting.get(), Some(last.id));
            assert!(press.controls.acknowledge(last)?);
            applied()?;
            assert_eq!(state.waiting.get(), None);
        }
        Ok(())
    }

    #[test]
    fn stale_failure_cannot_clear_a_new_latch() -> Result<(), Box<dyn std::error::Error>> {
        let mut ui = Runtime::new();
        let song = crate::song::Song::connection_lab().map_err(crate::document::app_error)?;
        let controller = Controller::new(&ui, song.core.snapshot())?;
        let state = &controller.state;
        let instrument = InstrumentId::try_from(23)?;
        let note = MidiNote::new(69)?;
        assert!(controller.press(instrument, note)?);
        let old = state.current.borrow().clone().ok_or("missing request")?;
        assert!(!controller.press(InstrumentId::try_from(24)?, note)?);
        state.hold.set(true)?;
        controller.hold_changed(true)?;
        state.hold.set(false)?;
        controller.hold_changed(false)?;
        assert!(!old.released());
        state.hold.set(true)?;
        controller.pointer_up()?;
        assert!(old.released());
        assert!(!controller.press(instrument, note)?);
        let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
        while state.current.borrow().is_some() {
            assert!(std::time::Instant::now() < deadline);
            pert_ui::testing::Driver::new(&mut ui).settle()?;
            std::thread::sleep(std::time::Duration::from_millis(2));
        }
        assert!(!old.stopped());
        state.hold.set(true)?;
        controller.changed(&song.core.snapshot())?;
        assert!(state.hold.get()?);
        assert!(controller.press(instrument, note)?);
        controller.pointer_up()?;
        let preparing = state.status.get()?;
        let revision = song.core.snapshot().revision();
        let edit = cutoff::Edit {
            phase: cutoff::Phase::Committed,
            revision,
            node: synth_project_v2::identity::NodeId::try_from(43)?,
            frequency: synth_project_v2::values::Frequency::try_from(synth_core_v2::Hertz::new(
                700.,
            )?)?,
        };
        let publication = old.controls.publish(edit)?;
        state.waiting.set(Some(publication.id));
        assert!(old.controls.acknowledge(publication)?);
        for event in [
            Event::Applied,
            Event::Released(true),
            Event::Finished,
            Event::TailLimit,
            Event::Failed("late error".into()),
        ] {
            state.receive(Report {
                press: old.clone(),
                event,
            })?;
        }
        assert!(state.hold.get()?);
        assert_eq!(state.status.get()?, preparing);
        assert_eq!(state.waiting.get(), Some(publication.id));
        assert_eq!(controller.held(), Some((instrument, note)));
        let active = state.current.borrow().clone().ok_or("new request")?;
        controller.stop()?;
        assert!(active.stopped());
        Ok(())
    }
}
