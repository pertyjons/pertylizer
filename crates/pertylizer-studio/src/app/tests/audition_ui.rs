use super::*;
use crate::{document::app_error, song::Song};
use std::time::{Duration, Instant};

struct Lab {
    ui: Runtime,
    session: Rc<Session>,
    root: WidgetId,
    commands: commands::Commands,
}
impl Lab {
    fn open(connected: bool) -> Result<Self, Box<dyn std::error::Error>> {
        let mut ui = Runtime::new();
        ui.set_viewport(Viewport::new(1280., 820., 1.)?)?;
        let commands = commands::Commands::new(&mut ui)?;
        let mut song = Song::connection_lab().map_err(app_error)?;
        if connected {
            let cable = song.case.take().ok_or("cable")?.cable;
            song.connect(cable).map_err(app_error)?;
        }
        let root = mount_with_commands(
            &mut ui,
            Rc::new(std::cell::RefCell::new(song)),
            None,
            None,
            "test".into(),
            commands.clone(),
            None,
        )?;
        Driver::new(&mut ui).settle()?;
        let session = commands.session()?;
        Ok(Self {
            ui,
            session,
            root,
            commands,
        })
    }
    fn click(&mut self, key: &str) -> TestResult {
        let button = self.ui.find_descendant(&self.root, key)?.ok_or("control")?;
        Driver::new(&mut self.ui).click(&button)?;
        Driver::new(&mut self.ui).settle()?;
        Ok(())
    }
    fn press(&mut self) -> TestResult {
        let keys = self
            .ui
            .find_descendant(&self.root, "piano-keys")?
            .ok_or("keyboard")?;
        let r = self.ui.bounds(&keys)?.ok_or("bounds")?;
        let octaves = (r.width() / 182.).floor().clamp(1., 7.);
        let white = (octaves / 2.).floor() * 7. + 5.5;
        let point = Point::new(
            r.x() + white * r.width() / (7. * octaves),
            r.y() + r.height() * 0.8,
        )?;
        pointer(
            &mut self.ui,
            point,
            PointerKind::Press(PointerButton::Primary),
        )?;
        assert_eq!(self.session.audition.held().ok_or("held")?.1.as_u8(), 69);
        Ok(())
    }
    fn up(&mut self) -> TestResult {
        pointer(
            &mut self.ui,
            Point::new(20., 20.)?,
            PointerKind::Release(PointerButton::Primary),
        )
    }
    fn wait(&mut self, text: &str) -> TestResult {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            Driver::new(&mut self.ui).settle()?;
            let status = self.session.audition.status().get()?;
            if status.contains(text) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!("waiting for {text}, got {status}").into());
            }
            std::thread::sleep(Duration::from_millis(2));
        }
    }
    fn latch(&mut self) -> TestResult {
        self.click("keyboard-hold")?;
        self.press()?;
        self.up()?;
        self.wait("Rendering")?;
        assert!(self.session.audition.held().is_some());
        Ok(())
    }
    fn stopped(&self) -> TestResult {
        assert_eq!(self.session.audition.held(), None);
        assert!(!self.session.audition.hold().get()?);
        Ok(())
    }
}

#[test]
fn hold_releases_on_toggle_and_panic() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    lab.click("keyboard-hold")?;
    lab.wait("Released")?;
    lab.stopped()?;
    lab.latch()?;
    lab.click("audition-panic")?;
    lab.stopped()?;
    lab.wait("stopped")?;
    Ok(())
}

#[test]
fn release_outside_and_capture_loss_reach_the_preview() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.press()?;
    lab.wait("Rendering")?;
    lab.up()?;
    lab.wait("Released")?;
    lab.stopped()?;
    lab.press()?;
    lab.wait("Rendering")?;
    lab.ui.cancel_input()?;
    lab.wait("stopped")?;
    lab.stopped()
}

#[test]
fn hide_detach_and_redock_cancel_a_latch() -> TestResult {
    detached_latch(false)
}

