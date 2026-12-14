//! Document-owned audition. Each accepted gesture has a unique shared allocation.
//! Release and cancellation never need another slot in the command queue.
mod worker;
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
use synth_engine_v2::quantities::VoiceCount;
use synth_project_v2::{
    authoring::revision::{ProjectRevision, ProjectSnapshot},
    identity::InstrumentId,
};

struct Press {
    instrument: InstrumentId,
    note: MidiNote,
    revision: ProjectRevision,
    latch: bool,
    release: AtomicBool,
    stop: AtomicBool,
    settled: AtomicBool,
}

impl Press {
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
    Rendering(VoiceCount),
    Silent,
    Finished,
    TailLimit,
    Released(bool),
    Failed(String),
}

struct State {
    current: RefCell<Option<Arc<Press>>>,
    cancelled: RefCell<Option<Arc<Press>>>,
    physical: Cell<Option<(InstrumentId, MidiNote)>>,
    hold: Signal<bool>,
    status: Signal<String>,
}

impl State {
    // The mailbox is just a wake-up. Consume the cancelled gesture before
    // accepting any newer UI action, even if delivery is delayed.
    fn finish_cancel(&self, preserve_toggle: bool) -> Result<(), RuntimeError> {
        if let Some(press) = self.cancelled.take() {
            if !preserve_toggle && press.latch && !press.released() {
                self.hold.set(false)?;
            }
            self.status.set("Preview stopped".into())?;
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
        let note = super::keyboard::note_name(press.note);
        let id = press.instrument.as_u64();
        let text = match report.event {
            Event::Rendering(voices) if !press.released() => format!(
                "Rendering {note} · Instrument {id} · {} voices · No audio output",
                voices.get()
            ),
            Event::Silent if !press.released() => {
                format!("No signal yet · {note} · Instrument {id}")
            }
            Event::Rendering(_) | Event::Silent => return Ok(()),
            Event::Finished => {
                self.current.take();
                return Ok(());
            }
            Event::TailLimit => {
                self.current.take();
                format!("Released {note} · Preview tail stopped after 30 seconds")
            }
            Event::Released(true) => format!("Released {note} · Instrument {id} · No audio output"),
            Event::Released(false) => format!("Released {note} · No signal before release"),
            Event::Failed(reason) => {
                self.current.take();
                if press.latch && !press.released() {
                    self.hold.set(false)?;
                }
                format!("Cannot preview {note} · Instrument {id} · {reason}")
            }
        };
        self.status.set(text)
    }
}

pub(super) struct Controller {
    snapshot: RefCell<ProjectSnapshot>,
    state: Rc<State>,
    requests: SyncSender<Request>,
    _reports: Mailbox<Report>,
    resets: Mailbox<()>,
}

impl Controller {
    pub(super) fn new(ui: &Runtime, snapshot: ProjectSnapshot) -> Result<Rc<Self>, RuntimeError> {
        let state = Rc::new(State {
            current: RefCell::default(),
            cancelled: RefCell::default(),
            physical: Cell::default(),
            hold: ui.signal(false),
            status: ui.signal(String::new()),
        });
        let receiver = state.clone();
        let reports = ui.mailbox(Capacity::new(4)?, move |_, report| receiver.receive(report))?;
        let reset = state.clone();
        let resets = ui.mailbox(Capacity::new(1)?, move |_, ()| reset.finish_cancel(false))?;
        let sender = reports.sender();
        let (requests, incoming) = mpsc::sync_channel(1);
        std::thread::Builder::new()
            .name("studio-audition".into())
            .spawn(move || worker::run(incoming, sender))
            .map_err(pert_ui::ApplicationError::new)?;
        Ok(Rc::new(Self {
            snapshot: RefCell::new(snapshot),
            state,
            requests,
            _reports: reports,
            resets,
        }))
    }
    pub(super) fn hold(&self) -> Signal<bool> {
        self.state.hold.clone()
    }
    pub(super) fn status(&self) -> Signal<String> {
        self.state.status.clone()
    }
    pub(super) fn held(&self) -> Option<(InstrumentId, MidiNote)> {
        self.state.physical.get().or_else(|| {
            self.state
                .current
                .borrow()
                .as_ref()
                .filter(|p| !p.released() && !p.stopped())
                .map(|p| (p.instrument, p.note))
        })
    }
    pub(super) fn press(
        &self,
        instrument: InstrumentId,
        note: MidiNote,
    ) -> Result<bool, RuntimeError> {
        self.state.finish_cancel(false)?;
        if self.held().is_some() {
            return Ok(false);
        }
        let state = &self.state;
        if state
            .current
            .borrow()
            .as_ref()
            .is_some_and(|p| !p.settled.load(Ordering::Acquire))
        {
            state
                .status
                .set("Waiting for the previous release".into())?;
            return Ok(false);
        }
        let snapshot = self.snapshot.borrow().clone();
        let press = Arc::new(Press {
            instrument,
            note,
            revision: snapshot.revision(),
            latch: state.hold.get()?,
            release: AtomicBool::new(false),
            stop: AtomicBool::new(false),
            settled: AtomicBool::new(false),
        });
        let message = match self.requests.try_send(Request {
            press: press.clone(),
            snapshot,
        }) {
            Ok(()) => {
                state.physical.set(Some((instrument, note)));
                state.current.replace(Some(press));
                format!(
                    "Preparing {} · Instrument {}",
                    super::keyboard::note_name(note),
                    instrument.as_u64()
                )
            }
            Err(mpsc::TrySendError::Full(_)) => "Preview busy. Try again.".to_owned(),
            Err(mpsc::TrySendError::Disconnected(_)) => "Preview worker unavailable".to_owned(),
        };
        state.status.set(message)?;
        Ok(state.physical.get().is_some())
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
            && !press.release.swap(true, Ordering::AcqRel)
        {
            self.state.physical.set(None);
            self.state.status.set(format!(
                "Releasing {} · Instrument {}",
                super::keyboard::note_name(press.note),
                press.instrument.as_u64()
            ))?;
        }
        Ok(())
    }
    pub(super) fn cancel_input(&self) {
        if let Some(press) = self.invalidate() {
            self.state.cancelled.replace(Some(press));
            // Signal writes are forbidden in some teardown phases. The mailbox
            // outlives the widget. Full coalesces resets, closed means no UI.
            match self.resets.sender().send(()) {
                Ok(()) | Err(pert_ui::SendError::Full(()) | pert_ui::SendError::Closed(())) => {}
            }
        }
    }
    pub(super) fn stop(&self) -> Result<(), RuntimeError> {
        self.state.finish_cancel(false)?;
        let active = self.invalidate().is_some();
        self.state.hold.set(false)?;
        if active {
            self.state.status.set("Preview stopped".into())?;
        }
        Ok(())
    }
    // Safe even in phases where the runtime forbids signal writes.
    fn invalidate(&self) -> Option<Arc<Press>> {
        self.state.physical.set(None);
        let press = self.state.current.take()?;
        press.stop.store(true, Ordering::Release);
        Some(press)
    }
    pub(super) fn changed(&self, snapshot: &ProjectSnapshot) -> Result<(), RuntimeError> {
        *self.snapshot.borrow_mut() = snapshot.clone();
        self.state.finish_cancel(false)?;
        let Some(press) = self.invalidate() else {
            return self.state.status.set(String::new());
        };
        if press.released() {
            return self
                .state
                .status
                .set("Preview tail stopped · Project changed".into());
        }
        if press.latch {
            self.state.hold.set(false)?;
        }
        self.state
            .status
            .set("Preview stopped · Project changed".into())
    }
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
        for event in [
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
        assert_eq!(controller.held(), Some((instrument, note)));
        let active = state.current.borrow().clone().ok_or("new request")?;
        controller.stop()?;
        assert!(active.stopped());
        Ok(())
    }
}