#[test]
fn closing_detached_keyboard_cancels_a_latch() -> TestResult {
    detached_latch(true)
}

fn detached_latch(close: bool) -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    lab.click("toggle-keyboard")?;
    lab.stopped()?;
    lab.click("toggle-keyboard")?;
    lab.latch()?;
    lab.click("detach-keyboard")?;
    lab.stopped()?;
    use pert_ui::{PresentationAction, PresentationStatus};
    let mut window = None;
    for request in lab.ui.take_presentation_requests()? {
        if let PresentationAction::Detach { view, options } = request.action() {
            let prepared = lab.ui.prepare_detach(view, options.clone())?;
            let detached = lab.ui.commit_detach(prepared)?;
            request.complete(PresentationStatus::Presented(detached.clone()))?;
            window = Some(detached);
        }
    }
    let window = window.ok_or("no detached keyboard")?;
    lab.ui.select_window(&window)?;
    Driver::new(&mut lab.ui).settle()?;
    lab.latch()?;
    if close {
        assert!(matches!(
            lab.ui.close_detached_window()?,
            PresentationStatus::Closed
        ));
    } else {
        lab.ui.redock(&window)?;
    }
    Driver::new(&mut lab.ui).settle()?;
    lab.stopped()
}

#[test]
fn document_change_and_replacement_retire_the_voice() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    {
        let mut song = lab.session.owner.borrow_mut();
        let revision = song.core.snapshot().revision();
        song.write_field_json(
            revision.expected(),
            synth_project_v2::identity::NodeId::try_from(44)?,
            "/release",
            "0.1",
        )
        .map_err(app_error)?;
    }
    lab.stopped()?;
    lab.wait("Project changed")?;
    lab.latch()?;
    let close = lab
        .session
        .owner
        .borrow()
        .core
        .close_intent()
        .map_err(app_error)?;
    let next = Song::connection_lab().map_err(app_error)?;
    mount_with_commands(
        &mut lab.ui,
        Rc::new(std::cell::RefCell::new(next)),
        None,
        None,
        "replacement".into(),
        lab.commands.clone(),
        Some((&lab.root, close)),
    )?;
    Driver::new(&mut lab.ui).settle()?;
    lab.stopped()?;
    lab.wait("stopped")?;
    assert!(lab.commands.session()?.audition.held().is_none());
    assert!(lab.commands.session()?.audition.status().get()?.is_empty());
    Ok(())
}

#[test]
fn refused_patch_reports_the_missing_connection() -> TestResult {
    let mut lab = Lab::open(false)?;
    lab.click("keyboard-hold")?;
    lab.press()?;
    lab.up()?;
    lab.wait("Connect the oscillator")?;
    lab.stopped()
}

#[test]
fn removing_keys_without_a_mode_change_resets_the_footer() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let keys = lab
        .ui
        .find_descendant(&lab.root, "piano-keys")?
        .ok_or("keys")?;
    lab.ui.unmount(&keys)?;
    lab.wait("stopped")?;
    lab.stopped()
}

#[test]
fn switching_instruments_during_release_retires_the_old_plan() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.press()?;
    lab.wait("Rendering")?;
    lab.up()?;
    lab.wait("Released")?;
    let missing = synth_project_v2::identity::InstrumentId::try_from(24)?;
    assert!(
        lab.session
            .audition
            .press(missing, synth_core_v2::MidiNote::new(69)?)?
    );
    lab.session.audition.pointer_up()?;
    lab.wait("Cannot preview")?;
    lab.latch()?;
    lab.click("audition-panic")?;
    lab.stopped()
}

#[test]
fn new_press_consumes_cancel_before_the_mailbox_wakes() -> TestResult {
    let mut lab = Lab::open(true)?;
    lab.latch()?;
    let controller = &lab.session.audition;
    let (id, note) = controller.held().ok_or("latch")?;
    controller.cancel_input();
    assert!(controller.press(id, note)?);
    assert!(!controller.hold().get()?);
    controller.pointer_up()?;
    lab.wait("Released")?;
    lab.stopped()
}
